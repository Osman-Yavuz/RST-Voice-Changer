//! Sesi canlı değiştirir; pencere gelene kadar denemek için:
//!   cargo run --release --example canli
//!
//! Kablo kurulu değilse ses bir hoparlöre ya da kulaklığa verilebilir, adının bir parçası yeter:
//!   cargo run --release --example canli -- Kulaklık

use rst_voice_changer::audio::devices::{Problem, Setup, list};
use rst_voice_changer::audio::live::{Live, State};
use rst_voice_changer::audio::measure::cable_delay;
use rst_voice_changer::dsp::engine::Params;
use rst_voice_changer::dsp::microphone::START;
use rst_voice_changer::presets::PRESETS;
use std::sync::mpsc::{RecvTimeoutError, channel};
use std::time::Duration;

const HELP: &str = "a: aç/kapat   g: gürültü azaltma   d: kendimi duy   o: gecikmeyi ölç   q: çık
Her harften sonra Enter'a bas.";

fn main() -> Result<(), String> {
    let all = list().map_err(|p| p.text())?;
    for d in &all {
        let kind = if d.input { "mikrofon" } else { "çıkış" };
        println!("{kind:>8}  {}{}", d.name, if d.default { "  (varsayılan)" } else { "" });
    }
    let mut setup = Setup::default();
    if let Some(part) = std::env::args().nth(1) {
        let found = all.iter().find(|d| !d.input && d.name.contains(&part));
        setup.output = Some(found.ok_or_else(|| Problem::OutputMissing.text())?.id.clone());
    }
    println!();
    for (i, p) in PRESETS.iter().enumerate() {
        print!("{i}: {}   ", p.name());
    }
    println!("\n{HELP}\n");

    let (mut preset, mut denoise, mut enabled) = (0, true, true);
    let params = |preset: usize, denoise, enabled| Params {
        enabled,
        ..Params::from_preset(&PRESETS[preset], denoise)
    };
    let live = Live::start(setup.clone(), params(preset, denoise, enabled), &START);

    let (keys, typed) = channel();
    std::thread::spawn(move || {
        for line in std::io::stdin().lines().map_while(Result::ok) {
            if keys.send(line).is_err() {
                return;
            }
        }
    });

    let mut told = None;
    loop {
        match typed.recv_timeout(Duration::from_secs(1)) {
            Ok(key) => match key.trim() {
                "a" => enabled = !enabled,
                "g" => denoise = !denoise,
                "d" => {
                    setup.monitor = !setup.monitor;
                    live.set_setup(setup.clone());
                    if setup.monitor {
                        println!("Kulaklık tak: hoparlörden çıkan ses mikrofona geri döner.");
                    }
                }
                "o" => {
                    println!("10 saniye konuş. Ses bu sırada değişmez, kayıt diske yazılmaz.");
                    live.set_params(params(preset, denoise, false));
                    match cable_delay(&setup, Duration::from_secs(10)) {
                        Ok(Some(ms)) => println!("Kabloya ulaşan gerçek gecikme: {ms:.1} ms"),
                        Ok(None) => println!("Ölçülemedi: konuşma duyulmadı."),
                        Err(p) => println!("Ölçülemedi: {}", p.text()),
                    }
                }
                "q" => {
                    if let Some(d) = live.delays() {
                        println!(
                            "Programın hesabıyla gecikme: çoğunlukla {} ms, %95'i {} ms'den \
                             kısa, en uzunu {} ms.",
                            d.usual, d.p95, d.worst
                        );
                    }
                    return Ok(());
                }
                key => match key.parse::<usize>() {
                    Ok(i) if i < PRESETS.len() => preset = i,
                    _ => println!("{HELP}"),
                },
            },
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return Ok(()),
        }
        live.set_params(params(preset, denoise, enabled));

        let state = live.state();
        let meters = live.meters();
        if matches!(state, State::Running { .. }) {
            println!(
                "{:<12} mikrofon {} çıkış {} gecikme {:>5.1} ms  kopma {}",
                if enabled { PRESETS[preset].name() } else { "kapalı" },
                bar(meters.input_peak),
                bar(meters.output_peak),
                meters.latency_ms,
                meters.dropouts
            );
        }
        if told.as_ref() != Some(&state) {
            match &state {
                State::Starting => println!("Aygıtlar açılıyor"),
                State::Running { microphone, output, monitor } => {
                    println!("Çalışıyor: {microphone} -> {output}");
                    if let Some(name) = monitor {
                        println!("Kendini duyduğun yer: {name}");
                    }
                }
                State::Muted => println!("Mikrofon kapalı"),
                State::Waiting(p) => println!("{}", p.text()),
            }
            told = Some(state);
        }
    }
}

/// -50 dB ile 0 dB arası, on kutu.
fn bar(peak: f32) -> String {
    let full = ((20.0 * peak.max(1e-6).log10() + 50.0) / 5.0).clamp(0.0, 10.0) as usize;
    "█".repeat(full) + &"·".repeat(10 - full)
}

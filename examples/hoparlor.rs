//! Hoparlör yolunu birkaç saniye çalıştırır ve ölçer. Mikrofonu açmaz.
//! Windows'un ses çıkışını geçici olarak değiştirir, bitince geri alır:
//!   cargo run --release --example hoparlor -- 10

use rst_voice_changer::audio::devices::list;
use rst_voice_changer::audio::route::{Route, SpeakerSetup, SpeakerState, Undo};
use rst_voice_changer::dsp::speaker::START;
use rst_voice_changer::win;
use std::time::Duration;

fn main() {
    let undo = Undo::beside(&std::env::temp_dir().join("rst-hoparlor-deneme.toml"));
    let mut args = std::env::args().skip(1);
    let first = args.next();
    if first.as_deref() == Some(win::UNDO) {
        if let Some(process) = args.next().and_then(|id| id.parse().ok()) {
            win::wait_for_exit(process);
        }
        return undo.repair();
    }
    let seconds = first.and_then(|s| s.parse().ok()).unwrap_or(10u32);
    let default = || {
        let all = list().unwrap_or_default();
        all.into_iter().find(|d| !d.input && d.default).map(|d| d.name)
    };
    println!("önce:  {:?}", default());
    let route = Route::start(SpeakerSetup { on: true, ..Default::default() }, &START, undo);
    for _ in 0..seconds {
        std::thread::sleep(Duration::from_secs(1));
        let (peak, ms) = route.meters();
        let state = match route.state() {
            SpeakerState::Running { idle, output, level } => {
                format!("{} -> {} ({level:?})", idle.name, output.name)
            }
            other => format!("{other:?}"),
        };
        println!("{state}  tepe {peak:.3}  gecikme {ms:.0} ms");
    }
    println!("çalışırken: {:?}", default());
    drop(route);
    println!("sonra: {:?}", default());
}

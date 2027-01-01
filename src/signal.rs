//! Programın kendi sesleri: açılış melodisi ve kısayolun kısa sesi. Dosyadan değil, hesapla
//! üretilirler. Varsayılan hoparlörden çalarlar; karşı tarafa giden sese karışmazlar.

use std::f32::consts::{PI, TAU};

const RATE: u32 = 48_000;

/// Kısayolun sesi: açılınca yükselir, kapanınca alçalır. Çağıranı bekletmez.
pub fn play(rising: bool) {
    std::thread::spawn(move || crate::win::play(&wav(1, &beep(rising))));
}

/// Açılış melodisi. Çağıranı bekletmez.
pub fn welcome() {
    std::thread::spawn(|| crate::win::play(&wav(2, &melody())));
}

fn beep(rising: bool) -> Vec<f32> {
    let (from, to) = if rising { (520.0, 780.0) } else { (520.0, 350.0) };
    let count = RATE * 16 / 100;
    let mut phase = 0.0f32;
    let sound = (0..count).map(|i| {
        let t = i as f32 / count as f32;
        phase += TAU * if t < 0.5 { from } else { to } / RATE as f32;
        // Sessiz sayılacak kadar hafif; başı ve sonu yumuşak, çıt sesi çıkmaz.
        phase.sin() * 0.12 * (PI * t).sin()
    });
    sound.collect()
}

/// Başlama saniyesi, frekans, güç ve yer (-1 sol, 1 sağ). Re, la, mi, fa diyez, la: soru gibi
/// tırmanır, en sonda yerine oturur.
const NOTES: [(f32, f32, f32, f32); 6] = [
    (0.00, 293.66, 0.9, -0.5),
    (0.13, 440.00, 0.8, -0.2),
    (0.26, 659.26, 0.8, 0.2),
    (0.39, 739.99, 0.7, 0.5),
    (0.60, 880.00, 1.0, 0.0),
    (0.60, 146.83, 0.8, 0.0),
];
const SECONDS: f32 = 2.6;
const PEAK: f32 = 0.15;

/// Tahta çubuğa yumuşak tokmakla vurulmuş gibi notalar, arkalarında sağa sola giden yankı.
/// Sol ve sağ örnekler art ardadır.
fn melody() -> Vec<f32> {
    let count = (RATE as f32 * SECONDS) as usize;
    let mut out = vec![[0.0f32; 2]; count];
    for (start, hz, power, side) in NOTES {
        let from = (start * RATE as f32) as usize;
        // Sesin gücü yer değiştirince değişmez.
        let (right, left) = ((side + 1.0) * PI / 4.0).sin_cos();
        for (i, o) in out[from..].iter_mut().enumerate() {
            let t = i as f32 / RATE as f32;
            let wave = |times: f32| (TAU * (hz * times * t).fract()).sin();
            // Tiz kat, vuruşu duyurur ve hemen söner; ikiz ses tınıyı ısıtır.
            let tone = 0.5 * (wave(1.0) + wave(1.003)) * (-3.0 * t).exp()
                + 0.22 * wave(2.0) * (-6.0 * t).exp()
                + 0.16 * wave(4.0) * (-18.0 * t).exp();
            let v = power * tone * (t / 0.006).min(1.0);
            o[0] += v * left;
            o[1] += v * right;
        }
    }
    // Yankı her dönüşte karşı tarafa geçer ve matlaşır.
    let gap = (0.19 * RATE as f32) as usize;
    let mut echo = vec![[0.0f32; 2]; count];
    let mut dull = [0.0f32; 2];
    for i in gap..count {
        for side in 0..2 {
            let heard = out[i - gap][1 - side] + echo[i - gap][1 - side];
            dull[side] += 0.25 * (heard - dull[side]);
            echo[i][side] = 0.42 * dull[side];
        }
    }
    let fade = 0.5 * RATE as f32;
    let mut mixed: Vec<f32> = Vec::with_capacity(count * 2);
    for (i, (a, b)) in out.iter().zip(&echo).enumerate() {
        let end = ((count - 1 - i) as f32 / fade).min(1.0);
        mixed.extend([(a[0] + b[0]) * end, (a[1] + b[1]) * end]);
    }
    let peak = mixed.iter().fold(0.0f32, |m, v| m.max(v.abs()));
    mixed.iter_mut().for_each(|v| *v *= PEAK / peak);
    mixed
}

/// 16 bit WAV.
fn wav(channels: u16, sound: &[f32]) -> Vec<u8> {
    let (size, frame) = (sound.len() as u32 * 2, channels * 2);
    let mut out = Vec::with_capacity(44 + size as usize);
    out.extend(b"RIFF");
    out.extend((36 + size).to_le_bytes());
    out.extend(b"WAVEfmt ");
    out.extend(16u32.to_le_bytes());
    out.extend(1u16.to_le_bytes());
    out.extend(channels.to_le_bytes());
    out.extend(RATE.to_le_bytes());
    out.extend((RATE * u32::from(frame)).to_le_bytes());
    out.extend(frame.to_le_bytes());
    out.extend(16u16.to_le_bytes());
    out.extend(b"data");
    out.extend(size.to_le_bytes());
    out.extend(sound.iter().flat_map(|v| ((v * i16::MAX as f32) as i16).to_le_bytes()));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_sound_is_a_whole_wav_and_quiet() {
        for (channels, sound) in [(1, beep(true)), (1, beep(false)), (2, melody())] {
            let bytes = wav(channels, &sound);
            let mut file = hound::WavReader::new(bytes.as_slice()).unwrap();
            assert_eq!((file.spec().channels, file.spec().sample_rate), (channels, RATE));
            let samples: Vec<i16> = file.samples().map(|s| s.unwrap()).collect();
            assert_eq!(samples.len(), sound.len());
            let peak = samples.iter().map(|s| s.unsigned_abs()).max().unwrap();
            assert!((2000..7000).contains(&peak), "{peak}");
            // Başı ve sonu sessizdir, çıt sesi çıkmaz.
            assert!(samples[0].abs() < 20 && samples[samples.len() - 1].abs() < 20);
        }
        assert_ne!(beep(true), beep(false));
    }

    #[test]
    #[ignore = "hoparlörden ses çıkarır"]
    fn windows_plays_the_sounds() {
        for sound in [wav(1, &beep(true)), wav(1, &beep(false)), wav(2, &melody())] {
            assert!(crate::win::play(&sound));
        }
    }
}

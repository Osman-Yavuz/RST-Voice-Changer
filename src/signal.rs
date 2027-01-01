//! Kısayola basılınca duyulan kısa ses: açılınca yükselir, kapanınca alçalır. Varsayılan
//! hoparlörden çalar; karşı tarafa giden sese karışmaz.

const RATE: u32 = 48_000;

/// Çağıranı bekletmeden çalar.
pub fn play(rising: bool) {
    std::thread::spawn(move || crate::win::play(&wav(rising)));
}

/// 16 bit tek kanallı WAV.
fn wav(rising: bool) -> Vec<u8> {
    let (from, to) = if rising { (520.0, 780.0) } else { (520.0, 350.0) };
    let count = RATE * 16 / 100;
    let mut phase = 0.0f32;
    let sound = (0..count).flat_map(|i| {
        let t = i as f32 / count as f32;
        phase += std::f32::consts::TAU * if t < 0.5 { from } else { to } / RATE as f32;
        // Sessiz sayılacak kadar hafif; başı ve sonu yumuşak, çıt sesi çıkmaz.
        let loud = 0.12 * (std::f32::consts::PI * t).sin();
        ((phase.sin() * loud * i16::MAX as f32) as i16).to_le_bytes()
    });
    let size = count * 2;
    let mut out = Vec::with_capacity(44 + size as usize);
    out.extend(b"RIFF");
    out.extend((36 + size).to_le_bytes());
    out.extend(b"WAVEfmt ");
    out.extend(16u32.to_le_bytes());
    out.extend([1, 0, 1, 0]);
    out.extend(RATE.to_le_bytes());
    out.extend((RATE * 2).to_le_bytes());
    out.extend([2, 0, 16, 0]);
    out.extend(b"data");
    out.extend(size.to_le_bytes());
    out.extend(sound);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sound_is_a_whole_wav_and_quiet() {
        for rising in [true, false] {
            let bytes = wav(rising);
            let mut file = hound::WavReader::new(bytes.as_slice()).unwrap();
            assert_eq!((file.spec().channels, file.spec().sample_rate), (1, RATE));
            let peak = file.samples::<i16>().map(|s| s.unwrap().unsigned_abs()).max().unwrap();
            assert!((2000..4000).contains(&peak), "{peak}");
            assert_eq!(bytes.len(), 44 + file.len() as usize * 2);
        }
        assert_ne!(wav(true), wav(false));
    }

    #[test]
    #[ignore = "hoparlörden ses çıkarır"]
    fn windows_plays_the_sound() {
        assert!(crate::win::play(&wav(true)) && crate::win::play(&wav(false)));
    }
}

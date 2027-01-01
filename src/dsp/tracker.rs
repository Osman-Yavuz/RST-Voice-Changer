//! Konuşanın ses perdesini bulur (YIN yöntemi).

use super::biquad::Biquad;
use super::{BLOCK, Block};

pub const SHORTEST: f32 = 48.0; // 1000 Hz; bağıran biri 500 Hz'i aşar
pub const LONGEST: f32 = 686.0; // 70 Hz
/// Perdesiz seslerde ("s", "f") kullanılan sabit adım: 5 ms.
pub const UNVOICED: f32 = 240.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Estimate {
    /// 48 kHz örneği cinsinden.
    pub period: f32,
    pub voiced: bool,
}

/// Hesap 12 kHz'de yapılır; perde için yeter, 16 kat ucuzdur.
const STEP: usize = 4;
const WINDOW: usize = 171;
const MIN_LAG: usize = SHORTEST as usize / STEP;
const MAX_LAG: usize = LONGEST as usize / STEP;
/// Parabol için en uzun adımın bir fazlasına da bakılır.
const LEN: usize = WINDOW + MAX_LAG + 1;
const CLEAR: f32 = 0.15;
const VOICED: f32 = 0.35;
const SILENCE: f32 = 1e-4;

pub struct PitchTracker {
    filters: [Biquad; 3],
    recent: [f32; LEN],
}

impl PitchTracker {
    /// Tahminin ortası en yeni örnekten bu kadar geridedir.
    pub const CENTER_DELAY: usize = 684;

    pub fn new() -> Self {
        PitchTracker {
            // Ağzın rezonansları perdenin katlarını baskın kılıp yanıltabilir; onları zayıflat.
            filters: [Biquad::highpass(50.0), Biquad::lowpass(600.0), Biquad::lowpass(600.0)],
            recent: [0.0; LEN],
        }
    }

    pub fn push(&mut self, block: &Block) -> Estimate {
        const NEW: usize = BLOCK / STEP;
        self.recent.copy_within(NEW.., 0);
        for (i, x) in block.iter().enumerate() {
            let y = self.filters.iter_mut().fold(*x, |x, f| f.step(x));
            if i % STEP == STEP - 1 {
                self.recent[LEN - NEW + i / STEP] = y;
            }
        }
        match self.lag() {
            Some(lag) => Estimate { period: (lag * STEP as f32).min(LONGEST), voiced: true },
            None => Estimate { period: UNVOICED, voiced: false },
        }
    }

    /// Dalganın kendine en çok benzediği kayma, 12 kHz örneği cinsinden.
    fn lag(&self) -> Option<f32> {
        let energy: f32 = self.recent.iter().map(|x| x * x).sum();
        if (energy / LEN as f32).sqrt() < SILENCE {
            return None;
        }
        // Farkın, kendinden kısa kaymaların ortalamasına oranı: 0 tam tekrar demektir.
        let mut d = [1.0f32; MAX_LAG + 2];
        let mut sum = 0.0;
        for (lag, slot) in d.iter_mut().enumerate().skip(1) {
            let pairs = self.recent[..WINDOW].iter().zip(&self.recent[lag..]);
            let diff: f32 = pairs.map(|(a, b)| (a - b) * (a - b)).sum();
            sum += diff;
            *slot = diff * lag as f32 / sum.max(1e-12);
        }
        let dip = |i: &usize| d[*i] <= d[*i - 1] && d[*i] < d[*i + 1];
        let lags = || (MIN_LAG..=MAX_LAG).filter(dip);
        let i = lags()
            .find(|i| d[*i] < CLEAR)
            .or_else(|| lags().min_by(|a, b| d[*a].total_cmp(&d[*b])).filter(|i| d[*i] < VOICED))?;
        let bend = d[i - 1] - 2.0 * d[i] + d[i + 1];
        Some(i as f32 + 0.5 * (d[i - 1] - d[i + 1]) / bend)
    }
}

impl Default for PitchTracker {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dsp::testsig::{noise, voice};
    use crate::dsp::{BLOCK, SAMPLE_RATE};

    fn track(x: &[f32]) -> Vec<Estimate> {
        let mut t = PitchTracker::new();
        x.as_chunks::<BLOCK>().0.iter().map(|b| t.push(b)).collect()
    }

    #[test]
    fn finds_the_pitch() {
        for f0 in [75.0, 110.0, 220.0, 330.0, 480.0, 600.0, 750.0] {
            let e = track(&voice(f0, 1000.0, 0.6))[50];
            let found = SAMPLE_RATE as f32 / e.period;
            assert!(e.voiced && (found / f0 - 1.0).abs() < 0.02, "{f0} Hz yerine {found}: {e:?}");
        }
    }

    #[test]
    fn no_octave_jumps() {
        for e in &track(&voice(110.0, 700.0, 2.0))[10..] {
            let found = SAMPLE_RATE as f32 / e.period;
            assert!(e.voiced && (105.0..115.0).contains(&found), "{found}: {e:?}");
        }
    }

    /// Perde kayarken tahmin, söylediği ana ait olmalı; yoksa ses kaymada bozulur.
    #[test]
    fn the_estimate_belongs_to_its_time() {
        let (from, speed) = (120.0f64, 300.0);
        let turns = |t: f64| from * t + speed * t * t / 2.0;
        let x: Vec<f32> = (0..48_000)
            .map(|i| {
                let phase = turns(i as f64 / 48_000.0) * std::f64::consts::TAU;
                (1..5).map(|k| 0.2 * (phase * k as f64).sin() as f32 / k as f32).sum()
            })
            .collect();
        let errors: Vec<f64> = track(&x)
            .iter()
            .enumerate()
            .skip(10)
            .map(|(n, e)| {
                let at = ((n + 1) * BLOCK - PitchTracker::CENTER_DELAY) as f64 / 48_000.0;
                48_000.0 / e.period as f64 / (from + speed * at) - 1.0
            })
            .collect();
        let mean = errors.iter().sum::<f64>() / errors.len() as f64;
        // Kısa dalgalarda pencerenin ortası birkaç ms daha geridedir; bu hızda %0,7 eder.
        assert!(mean.abs() < 0.009, "ortalama kayma %{:.2}", mean * 100.0);
    }

    #[test]
    fn noise_and_silence_are_unvoiced() {
        let unvoiced = |x: &[f32]| {
            let all = track(x);
            all.iter().filter(|e| !e.voiced && e.period == UNVOICED).count() as f32
                / all.len() as f32
        };
        assert!(unvoiced(&noise(3.0)) >= 0.9, "{}", unvoiced(&noise(3.0)));
        assert_eq!(unvoiced(&vec![0.0; 48_000]), 1.0);
    }
}

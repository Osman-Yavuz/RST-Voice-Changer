//! Perdeyi ve ses karakterini birbirinden bağımsız değiştirir (TD-PSOLA).
//!
//! Ses, perdenin periyoduna göre tanelere bölünür. Taneleri sıklaştırmak perdeyi
//! yükseltir; her tanenin kendisini sıkıştırmak ağız boşluğunu küçültür.

use super::tracker::{Estimate, PitchTracker, UNVOICED};
use super::{BLOCK, Block, SAMPLE_RATE};
use std::f64::consts::PI;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Pitch {
    /// Yarım ses cinsinden, -12..=12.
    Shift(f32),
    /// Konuşmadan bağımsız sabit perde, 70..=400 Hz.
    Fixed(f32),
}

/// Halkaların boyu. Motorun baktığı en eski ve en yeni yer arasından çok uzundur.
const RING: usize = 8192;
/// Bir tanenin çıkıştaki en büyük yarı boyu.
const MAX_HALF: f64 = 880.0;
/// Perde tahminlerinin kaç blok geriye saklandığı.
const HISTORY: usize = 8;

/// Zamanlar, `start` ile başlayan örnek sayacıdır; giriş ve çıkış aynı sayacı kullanır.
pub(crate) struct Psola {
    tracker: PitchTracker,
    /// En yenisi sonda.
    estimates: [Estimate; HISTORY],
    input: Box<[f32]>,
    output: Box<[f32]>,
    weight: Box<[f32]>,
    /// Girişte yazılacak sıradaki yer.
    end: usize,
    /// Çıkışta sıradaki tanenin ortası.
    next: f64,
    /// Girişte en son tanenin kesildiği yer.
    mark: f64,
    /// O tanenin periyodu.
    period: f64,
    pitch: Pitch,
    formant: f64,
}

impl Psola {
    /// Bir tanenin çıkıştaki başı (880), kesildiği yere uzaklığı (343) ve girişteki
    /// sonu (686) için gereken bekleme.
    pub const LATENCY: usize = 1920;

    pub fn new() -> Self {
        let ring = || vec![0.0; RING].into_boxed_slice();
        let start = (RING - Self::LATENCY) as f64 + MAX_HALF;
        Psola {
            tracker: PitchTracker::new(),
            estimates: [Estimate { period: UNVOICED, voiced: false }; HISTORY],
            input: ring(),
            output: ring(),
            weight: ring(),
            end: RING,
            next: start,
            mark: start,
            period: UNVOICED as f64,
            pitch: Pitch::Shift(0.0),
            formant: 1.0,
        }
    }

    /// `formant` yarım ses cinsindendir, -5..=6. Aralık dışındaki değerler kırpılır.
    pub fn set(&mut self, pitch: Pitch, formant: f32) {
        // Sayı olmayan bir değer tane aralığını bozup döngüyü kilitleyebilirdi.
        let safe = |v: f32, low, high| if v.is_finite() { v.clamp(low, high) } else { 0.0 };
        self.pitch = match pitch {
            Pitch::Shift(st) => Pitch::Shift(safe(st, -12.0, 12.0)),
            Pitch::Fixed(hz) => Pitch::Fixed(safe(hz, 70.0, 400.0).max(70.0)),
        };
        self.formant = 2f64.powf(safe(formant, -5.0, 6.0) as f64 / 12.0);
    }

    pub fn process(&mut self, block: &mut Block) {
        for (i, x) in block.iter().enumerate() {
            self.input[(self.end + i) % RING] = *x;
        }
        self.end += BLOCK;
        self.estimates.rotate_left(1);
        self.estimates[HISTORY - 1] = self.tracker.push(block);

        let ready = self.end - Self::LATENCY;
        while self.next - MAX_HALF < ready as f64 {
            self.place_grain();
        }
        for (i, y) in block.iter_mut().enumerate() {
            let at = (ready - BLOCK + i) % RING;
            *y = self.output[at] / self.weight[at].max(0.5);
            self.output[at] = 0.0;
            self.weight[at] = 0.0;
        }
    }

    fn place_grain(&mut self) {
        let center = self.next;
        let Estimate { period, voiced } = self.estimate_at(center);
        let period = period as f64;
        if voiced {
            // Kesme yerleri periyot periyot ilerler: taneler dalganın hep aynı yerinden başlar.
            // Adım önceki tanenin periyodudur; ayar değişmemişse `mark` ile `center` çakışır.
            self.mark += ((center - self.mark) / self.period).round() * self.period;
        } else {
            self.mark = center;
        }
        self.period = period;

        let half = (period / self.formant).min(MAX_HALF);
        let first = (center - half).ceil() as usize;
        let last = (center + half).floor() as usize;
        for at in first..=last {
            let d = at as f64 - center;
            let window = (0.5 + 0.5 * (PI * d / half).cos()) as f32;
            self.output[at % RING] += window * self.read(self.mark + d * self.formant);
            self.weight[at % RING] += window;
        }

        self.next += match self.pitch {
            _ if !voiced => period,
            Pitch::Shift(st) => period / 2f64.powf(st as f64 / 12.0),
            Pitch::Fixed(hz) => SAMPLE_RATE as f64 / hz as f64,
        };
    }

    fn estimate_at(&self, time: f64) -> Estimate {
        let newest = (self.end - PitchTracker::CENTER_DELAY) as f64;
        let back = ((newest - time) / BLOCK as f64).round().max(0.0) as usize;
        self.estimates[HISTORY - 1 - back.min(HISTORY - 1)]
    }

    /// Girişin iki örnek arasındaki değeri (kübik).
    fn read(&self, time: f64) -> f32 {
        let i = time.floor() as usize;
        let t = (time - time.floor()) as f32;
        let at = |k: usize| self.input[(i + k - 1) % RING];
        let (a, b, c, d) = (at(0), at(1), at(2), at(3));
        let c1 = 0.5 * (c - a);
        let c2 = a - 2.5 * b + 2.0 * c - 0.5 * d;
        let c3 = 0.5 * (d - a) + 1.5 * (b - c);
        ((c3 * t + c2) * t + c1) * t + b
    }
}

impl Default for Psola {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dsp::BLOCK;
    use crate::dsp::testsig::*;

    fn run(pitch: Pitch, formant: f32, x: &[f32]) -> Vec<f32> {
        let mut p = Psola::new();
        p.set(pitch, formant);
        let mut out = x.to_vec();
        out.as_chunks_mut::<BLOCK>().0.iter_mut().for_each(|b| p.process(b));
        out
    }

    fn close(found: f32, wanted: f32, margin: f32, what: &str) {
        assert!((found / wanted - 1.0).abs() < margin, "{what}: {wanted} yerine {found}");
    }

    #[test]
    fn pitch_moves_by_the_requested_amount() {
        // 600 Hz: bağıran ya da gülen biri.
        for f0 in [110.0, 220.0, 600.0] {
            let x = voice(f0, 1000.0, 1.0);
            for st in [-9.0, -4.0, 5.0, 11.0] {
                let found = f0_of(&run(Pitch::Shift(st), 0.0, &x)).expect("perde kayboldu");
                close(found, f0 * 2f32.powf(st / 12.0), 0.03, &format!("{f0} Hz {st}"));
            }
        }
    }

    #[test]
    fn pitch_change_keeps_the_formant() {
        let y = run(Pitch::Shift(7.0), 0.0, &voice(120.0, 1000.0, 1.0));
        close(formant_of(&y), 1000.0, 0.15, "rezonans");
    }

    #[test]
    fn formant_moves_alone() {
        let y = run(Pitch::Shift(0.0), 5.0, &voice(120.0, 1000.0, 1.0));
        close(f0_of(&y).expect("perde kayboldu"), 120.0, 0.03, "perde");
        close(formant_of(&y), 1335.0, 0.12, "rezonans");
    }

    #[test]
    fn fixed_pitch_is_monotone() {
        let y = run(Pitch::Fixed(110.0), 0.0, &glide(100.0, 200.0, 1000.0, 2.0));
        for part in y[9600..].as_chunks::<9600>().0 {
            let found = f0_of(part).expect("perde kayboldu");
            assert!((107.0..113.0).contains(&found), "{found}");
        }
    }

    #[test]
    fn unchanged_settings_are_transparent() {
        let x = voice(140.0, 800.0, 1.0);
        let y = run(Pitch::Shift(0.0), 0.0, &x);
        let same = similarity(&x[9600..40_000], &y[9600 + Psola::LATENCY..][..30_400]);
        assert!(same > 0.95, "benzerlik {same}");
    }

    #[test]
    fn hiss_stays_hiss() {
        let x = noise(1.0);
        for (pitch, formant) in [(11.0, 0.0), (11.0, 6.0), (-9.0, -5.0)] {
            let y = run(Pitch::Shift(pitch), formant, &x);
            let level = rms(&y[9600..]) / rms(&x);
            assert!((0.5..2.0).contains(&level), "{pitch} {formant}: {level}");
            assert_eq!(f0_of(&y), None, "{pitch} {formant}");
        }
    }

    #[test]
    fn voices_outside_the_range_do_not_drop_out() {
        for f0 in [55.0, 700.0] {
            for st in [-9.0, 0.0, 11.0] {
                let y = &run(Pitch::Shift(st), 0.0, &voice(f0, 1000.0, 1.0))[9600..];
                for part in y.as_chunks::<2400>().0 {
                    assert!(rms(part) > 0.25 * rms(y), "{f0} Hz {st}: {}", rms(part) / rms(y));
                }
            }
        }
    }
}

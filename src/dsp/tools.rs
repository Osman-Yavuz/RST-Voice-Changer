//! Mikrofon ve hoparlör zincirlerinin ortak parçaları.

use super::SAMPLE_RATE;
use super::biquad::Biquad;
use super::limiter::CEILING;
use super::parts::Follow;
use super::tune::band;

pub fn gain(db: f32) -> f32 {
    10f32.powf(db / 20.0)
}

pub fn decibel(level: f32) -> f32 {
    20.0 * level.max(1e-6).log10()
}

/// Ayarı yaklaşık 20 ms'de yerine götürür; ani değişim çıtlar.
pub struct Smooth {
    pub now: f32,
    goal: f32,
}

impl Smooth {
    pub fn new(v: f32) -> Self {
        Smooth { now: v, goal: v }
    }

    pub fn set(&mut self, goal: f32) {
        self.goal = goal;
    }

    pub fn step(&mut self) -> f32 {
        let gap = self.goal - self.now;
        self.now = if gap.abs() < 1e-5 { self.goal } else { self.now + gap * 0.004 };
        self.now
    }
}

/// On bantlı ekolayzır, tek kanal.
pub struct Equalizer {
    filters: [Biquad; 10],
    now: [i16; 10],
}

impl Equalizer {
    pub fn new() -> Self {
        Equalizer { filters: std::array::from_fn(|i| band(i, 0.0)), now: [0; 10] }
    }

    pub fn set(&mut self, bands: &[i16; 10]) {
        for (i, (now, db)) in self.now.iter_mut().zip(bands).enumerate() {
            if now != db {
                *now = *db;
                self.filters[i].retune(band(i, *db as f64));
            }
        }
    }

    pub fn step(&mut self, x: f32) -> f32 {
        self.filters.iter_mut().fold(x, |x, f| f.step(x))
    }
}

/// Süzgeci karışımla açıp kapatır: kapalıyken ses hiç değişmez.
pub struct Switched<const N: usize> {
    filters: [Biquad; N],
    mix: Smooth,
    now: i16,
}

impl<const N: usize> Switched<N> {
    pub fn new(make: impl Fn(usize) -> Biquad) -> Self {
        Switched { filters: std::array::from_fn(make), mix: Smooth::new(0.0), now: 0 }
    }

    /// Sıfır kapatır. Kapanırken süzgeç eski ayarında kalır.
    pub fn set(&mut self, v: i16, make: impl Fn(usize) -> Biquad) {
        if v != self.now {
            self.now = v;
            self.mix.set(if v == 0 { 0.0 } else { 1.0 });
            if v != 0 {
                self.filters.iter_mut().enumerate().for_each(|(i, f)| f.retune(make(i)));
            }
        }
    }

    pub fn step(&mut self, x: f32) -> f32 {
        let y = self.filters.iter_mut().fold(x, |x, f| f.step(x));
        x + (y - x) * self.mix.step()
    }
}

/// Yüksek sesi kısar, kalanı yükseltir.
pub struct Compressor {
    level: Follow,
    /// dB.
    threshold: f32,
    ratio: f32,
    makeup: f32,
    amount: Smooth,
}

impl Compressor {
    /// `threshold`, `ratio` ve `makeup` düğmenin sonundaki değerlerdir.
    pub fn new(rise_ms: f32, fall_ms: f32, threshold: f32, ratio: f32, makeup: f32) -> Self {
        let level = Follow::new(rise_ms, fall_ms);
        Compressor { level, threshold, ratio, makeup, amount: Smooth::new(0.0) }
    }

    pub fn set(&mut self, amount: f32) {
        self.amount.set(amount);
    }

    /// `peak`, kanalların en yükseği. Uygulanacak kazancı verir.
    pub fn step(&mut self, peak: f32) -> f32 {
        const KNEE: f32 = 8.0;
        let (a, level) = (self.amount.step(), self.level.step(peak));
        if a == 0.0 {
            return 1.0;
        }
        let over = decibel(level) - self.threshold;
        let over = if over <= -KNEE / 2.0 {
            0.0
        } else if over < KNEE / 2.0 {
            (over + KNEE / 2.0).powi(2) / (2.0 * KNEE)
        } else {
            over
        };
        gain(a * (self.makeup - over * (1.0 - 1.0 / self.ratio)))
    }
}

/// İki kanalı birlikte tutan sınırlayıcı. 2 ms ileri bakar: yüksek ses gelmeden önce yavaşça
/// kısar, bu yüzden müzikte çatırdamaz.
pub struct Ceiling {
    wait: [[f32; 2]; Self::AHEAD],
    need: [f32; Self::AHEAD],
    least: [f32; Self::AHEAD],
    /// `least` değerlerinin toplamı.
    sum: f64,
    at: usize,
    held: f32,
}

impl Ceiling {
    pub const AHEAD: usize = 96;

    pub fn new() -> Self {
        Ceiling {
            wait: [[0.0; 2]; Self::AHEAD],
            need: [1.0; Self::AHEAD],
            least: [1.0; Self::AHEAD],
            sum: Self::AHEAD as f64,
            at: 0,
            held: 1.0,
        }
    }

    pub fn step(&mut self, x: [f32; 2]) -> [f32; 2] {
        // 120 ms'de bırakır.
        const BACK: f32 = 1.0 / (0.12 * SAMPLE_RATE as f32);
        let peak = x[0].abs().max(x[1].abs());
        self.need[self.at] = if peak > CEILING { CEILING / peak } else { 1.0 };
        let least = self.need.iter().fold(1.0f32, |m, v| m.min(*v));
        self.held = least.min(self.held + (1.0 - self.held) * BACK);
        self.sum += (self.held - self.least[self.at]) as f64;
        self.least[self.at] = self.held;
        let old = std::mem::replace(&mut self.wait[self.at], x);
        self.at = (self.at + 1) % Self::AHEAD;
        let g = ((self.sum / Self::AHEAD as f64) as f32).min(1.0);
        old.map(|v| (v * g).clamp(-CEILING, CEILING))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dsp::testsig::*;

    #[test]
    fn a_flat_equalizer_changes_nothing() {
        let mut e = Equalizer::new();
        assert!(noise(0.5).iter().all(|x| (e.step(*x) - x).abs() < 1e-6));
    }

    #[test]
    fn the_ceiling_holds_and_leaves_quiet_sound_alone() {
        let mut c = Ceiling::new();
        let x = noise(1.0);
        for (i, v) in x.iter().enumerate() {
            let loud = if i % 9000 < 3000 { 12.0 } else { 1.0 };
            let y = c.step([v * loud, -v * loud]);
            assert!(y[0].abs() <= CEILING && y[1].abs() <= CEILING);
        }
        let mut c = Ceiling::new();
        for (i, v) in x.iter().enumerate() {
            let y = c.step([*v, 0.5 * v]);
            let old = if i < Ceiling::AHEAD { 0.0 } else { x[i - Ceiling::AHEAD] };
            assert!((y[0] - old).abs() < 1e-5 && (y[1] - 0.5 * old).abs() < 1e-5);
        }
    }

    /// Sınıra dayanan bir bas sesi bozulmaz: çıkan dalga hâlâ sinüstür.
    #[test]
    fn the_ceiling_does_not_crackle() {
        let wave = |i: usize| (i as f32 * std::f32::consts::TAU / 800.0).sin();
        let mut c = Ceiling::new();
        let y: Vec<f32> = (0..48_000).map(|i| c.step([3.0 * wave(i); 2])[0]).collect();
        let x: Vec<f32> = (0..48_000).map(wave).collect();
        let same = similarity(&x[24_000..40_000], &y[24_000 + Ceiling::AHEAD..][..16_000]);
        assert!(same > 0.999, "{same}");
    }

    #[test]
    fn the_compressor_narrows_the_gap() {
        let level = |loud: f32, amount: f32| {
            let mut c = Compressor::new(5.0, 120.0, -30.0, 4.0, 8.0);
            c.set(amount);
            let y: Vec<f32> = noise(1.0).iter().map(|x| x * loud * c.step(x * loud)).collect();
            decibel(rms(&y[24_000..]))
        };
        let gap = |amount: f32| level(1.0, amount) - level(0.03, amount);
        assert!((gap(0.0) - 30.5).abs() < 0.5, "{}", gap(0.0));
        assert!(gap(1.0) < 22.0, "{}", gap(1.0));
    }
}

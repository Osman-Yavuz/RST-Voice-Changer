//! Perdeden sonra eklenen efektler.

use super::biquad::Biquad;
use super::{Block, SAMPLE_RATE, fade};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Effect {
    None,
    Radio,
    Cave,
}

pub(crate) struct Effects {
    current: Effect,
    wanted: Effect,
    radio: Radio,
    cave: Cave,
}

impl Effects {
    pub fn new() -> Self {
        Effects {
            current: Effect::None,
            wanted: Effect::None,
            radio: Radio::new(),
            cave: Cave::new(),
        }
    }

    pub fn set(&mut self, effect: Effect) {
        self.wanted = effect;
    }

    pub fn process(&mut self, block: &mut Block) {
        let (from, to) = (self.current, self.wanted);
        if from == to {
            block.iter_mut().for_each(|x| *x = self.step(to, *x));
            return;
        }
        // Yeni efekt boş başlar ve bir blok boyunca eskisinin yerine geçer.
        match to {
            Effect::None => {}
            Effect::Radio => self.radio = Radio::new(),
            Effect::Cave => self.cave.clear(),
        }
        let (old, new) = (block.map(|x| self.step(from, x)), block.map(|x| self.step(to, x)));
        *block = fade(&old, &new);
        self.current = to;
    }

    fn step(&mut self, effect: Effect, x: f32) -> f32 {
        match effect {
            Effect::None => x,
            Effect::Radio => self.radio.step(x),
            Effect::Cave => self.cave.step(x),
        }
    }
}

/// Dar bant ve hafif bozulma.
struct Radio([Biquad; 4]);

impl Radio {
    fn new() -> Self {
        let (low, high) = (|| Biquad::highpass(300.0), || Biquad::lowpass(3000.0));
        Radio([low(), low(), high(), high()])
    }

    fn step(&mut self, x: f32) -> f32 {
        let y = self.0.iter_mut().fold(x, |x, f| f.step(x));
        // Dar bant sesin gücünü azaltır; 0,6 onu diğer seslerle aynı yüksekliğe getirir.
        0.6 * (3.0 * y).tanh()
    }
}

/// Schroeder yankısı: yan yana dört tarak, ardından iki tüm geçiren süzgeç.
struct Cave {
    combs: [Echo; 4],
    spread: [Echo; 2],
}

impl Cave {
    const DECAY_SECS: f32 = 1.8;
    const WET: f32 = 0.35;

    fn new() -> Self {
        // Boylar ortak bölensizdir; yoksa yankılar üst üste binip metalik tınlar.
        let comb = |len: usize| {
            let passes = len as f32 / (SAMPLE_RATE as f32 * Self::DECAY_SECS);
            Echo::new(len, 10f32.powf(-3.0 * passes))
        };
        Cave {
            combs: [1601, 1687, 2053, 2251].map(comb),
            spread: [Echo::new(347, 0.7), Echo::new(113, 0.7)],
        }
    }

    fn clear(&mut self) {
        self.combs.iter_mut().chain(&mut self.spread).for_each(Echo::clear);
    }

    fn step(&mut self, x: f32) -> f32 {
        let wet = self.combs.iter_mut().map(|c| c.comb(x)).sum::<f32>() / 4.0;
        let wet = self.spread.iter_mut().fold(wet, |x, a| a.allpass(x));
        x * (1.0 - Self::WET) + wet * Self::WET
    }
}

/// Geri beslemeli gecikme hattı.
struct Echo {
    line: Box<[f32]>,
    at: usize,
    gain: f32,
}

impl Echo {
    fn new(len: usize, gain: f32) -> Self {
        Echo { line: vec![0.0; len].into_boxed_slice(), at: 0, gain }
    }

    fn clear(&mut self) {
        self.line.fill(0.0);
    }

    fn comb(&mut self, x: f32) -> f32 {
        let old = self.line[self.at];
        self.push(x + old * self.gain);
        old
    }

    fn allpass(&mut self, x: f32) -> f32 {
        let old = self.line[self.at];
        let new = x + old * self.gain;
        self.push(new);
        old - new * self.gain
    }

    fn push(&mut self, x: f32) {
        // Sönen yankıda kalan aşırı küçük sayılar işlemciyi yavaşlatır.
        self.line[self.at] = if x.abs() < 1e-15 { 0.0 } else { x };
        self.at = (self.at + 1) % self.line.len();
    }
}

impl Default for Effects {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dsp::testsig::rms;
    use crate::dsp::{BLOCK, SAMPLE_RATE};

    const ALL: [Effect; 3] = [Effect::None, Effect::Radio, Effect::Cave];

    fn sine(hz: f32, secs: f32) -> Vec<f32> {
        let w = hz * std::f32::consts::TAU / SAMPLE_RATE as f32;
        (0..(secs * SAMPLE_RATE as f32) as usize).map(|i| 0.1 * (i as f32 * w).sin()).collect()
    }

    /// Efekt, sırası gelen blokta `effect(blok)` olur.
    fn run(effect: impl Fn(usize) -> Effect, x: &[f32]) -> Vec<f32> {
        let mut e = Effects::new();
        let mut out = x.to_vec();
        for (i, b) in out.as_chunks_mut::<BLOCK>().0.iter_mut().enumerate() {
            e.set(effect(i));
            e.process(b);
        }
        out
    }

    fn db(ratio: f32) -> f32 {
        20.0 * ratio.max(1e-20).log10()
    }

    #[test]
    fn radio_keeps_only_the_middle() {
        let level = |hz| rms(&run(|_| Effect::Radio, &sine(hz, 0.5))[9600..]);
        for hz in [100.0, 8000.0] {
            let drop = db(level(hz) / level(1000.0));
            assert!(drop < -15.0, "{hz} Hz: {drop} dB");
        }
    }

    #[test]
    fn cave_rings_and_dies_out() {
        let mut x = vec![0.0; 5 * 48_000];
        x[0] = 1.0;
        let y = run(|_| Effect::Cave, &x);
        let peak = |from: usize| db(y[from..][..4800].iter().fold(0.0, |m, v| m.max(v.abs())));
        assert!(peak(14_400) > -60.0, "{}", peak(14_400));
        assert!(peak(192_000) < -80.0, "{}", peak(192_000));
    }

    #[test]
    fn cave_forgets_the_old_echo() {
        let mut x = vec![0.0; 48_000];
        x[..9600].copy_from_slice(&sine(440.0, 0.2));
        let y = run(|i| if (20..30).contains(&i) { Effect::None } else { Effect::Cave }, &x);
        assert!(rms(&y[9600..10_080]) > 1e-4, "yankı hiç başlamadı");
        assert_eq!(rms(&y[30 * BLOCK..]), 0.0);
    }

    #[test]
    fn none_is_bit_exact() {
        let x = sine(440.0, 0.2);
        assert_eq!(run(|_| Effect::None, &x), x);
    }

    #[test]
    fn effect_changes_fade() {
        let x = sine(200.0, 1.0);
        let jump = |y: &[f32]| y.windows(2).fold(0.0f32, |m, w| m.max((w[1] - w[0]).abs()));
        for from in ALL {
            for to in ALL {
                let steady = jump(&run(|_| from, &x)).max(jump(&run(|_| to, &x)));
                let changing = jump(&run(|i| if i / 7 % 2 == 0 { from } else { to }, &x));
                assert!(changing <= 2.0 * steady, "{from:?}-{to:?}: {changing} / {steady}");
            }
        }
    }
}

//! Zincirin son halkası: ani yüksek sesi keser.

use super::{Block, SAMPLE_RATE};

pub const CEILING: f32 = 0.89;
const RELEASE_SECS: f32 = 0.08;

pub struct Limiter {
    gain: f32,
    release: f32,
}

impl Limiter {
    pub fn new() -> Self {
        Limiter { gain: 1.0, release: 1.0 - (-1.0 / (RELEASE_SECS * SAMPLE_RATE as f32)).exp() }
    }

    pub fn process(&mut self, block: &mut Block) {
        for x in block {
            if x.abs() * self.gain > CEILING {
                self.gain = CEILING / x.abs();
            }
            *x *= self.gain;
            self.gain += (1.0 - self.gain) * self.release;
        }
    }
}

impl Default for Limiter {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dsp::BLOCK;

    fn sine(amp: f32) -> impl Fn(usize) -> f32 {
        move |i| amp * (i as f32 * 440.0 * std::f32::consts::TAU / SAMPLE_RATE as f32).sin()
    }

    fn run(l: &mut Limiter, blocks: usize, f: impl Fn(usize) -> f32) -> Vec<f32> {
        let mut out = vec![];
        for b in 0..blocks {
            let mut block: Block = std::array::from_fn(|i| f(b * BLOCK + i));
            l.process(&mut block);
            out.extend(block);
        }
        out
    }

    #[test]
    fn never_exceeds_the_ceiling() {
        let mut l = Limiter::new();
        for amp in [0.1, 8.0, 0.1, 2.0] {
            let out = run(&mut l, 20, sine(amp));
            assert!(out.iter().all(|y| y.abs() <= CEILING + 1e-6), "genlik {amp}");
        }
    }

    #[test]
    fn quiet_sound_is_untouched() {
        let out = run(&mut Limiter::new(), 20, sine(0.5));
        for (i, y) in out.iter().enumerate() {
            assert_eq!(y.to_bits(), sine(0.5)(i).to_bits());
        }
    }

    #[test]
    fn recovers_after_a_peak() {
        let mut l = Limiter::new();
        let out = run(&mut l, 60, |i| if i == 0 { 8.0 } else { 0.1 });
        assert!(out[1] < 0.02, "tepeden hemen sonra ses kısık olmalı: {}", out[1]);
        assert!(out[SAMPLE_RATE as usize / 2] / 0.1 > 0.99);
    }
}

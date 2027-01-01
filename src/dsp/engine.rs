//! Bütün parçaları sırayla bağlar.

use super::denoise::Denoise;
use super::effects::{Effect, Effects};
use super::limiter::Limiter;
use super::psola::{Pitch, Psola};
use super::{BLOCK, Block, fade};
use crate::presets::Preset;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Params {
    /// Kapalıyken ses değişmeden, aynı gecikmeyle geçer.
    pub enabled: bool,
    pub denoise: bool,
    pub pitch: Pitch,
    pub formant: f32,
    pub effect: Effect,
    /// Sese özel üç ayar, yüzde.
    pub own: [u8; 3],
}

impl Params {
    pub fn from_preset(p: &Preset, denoise: bool) -> Self {
        Params {
            enabled: true,
            denoise,
            pitch: p.pitch,
            formant: p.formant,
            effect: p.effect,
            own: p.own(),
        }
    }
}

const DELAY_BLOCKS: usize = Engine::LATENCY / BLOCK;
const _: () = assert!(Engine::LATENCY.is_multiple_of(BLOCK));

pub struct Engine {
    denoise: Denoise,
    psola: Psola,
    effects: Effects,
    limiter: Limiter,
    /// Değişmemiş ses, motorun gecikmesi kadar bekletilir. En eskisi başta.
    original: [Block; DELAY_BLOCKS],
    on: bool,
    wanted: bool,
}

impl Engine {
    /// 50 ms. Hiçbir ayar bunu değiştirmez.
    pub const LATENCY: usize = Denoise::LATENCY + Psola::LATENCY;

    /// Motoru, sesi işleyecek iş parçacığında kur. Gürültü kütüphanesinin hazırlığı iş
    /// parçacığına özeldir; taşınan motor ilk bloğunda bellek ayırır.
    pub fn new() -> Self {
        Engine {
            denoise: Denoise::new(),
            psola: Psola::new(),
            effects: Effects::new(),
            limiter: Limiter::new(),
            original: [[0.0; BLOCK]; DELAY_BLOCKS],
            on: false,
            wanted: false,
        }
    }

    pub fn set(&mut self, p: Params) {
        self.wanted = p.enabled;
        self.denoise.set(p.denoise);
        self.psola.set(p.pitch, p.formant, p.effect.manner(p.own));
        self.effects.set(p.effect, p.own);
    }

    pub fn process(&mut self, block: &mut Block) {
        // Tek bir bozuk sayı süzgeçlerde kalıp sesi sonsuza dek bozardı. Ayrıca gürültü
        // kütüphanesinin altındaki easyfft 0.4.2, NaN görünce tanımsız davranışa giriyor.
        // Bu satır kaldırılırsa `broken_samples_do_not_poison_the_engine` çöker.
        for x in block.iter_mut() {
            *x = if x.is_finite() { x.clamp(-1.0, 1.0) } else { 0.0 };
        }
        let original = self.original[0];
        self.original.rotate_left(1);
        self.original[DELAY_BLOCKS - 1] = *block;

        // Kapalıyken de çalışır: açıldığında hazır olur ve işlemci yükü değişmez.
        self.denoise.process(block);
        let mut air = [0.0; BLOCK];
        self.psola.process(block, &mut air);
        self.effects.process(block, &air);
        self.limiter.process(block);

        match (self.on, self.wanted) {
            (true, true) => {}
            (false, false) => *block = original,
            (false, true) => *block = fade(&original, block),
            (true, false) => *block = fade(block, &original),
        }
        self.on = self.wanted;
    }
}

impl Default for Engine {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dsp::limiter::CEILING;
    use crate::dsp::testsig::*;
    use crate::presets::PRESETS;

    const PLAIN: Params = Params {
        enabled: true,
        denoise: false,
        pitch: Pitch::Shift(0.0),
        formant: 0.0,
        effect: Effect::Own,
        own: [0; 3],
    };

    /// Her bloktan önce `params(blok)` ayarlanır.
    fn feed(e: &mut Engine, params: impl Fn(usize) -> Params, x: &[f32]) -> Vec<f32> {
        let mut out = x.to_vec();
        for (i, b) in out.as_chunks_mut::<BLOCK>().0.iter_mut().enumerate() {
            e.set(params(i));
            e.process(b);
        }
        out
    }

    fn run(p: Params, x: &[f32]) -> Vec<f32> {
        feed(&mut Engine::new(), |_| p, x)
    }

    #[test]
    fn switched_off_is_your_own_voice() {
        assert_eq!(Engine::LATENCY, 2400);
        let x = voice(140.0, 900.0, 1.0);
        let off = Params { enabled: false, ..Params::from_preset(&PRESETS[3], true) };
        let y = run(off, &x);
        for (i, y) in y.iter().enumerate().skip(4800) {
            assert!((y - x[i - Engine::LATENCY]).abs() < 1e-6, "{i}");
        }
    }

    #[test]
    fn latency_never_changes() {
        let x = glide(100.0, 180.0, 900.0, 1.5);
        for denoise in [false, true] {
            let y = run(Params { denoise, ..PLAIN }, &x);
            let score = |lag: usize| similarity(&x[30_000..50_000], &y[30_000 + lag..][..20_000]);
            let best = (2000..2800).max_by(|a, b| score(*a).total_cmp(&score(*b))).unwrap();
            assert!(best.abs_diff(Engine::LATENCY) <= 48, "gürültü azaltma {denoise}: {best}");
        }
    }

    #[test]
    fn noise_reduction_reduces_noise() {
        let on = Params { denoise: true, ..PLAIN };
        let drop =
            |x: &[f32]| 20.0 * (rms(&run(PLAIN, x)[48_000..]) / rms(&run(on, x)[48_000..])).log10();
        // Bilgisayar fanı gibi: boğuk ve konuşmadan kısık (yaklaşık -30 dB).
        let mut last = 0.0;
        let fan: Vec<f32> = noise(3.0)
            .iter()
            .map(|x| {
                last += 0.15 * (x - last);
                last * 0.6
            })
            .collect();
        let (fan, speech) = (drop(&fan), drop(&voice(120.0, 1000.0, 3.0)));
        assert!(fan >= 10.0, "fan yalnızca {fan} dB düştü");
        assert!(speech <= 6.0, "ses {speech} dB düştü");
    }

    #[test]
    fn silence_stays_silent() {
        let mut x = voice(120.0, 1000.0, 0.5);
        x.resize(6 * 48_000, 0.0);
        for p in &PRESETS {
            for denoise in [false, true] {
                let y = run(Params::from_preset(p, denoise), &x);
                assert!(rms(&y[4800..24_000]) > 0.005, "{} hiç ses vermedi", p.id);
                let loudest = y[264_000..].iter().fold(0.0f32, |m, v| m.max(v.abs()));
                assert!(loudest < 1e-5, "{} {denoise}: {loudest}", p.id);
            }
        }
    }

    /// Ses değiştirince karşı taraf sesi açıp kısmak zorunda kalmaz.
    #[test]
    fn every_voice_is_about_as_loud_as_your_own() {
        let x = voice(130.0, 900.0, 2.0);
        let level = |p: &Preset| rms(&run(Params::from_preset(p, false), &x)[48_000..]);
        let own = level(&PRESETS[0]);
        for p in &PRESETS {
            let db = 20.0 * (level(p) / own).log10();
            assert!(db.abs() < 6.0, "{}: {db} dB", p.id);
        }
    }

    /// Hiçbir sürgü boşuna durmaz: uçtan uca çekilince ses en az onda bir değişir.
    #[test]
    fn every_setting_is_heard() {
        let mut x = glide(110.0, 150.0, 900.0, 1.0);
        x.resize(96_000, 0.0);
        for p in &PRESETS {
            for k in 0..3 {
                let at = |v: u8| {
                    let mut params = Params::from_preset(p, false);
                    params.own[k] = v;
                    run(params, &x)
                };
                let (low, high) = (at(0), at(100));
                let gap: Vec<f32> = low.iter().zip(&high).map(|(a, b)| a - b).collect();
                let change = rms(&gap) / rms(&low);
                assert!(change > 0.1, "{} {}: {change}", p.id, p.knobs[k].name());
            }
        }
    }

    #[test]
    fn broken_samples_do_not_poison_the_engine() {
        let p = Params { denoise: true, pitch: Pitch::Shift(-4.0), ..PLAIN };
        let mut e = Engine::new();
        let mut x = voice(110.0, 1000.0, 0.2);
        for (i, v) in
            [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 1e30, -1e30].iter().cycle().enumerate()
        {
            if i * 37 >= x.len() {
                break;
            }
            x[i * 37] = *v;
        }
        let y = feed(&mut e, |_| p, &x);
        assert!(y.iter().all(|v| v.abs() <= CEILING + 1e-6));
        let y = feed(&mut e, |_| p, &voice(110.0, 1000.0, 2.0));
        let found = f0_of(&y[48_000..]).expect("perde kayboldu");
        assert!((found / 87.3 - 1.0).abs() < 0.03, "{found}");
    }

    #[test]
    fn loud_sound_stays_under_the_ceiling() {
        let shout: Vec<f32> =
            voice(150.0, 900.0, 1.0).iter().map(|v| (v * 8.0).clamp(-1.0, 1.0)).collect();
        for p in &PRESETS {
            let y = run(Params::from_preset(p, false), &shout);
            let loudest = y.iter().fold(0.0f32, |m, v| m.max(v.abs()));
            assert!(loudest <= CEILING + 1e-6, "{}: {loudest}", p.id);
        }
    }

    #[test]
    fn a_preset_sets_everything() {
        for p in &PRESETS {
            for denoise in [false, true] {
                let Params { enabled, denoise: d, pitch, formant, effect, own } =
                    Params::from_preset(p, denoise);
                assert!(enabled, "{}", p.id);
                assert_eq!((d, pitch, formant, effect), (denoise, p.pitch, p.formant, p.effect));
                assert_eq!(own, p.own());
            }
        }
    }

    #[test]
    fn switching_noise_reduction_does_not_click() {
        // Uğultu yavaş değişir: ani geçiş, kendi adımlarının yanında açıkça görünür.
        let (mut a, mut b) = (0.0, 0.0);
        let hum: Vec<f32> = noise(4.0)
            .iter()
            .map(|x| {
                a += 0.01 * (x - a);
                b += 0.01 * (a - b);
                b * 10.0
            })
            .collect();
        let jump = |y: &[f32]| y.windows(2).fold(0.0f32, |m, w| m.max((w[1] - w[0]).abs()));
        let changing = |i: usize| Params { denoise: i / 10 % 2 == 1, ..PLAIN };
        let y = feed(&mut Engine::new(), changing, &hum);
        let (found, steady) = (jump(&y[48_000..]), jump(&hum));
        assert!(found <= 1.5 * steady, "{found} / {steady}");
    }

    #[test]
    fn broken_settings_are_survived() {
        for v in [f32::NAN, f32::INFINITY, -1e9] {
            for pitch in [Pitch::Shift(v), Pitch::Fixed(v), Pitch::Around(v)] {
                let y = run(Params { pitch, formant: v, ..PLAIN }, &voice(110.0, 1000.0, 0.3));
                assert!(y.iter().all(|v| v.abs() <= CEILING + 1e-6));
            }
        }
    }

    #[test]
    fn switching_voices_does_not_click() {
        let x = voice(130.0, 900.0, 3.0);
        let jump = |y: &[f32]| y.windows(2).fold(0.0f32, |m, w| m.max((w[1] - w[0]).abs()));
        let steady = PRESETS
            .iter()
            .map(|p| jump(&run(Params::from_preset(p, false), &x)))
            .fold(jump(&x), f32::max);
        let changing = |i: usize| Params {
            enabled: i / 70 % 2 != 1,
            ..Params::from_preset(&PRESETS[i / 10 % PRESETS.len()], i / 25 % 2 == 1)
        };
        let found = jump(&feed(&mut Engine::new(), changing, &x));
        assert!(found <= 1.5 * steady, "{found} / {steady}");
    }
}

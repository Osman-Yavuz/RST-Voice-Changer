//! Perdeden sonra eklenen efektler.

use super::biquad::Biquad;
use super::{Block, SAMPLE_RATE, fade};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Effect {
    None,
    Radio,
    Cave,
    Monster,
    Alien,
    Ghost,
    Choir,
    Underwater,
    Megaphone,
    Mountain,
    Grandpa,
}

impl Effect {
    /// Tanımdaki sırayla.
    pub const ALL: [Effect; 11] = [
        Effect::None,
        Effect::Radio,
        Effect::Cave,
        Effect::Monster,
        Effect::Alien,
        Effect::Ghost,
        Effect::Choir,
        Effect::Underwater,
        Effect::Megaphone,
        Effect::Mountain,
        Effect::Grandpa,
    ];
}

pub(crate) struct Effects {
    current: Effect,
    wanted: Effect,
    radio: Radio,
    cave: Cave,
    monster: Monster,
    alien: Alien,
    ghost: Ghost,
    choir: Choir,
    underwater: Underwater,
    megaphone: Megaphone,
    mountain: Echo,
    grandpa: Grandpa,
}

impl Effects {
    pub fn new() -> Self {
        Effects {
            current: Effect::None,
            wanted: Effect::None,
            radio: Radio::new(),
            cave: Cave::new(1.8, 0.35),
            monster: Monster::new(),
            alien: Alien::new(),
            ghost: Ghost::new(),
            choir: Choir::new(),
            underwater: Underwater::new(),
            megaphone: Megaphone::new(),
            // 0,28 saniyede bir, her seferinde daha kısık.
            mountain: Echo::new(13_440, 0.42),
            grandpa: Grandpa::new(),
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
            Effect::Monster => self.monster = Monster::new(),
            Effect::Alien => self.alien.clear(),
            Effect::Ghost => self.ghost.clear(),
            Effect::Choir => self.choir.clear(),
            Effect::Underwater => self.underwater.clear(),
            Effect::Megaphone => self.megaphone.clear(),
            Effect::Mountain => self.mountain.clear(),
            Effect::Grandpa => self.grandpa.clear(),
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
            Effect::Monster => self.monster.step(x),
            Effect::Alien => self.alien.step(x),
            Effect::Ghost => self.ghost.step(x),
            Effect::Choir => self.choir.step(x),
            Effect::Underwater => self.underwater.step(x),
            Effect::Megaphone => self.megaphone.step(x),
            Effect::Mountain => x + 0.6 * self.mountain.comb(x),
            Effect::Grandpa => self.grandpa.step(x),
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
    wet: f32,
}

impl Cave {
    /// `decay`, yankının 60 dB sönmesi için geçen saniyedir; `wet`, yankının payı.
    fn new(decay: f32, wet: f32) -> Self {
        // Boylar ortak bölensizdir; yoksa yankılar üst üste binip metalik tınlar.
        let comb = |len: usize| {
            let passes = len as f32 / (SAMPLE_RATE as f32 * decay);
            Echo::new(len, 10f32.powf(-3.0 * passes))
        };
        Cave {
            combs: [1601, 1687, 2053, 2251].map(comb),
            spread: [Echo::new(347, 0.7), Echo::new(113, 0.7)],
            wet,
        }
    }

    fn clear(&mut self) {
        self.combs.iter_mut().chain(&mut self.spread).for_each(Echo::clear);
    }

    fn step(&mut self, x: f32) -> f32 {
        let wet = self.combs.iter_mut().map(|c| c.comb(x)).sum::<f32>() / 4.0;
        let wet = self.spread.iter_mut().fold(wet, |x, a| a.allpass(x));
        x * (1.0 - self.wet) + wet * self.wet
    }
}

/// Hırıltı: sesi saniyede 30 kez kısıp açar, sonra bozar.
struct Monster {
    growl: Wave,
    /// Hırıltının hızını oynatır; sabit kalırsa motor gibi tınlar.
    drift: Wave,
}

impl Monster {
    fn new() -> Self {
        Monster { growl: Wave::new(30.0), drift: Wave::new(1.3) }
    }

    fn step(&mut self, x: f32) -> f32 {
        let growl = self.growl.bent(1.0 + 0.3 * self.drift.next());
        0.55 * (3.5 * x * (0.6 + 0.4 * growl)).tanh()
    }
}

/// Halka kiplemesi sesi madenileştirir, kısa ve kayan gecikme onu dalgalandırır.
struct Alien {
    ring: Wave,
    sweep: Wave,
    line: Line,
}

impl Alien {
    fn new() -> Self {
        Alien { ring: Wave::new(85.0), sweep: Wave::new(0.5), line: Line::new(5.0) }
    }

    fn clear(&mut self) {
        self.line.clear();
    }

    fn step(&mut self, x: f32) -> f32 {
        let x = x * (0.45 + 0.9 * self.ring.next());
        let old = self.line.read(2.3 + 1.7 * self.sweep.next());
        self.line.push(x + 0.5 * old);
        1.2 * (x + 0.7 * old)
    }
}

/// Titreyen, tizi kalmış ses; çoğu yankıdan duyulur.
struct Ghost {
    low: Biquad,
    waver: Vibrato,
    hall: Cave,
}

impl Ghost {
    fn new() -> Self {
        Ghost {
            low: Biquad::highpass(250.0),
            waver: Vibrato::new(4.2, 1.1),
            hall: Cave::new(2.2, 0.6),
        }
    }

    fn clear(&mut self) {
        self.low = Biquad::highpass(250.0);
        self.waver.clear();
        self.hall.clear();
    }

    fn step(&mut self, x: f32) -> f32 {
        let x = self.waver.step(self.low.step(x));
        1.5 * self.hall.step(x)
    }
}

/// Aynı ses dört kişiden: her biri biraz geç kalır, perdesi biraz kayar.
struct Choir {
    line: Line,
    /// Gecikme (ms) ve onu oynatan dalga.
    others: [(f32, Wave); 3],
}

impl Choir {
    fn new() -> Self {
        let others = [(14.0, 0.9), (23.0, 0.7), (33.0, 1.1)].map(|(ms, hz)| (ms, Wave::new(hz)));
        Choir { line: Line::new(36.0), others }
    }

    fn clear(&mut self) {
        self.line.clear();
    }

    fn step(&mut self, x: f32) -> f32 {
        self.line.push(x);
        let line = &self.line;
        let rest: f32 = self.others.iter_mut().map(|(ms, w)| line.read(*ms + 2.5 * w.next())).sum();
        0.6 * (x + rest)
    }
}

/// Boğuk, yavaşça salınan ses ve konuştukça çıkan kabarcıklar.
struct Underwater {
    muffle: [Biquad; 2],
    sway: Vibrato,
    /// Sesin o anki yüksekliği; susunca kabarcık da susar.
    level: f32,
    bubble: Wave,
    /// Kabarcığın başından beri geçen örnek ve bir sonrakine kalan süre.
    age: u32,
    life: u32,
    pitch: f32,
    dice: u32,
}

impl Underwater {
    /// Bir kabarcığın boyu, 45 ms.
    const POP: u32 = 2160;

    fn new() -> Self {
        Underwater {
            muffle: [Biquad::lowpass(650.0), Biquad::lowpass(900.0)],
            sway: Vibrato::new(1.6, 2.2),
            level: 0.0,
            bubble: Wave::new(1.0),
            age: 0,
            life: Self::POP,
            pitch: 400.0,
            dice: 1,
        }
    }

    fn clear(&mut self) {
        self.muffle = [Biquad::lowpass(650.0), Biquad::lowpass(900.0)];
        self.sway.clear();
        self.level = 0.0;
    }

    fn step(&mut self, x: f32) -> f32 {
        // Hızlı yükselir, 0,1 saniyede iner.
        let fall = if x.abs() > self.level { 0.01 } else { 0.0002 };
        self.level += (x.abs() - self.level) * fall;
        if self.level < 1e-9 {
            self.level = 0.0;
        }
        let voice = self.muffle.iter_mut().fold(self.sway.step(x), |x, f| f.step(x));
        1.5 * voice + self.level * self.pop()
    }

    fn pop(&mut self) -> f32 {
        if self.age >= self.life {
            // Numerical Recipes'in rastgele sayı üreteci.
            self.dice = self.dice.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let (a, b) = (self.dice >> 16 & 0xFF, self.dice >> 24);
            self.pitch = 350.0 + a as f32 * 1.6;
            self.life = Self::POP + b * 36;
            self.age = 0;
        }
        let t = self.age as f32 / Self::POP as f32;
        self.age += 1;
        if t >= 1.0 {
            return 0.0;
        }
        // Yükseldikçe küçülen kabarcığın sesi incelir.
        let shape = (t * std::f32::consts::PI).sin();
        shape * shape * self.bubble.bent(self.pitch * (1.0 + 1.3 * t * t))
    }
}

/// Dar bant, sert bozulma ve karşı duvardan dönen kısa yankı.
struct Megaphone {
    band: [Biquad; 3],
    wall: Line,
}

impl Megaphone {
    fn new() -> Self {
        Megaphone { band: Self::band(), wall: Line::new(95.0) }
    }

    fn band() -> [Biquad; 3] {
        [Biquad::highpass(550.0), Biquad::highpass(550.0), Biquad::lowpass(4200.0)]
    }

    fn clear(&mut self) {
        self.band = Self::band();
        self.wall.clear();
    }

    fn step(&mut self, x: f32) -> f32 {
        let y = self.band.iter_mut().fold(x, |x, f| f.step(x));
        let y = 0.3 * (14.0 * y).tanh();
        let back = self.wall.read(90.0);
        self.wall.push(y);
        y + 0.3 * back
    }
}

/// Titreyen, göğsü zayıf ses.
struct Grandpa {
    thin: Biquad,
    shake: Vibrato,
    strength: Wave,
}

impl Grandpa {
    fn new() -> Self {
        Grandpa {
            thin: Biquad::highpass(220.0),
            shake: Vibrato::new(6.3, 0.55),
            strength: Wave::new(5.6),
        }
    }

    fn clear(&mut self) {
        self.thin = Biquad::highpass(220.0);
        self.shake.clear();
    }

    fn step(&mut self, x: f32) -> f32 {
        let y = self.shake.step(self.thin.step(x));
        1.25 * y * (0.75 + 0.25 * self.strength.next())
    }
}

/// Perdeyi bir yukarı bir aşağı oynatır. Sesi ortalama `depth` kadar geciktirir.
struct Vibrato {
    line: Line,
    wave: Wave,
    depth: f32,
}

impl Vibrato {
    fn new(hz: f32, depth_ms: f32) -> Self {
        Vibrato { line: Line::new(2.0 * depth_ms + 0.2), wave: Wave::new(hz), depth: depth_ms }
    }

    fn clear(&mut self) {
        self.line.clear();
    }

    fn step(&mut self, x: f32) -> f32 {
        self.line.push(x);
        self.line.read(self.depth * (1.0 + self.wave.next()) + 0.05)
    }
}

/// Sinüs dalgası.
struct Wave {
    /// Turun neresinde, 0..1.
    at: f32,
    hz: f32,
}

impl Wave {
    fn new(hz: f32) -> Self {
        Wave { at: 0.0, hz }
    }

    fn next(&mut self) -> f32 {
        self.bent(1.0)
    }

    /// Hızı `rate` katına çıkarılmış sıradaki değer.
    fn bent(&mut self, rate: f32) -> f32 {
        self.at = (self.at + self.hz * rate / SAMPLE_RATE as f32).fract();
        (self.at * std::f32::consts::TAU).sin()
    }
}

/// Örneklerin arasından da okunabilen gecikme hattı.
struct Line {
    past: Box<[f32]>,
    /// Sıradaki yazma yeri.
    at: usize,
}

impl Line {
    /// En çok `ms` kadar geriden okunur.
    fn new(ms: f32) -> Self {
        let len = (ms * SAMPLE_RATE as f32 / 1000.0) as usize + 3;
        Line { past: vec![0.0; len].into_boxed_slice(), at: 0 }
    }

    fn clear(&mut self) {
        self.past.fill(0.0);
    }

    fn push(&mut self, x: f32) {
        // Sönen yankıda kalan aşırı küçük sayılar işlemciyi yavaşlatır.
        self.past[self.at] = if x.abs() < 1e-15 { 0.0 } else { x };
        self.at = (self.at + 1) % self.past.len();
    }

    /// Son yazılandan `ms` önceki değer.
    fn read(&self, ms: f32) -> f32 {
        let back = (ms * SAMPLE_RATE as f32 / 1000.0).clamp(0.0, (self.past.len() - 2) as f32);
        let (whole, part) = (back as usize, back.fract());
        let old = |n: usize| self.past[(self.at + self.past.len() - 1 - n) % self.past.len()];
        old(whole) + (old(whole + 1) - old(whole)) * part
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
    fn every_effect_forgets_the_old_sound() {
        let mut x = vec![0.0; 48_000];
        x[..9600].copy_from_slice(&sine(440.0, 0.2));
        for effect in Effect::ALL {
            let y = run(|i| if (20..30).contains(&i) { Effect::None } else { effect }, &x);
            assert!(rms(&y[4800..9600]) > 0.01, "{effect:?} hiç ses vermedi");
            assert_eq!(rms(&y[30 * BLOCK..]), 0.0, "{effect:?}");
        }
    }

    /// En yüksek ve en kısık 5 ms arasındaki fark, dB.
    fn swing(y: &[f32]) -> f32 {
        let parts: Vec<f32> = y.chunks_exact(240).map(rms).collect();
        let (low, high) = parts.iter().fold((f32::MAX, 0.0f32), |(l, h), v| (l.min(*v), h.max(*v)));
        db(high / low)
    }

    /// `hz` bileşeninin gücü.
    fn tone(y: &[f32], hz: f32) -> f32 {
        let w = hz * std::f32::consts::TAU / SAMPLE_RATE as f32;
        let (mut a, mut b) = (0.0, 0.0);
        for (i, v) in y.iter().enumerate() {
            a += v * (i as f32 * w).cos();
            b += v * (i as f32 * w).sin();
        }
        a.hypot(b) * 2.0 / y.len() as f32
    }

    #[test]
    fn monster_growls_and_grandpa_shakes() {
        let level = |e| swing(&run(|_| e, &sine(800.0, 1.0))[9600..]);
        assert!(level(Effect::None) < 1.0);
        assert!(level(Effect::Monster) > 6.0, "{}", level(Effect::Monster));
        assert!(level(Effect::Grandpa) > 4.0, "{}", level(Effect::Grandpa));
    }

    #[test]
    fn alien_adds_metallic_partials() {
        let y = run(|_| Effect::Alien, &sine(1000.0, 1.0));
        for hz in [915.0, 1085.0] {
            assert!(tone(&y, hz) > 0.01, "{hz}: {}", tone(&y, hz));
        }
    }

    #[test]
    fn choir_voices_drift_apart() {
        let level = swing(&run(|_| Effect::Choir, &sine(800.0, 2.0))[9600..]);
        assert!(level > 6.0, "{level}");
    }

    #[test]
    fn underwater_is_muffled_with_bubbles_only_while_you_speak() {
        let level = |hz| rms(&run(|_| Effect::Underwater, &sine(hz, 0.5))[9600..]);
        // 5 kHz tamamen boğulur, geriye yalnızca kabarcıklar kalır.
        let bubbles = level(5000.0);
        assert!(bubbles > 0.002, "{bubbles}");
        assert!(db(bubbles / level(300.0)) < -6.0, "{}", db(bubbles / level(300.0)));
        assert_eq!(rms(&run(|_| Effect::Underwater, &[0.0; 48_000])), 0.0);
    }

    #[test]
    fn megaphone_is_harsh_and_keeps_only_the_middle() {
        let level = |hz| rms(&run(|_| Effect::Megaphone, &sine(hz, 0.5))[9600..]);
        for hz in [100.0, 15_000.0] {
            assert!(db(level(hz) / level(1000.0)) < -12.0, "{hz} Hz");
        }
        // Olağan konuşmanın tepeleri 0,3 dolayındadır.
        let loud: Vec<f32> = sine(1000.0, 0.5).iter().map(|x| x * 3.0).collect();
        let y = run(|_| Effect::Megaphone, &loud);
        assert!(tone(&y, 3000.0) > 0.1 * tone(&y, 1000.0), "bozulma yok");
    }

    #[test]
    fn mountain_repeats_and_dies_out() {
        let mut x = vec![0.0; 5 * 48_000];
        x[0] = 1.0;
        let y = run(|_| Effect::Mountain, &x);
        let (first, second) = (y[13_440], y[2 * 13_440]);
        assert!(first > 0.4 && second > 0.1 && second < first, "{first} {second}");
        assert!(y[216_000..].iter().all(|v| v.abs() < 1e-5));
    }

    #[test]
    fn ghost_lingers() {
        let mut x = sine(800.0, 0.2);
        x.resize(48_000, 0.0);
        let y = run(|_| Effect::Ghost, &x);
        assert!(rms(&y[24_000..28_800]) > 0.003, "{}", rms(&y[24_000..28_800]));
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
        for from in Effect::ALL {
            for to in Effect::ALL {
                let steady = jump(&run(|_| from, &x)).max(jump(&run(|_| to, &x)));
                let changing = jump(&run(|i| if i / 7 % 2 == 0 { from } else { to }, &x));
                assert!(changing <= 2.0 * steady, "{from:?}-{to:?}: {changing} / {steady}");
            }
        }
    }
}

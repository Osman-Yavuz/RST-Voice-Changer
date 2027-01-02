//! Mikrofon sekmesi: sesi temizler, dengeler ve renklendirir. Seçili ses ne olursa olsun, efekt
//! kapalıyken de çalışır. Gecikme eklemez.

use super::biquad::Biquad;
use super::parts::Follow;
use super::tools::{Compressor, Equalizer, Smooth, Switched, decibel, gain};
use super::tune::{Knob, Tune, knob};
use super::{BLOCK, Block, SAMPLE_RATE};

pub const KNOBS: [Knob; 14] = [
    Knob { id: "denoise", low: 0, high: 100, start: 100 },
    knob("gate", 0, 100),
    knob("low_cut", 0, 300),
    knob("hum", 0, 60),
    knob("pop", 0, 100),
    knob("room", 0, 100),
    knob("gain", -12, 30),
    knob("auto_level", 0, 100),
    knob("even", 0, 100),
    knob("output", -20, 12),
    knob("warm", 0, 100),
    knob("air", 0, 100),
    knob("soft_s", 0, 100),
    knob("presence", 0, 100),
];

// `KNOBS` içindeki yerleri.
pub const DENOISE: usize = 0;
pub const GATE: usize = 1;
/// Hz.
pub const LOW_CUT: usize = 2;
/// Şebekenin frekansı: 0, 50 ya da 60.
pub const HUM: usize = 3;
pub const POP: usize = 4;
pub const ROOM: usize = 5;
/// dB.
pub const GAIN: usize = 6;
pub const AUTO_LEVEL: usize = 7;
pub const EVEN: usize = 8;
/// dB. Ses efektinden sonra uygulanır.
pub const OUTPUT: usize = 9;
pub const WARM: usize = 10;
pub const AIR: usize = 11;
pub const SOFT_S: usize = 12;
pub const PRESENCE: usize = 13;

pub type MicTune = Tune<14>;
pub const START: MicTune = Tune::start(&KNOBS);

/// Bütün sekmeyi kuran hazır ayar. `gain` ve `output` kullanıcının mikrofonuna özeldir, hazır
/// ayar onlara dokunmaz.
pub struct Ready {
    pub names: [&'static str; 2],
    pub bands: [i16; 10],
    knobs: &'static [(usize, i16)],
}

impl Ready {
    /// Kullanıcının kendi düzeyleri korunarak bu ayar.
    pub fn over(&self, mine: &MicTune) -> MicTune {
        let mut tune = MicTune { bands: self.bands, ..START };
        for (k, v) in self.knobs {
            tune.knobs[*k] = *v;
        }
        for k in [GAIN, OUTPUT, HUM] {
            tune.knobs[k] = mine.knobs[k];
        }
        tune
    }
}

pub const READY: [Ready; 8] = [
    Ready { names: ["Sade", "Plain"], bands: [0; 10], knobs: &[] },
    Ready {
        names: ["Temiz konuşma", "Clear speech"],
        bands: [0, 0, 0, -2, -1, 0, 1, 2, 1, 0],
        knobs: &[(LOW_CUT, 80), (POP, 40), (EVEN, 35), (SOFT_S, 30), (PRESENCE, 25)],
    },
    Ready {
        names: ["Yayıncı", "Broadcaster"],
        bands: [0, 1, 3, -2, -2, 0, 1, 3, 1, 1],
        knobs: &[
            (GATE, 25),
            (LOW_CUT, 60),
            (POP, 50),
            (EVEN, 70),
            (WARM, 35),
            (AIR, 20),
            (SOFT_S, 45),
            (PRESENCE, 30),
        ],
    },
    Ready {
        names: ["Kısık mikrofon", "Quiet microphone"],
        bands: [0, 0, 0, 0, 0, 0, 1, 2, 1, 0],
        knobs: &[(LOW_CUT, 80), (AUTO_LEVEL, 100), (EVEN, 50), (SOFT_S, 25)],
    },
    Ready {
        names: ["Gürültülü oda", "Noisy room"],
        bands: [0, 0, 0, -2, 0, 0, 1, 2, 0, -2],
        knobs: &[(GATE, 55), (LOW_CUT, 110), (POP, 40), (ROOM, 50), (EVEN, 25)],
    },
    Ready {
        names: ["Oyun", "Gaming"],
        bands: [0, 0, -2, -3, -1, 1, 3, 4, 1, 0],
        knobs: &[(GATE, 40), (LOW_CUT, 120), (POP, 40), (EVEN, 60), (SOFT_S, 30), (PRESENCE, 40)],
    },
    Ready {
        names: ["Sıcak", "Warm"],
        bands: [0, 1, 3, 2, 0, 0, -1, -1, -1, -2],
        knobs: &[(LOW_CUT, 50), (EVEN, 30), (WARM, 60), (SOFT_S, 40)],
    },
    Ready {
        names: ["Parlak", "Bright"],
        bands: [0, 0, -2, -3, -1, 0, 1, 2, 3, 4],
        knobs: &[(LOW_CUT, 90), (EVEN, 30), (AIR, 50), (SOFT_S, 45)],
    },
];

/// Gürültü azaltmadan önceki ve sonraki parçalar.
pub struct Microphone {
    now: MicTune,
    low_cut: Switched<1>,
    hum: Switched<6>,
    pop: Pop,
    gain: Smooth,
    room: Room,
    gate: Gate,
    equalizer: Equalizer,
    even: Compressor,
    soft: SoftS,
    level: AutoLevel,
    warm: Warm,
    air: Air,
    output: Smooth,
}

impl Default for Microphone {
    fn default() -> Self {
        Self::new()
    }
}

impl Microphone {
    pub fn new() -> Self {
        Microphone {
            now: START,
            low_cut: Switched::new(|_| Biquad::highpass(80.0)),
            hum: Switched::new(|i| hum(50, i)),
            pop: Pop::new(),
            gain: Smooth::new(1.0),
            room: Room::new(),
            gate: Gate::new(),
            equalizer: Equalizer::new(),
            even: Compressor::new(4.0, 140.0, -30.0, 4.0, 9.0),
            soft: SoftS::new(),
            level: AutoLevel::new(),
            warm: Warm::new(),
            air: Air::new(),
            output: Smooth::new(1.0),
        }
    }

    pub fn set(&mut self, t: &MicTune) {
        if self.now == *t {
            return;
        }
        self.now = *t;
        let part = |k: usize| t.knobs[k] as f32 / 100.0;
        let hz = t.knobs[LOW_CUT];
        // İlk basamaklar duyulmaz; 20 Hz'in altı süzgeci boşuna zorlar.
        self.low_cut.set(hz, |_| Biquad::highpass((hz as f64).max(20.0)));
        self.hum.set(t.knobs[HUM], |i| hum(t.knobs[HUM], i));
        self.pop.amount.set(part(POP));
        self.gain.set(gain(t.knobs[GAIN] as f32));
        self.room.amount.set(part(ROOM));
        self.gate.set(t.knobs[GATE]);
        self.equalizer.set(&t.bands);
        self.even.set(part(EVEN));
        self.soft.amount.set(part(SOFT_S));
        self.level.amount = part(AUTO_LEVEL);
        self.warm.amount.set(part(WARM));
        self.air.set(part(AIR), part(PRESENCE));
        self.output.set(gain(t.knobs[OUTPUT] as f32));
    }

    /// Uğultu, vızıltı ve patlama: gürültü azaltma bunları artık duymaz.
    pub fn before(&mut self, block: &mut Block) {
        for x in block {
            *x = self.pop.step(self.hum.step(self.low_cut.step(*x)));
        }
    }

    /// Gürültüsü azaltılmış sesi işler.
    pub fn after(&mut self, block: &mut Block) {
        for x in block.iter_mut() {
            let y = self.room.step(*x * self.gain.step());
            let y = self.equalizer.step(self.gate.step(y));
            let y = y * self.even.step(y.abs());
            *x = self.soft.step(y);
        }
        self.level.process(block);
        for x in block {
            *x = self.air.step(self.warm.step(*x));
        }
    }

    /// Ses efektinden çıkan sesin son düzeyi.
    pub fn finish(&mut self, block: &mut Block) {
        block.iter_mut().for_each(|x| *x *= self.output.step());
    }
}

/// Şebeke vızıltısı ve ilk beş katı.
fn hum(hz: i16, i: usize) -> Biquad {
    Biquad::notch(hz.max(50) as f64 * (i + 1) as f64, 18.0)
}

/// "p" ve "b" harflerinin mikrofona üflediği hava: kısa ve çok alçak bir vuruş.
struct Pop {
    low: Biquad,
    rest: Biquad,
    burst: Follow,
    voice: Follow,
    amount: Smooth,
}

impl Pop {
    fn new() -> Self {
        Pop {
            low: Biquad::lowpass(130.0),
            rest: Biquad::highpass(130.0),
            burst: Follow::new(1.5, 70.0),
            voice: Follow::new(8.0, 150.0),
            amount: Smooth::new(0.0),
        }
    }

    fn step(&mut self, x: f32) -> f32 {
        let (low, rest) = (self.low.step(x), self.rest.step(x));
        let (burst, voice) = (self.burst.step(low), self.voice.step(rest));
        // Konuşmada alçak bölüm üstündekini bu kadar aşmaz.
        let keep = ((1.3 * voice + 0.01) / burst.max(1e-6)).min(1.0);
        x + (rest - x) * self.amount.step() * (1.0 - keep)
    }
}

/// Odanın yankısı: ses kesilince kalan kuyruk çabuk söner.
struct Room {
    fast: Follow,
    slow: Follow,
    gain: Follow,
    amount: Smooth,
}

impl Room {
    fn new() -> Self {
        Room {
            fast: Follow::new(1.0, 30.0),
            slow: Follow::new(6.0, 400.0),
            gain: Follow::new(1.0, 12.0),
            amount: Smooth::new(0.0),
        }
    }

    fn step(&mut self, x: f32) -> f32 {
        let (fast, slow) = (self.fast.step(x), self.slow.step(x));
        let amount = self.amount.step();
        let fresh = (2.0 * fast / slow.max(1e-6)).min(1.0);
        let kept = self.gain.step(fresh * fresh);
        x * (1.0 - amount * (1.0 - kept))
    }
}

/// Eşiğin altında kalan sesi keser; konuşma bitince kısa bir süre açık kalır.
struct Gate {
    level: Follow,
    open_at: f32,
    on: bool,
    held: u32,
    gain: f32,
}

impl Gate {
    const HOLD: u32 = SAMPLE_RATE / 6;

    fn new() -> Self {
        Gate { level: Follow::new(0.5, 50.0), open_at: 0.0, on: false, held: 0, gain: 1.0 }
    }

    /// 1..100, -60..-25 dB eşik demektir.
    fn set(&mut self, v: i16) {
        self.on = v > 0;
        if self.on {
            self.open_at = gain(-60.0 + 0.35 * v as f32);
        }
    }

    fn step(&mut self, x: f32) -> f32 {
        let level = self.level.step(x);
        // Kapanma eşiği 6 dB aşağıdadır; sınırda kapı çarpmaz.
        if level > self.open_at || (self.held > 0 && level > 0.5 * self.open_at) {
            self.held = Self::HOLD;
        }
        self.held = self.held.saturating_sub(1);
        let goal = if !self.on || self.held > 0 { 1.0 } else { 0.0 };
        // 2 ms'de açılır, 60 ms'de kapanır.
        self.gain += (goal - self.gain) * if goal > self.gain { 0.01 } else { 0.000_35 };
        if (goal - self.gain).abs() < 1e-4 {
            self.gain = goal;
        }
        x * self.gain
    }
}

/// "s" ve "ş" seslerinin tizini, yalnızca öne çıktıklarında kısar.
struct SoftS {
    high: Biquad,
    rest: Biquad,
    hiss: Follow,
    all: Follow,
    amount: Smooth,
}

impl SoftS {
    fn new() -> Self {
        SoftS {
            high: Biquad::highpass(5200.0),
            rest: Biquad::lowpass(4200.0),
            hiss: Follow::new(0.7, 30.0),
            all: Follow::new(3.0, 90.0),
            amount: Smooth::new(0.0),
        }
    }

    fn step(&mut self, x: f32) -> f32 {
        let high = self.high.step(x);
        let (hiss, all) = (self.hiss.step(high), self.all.step(x));
        let keep = ((0.3 * all + 0.002) / hiss.max(1e-6)).min(1.0);
        let rest = self.rest.step(x);
        x + (rest - x) * self.amount.step() * (1.0 - keep)
    }
}

/// Kısık konuşanı yükseltir, bağıranı kısar. Konuşma yokken olduğu yerde durur; yoksa oda
/// gürültüsünü büyütürdü.
struct AutoLevel {
    amount: f32,
    /// Konuşmanın süzülmüş gücü.
    power: f32,
    db: f32,
    gain: f32,
}

impl AutoLevel {
    /// Konuşmanın varacağı düzey, dB.
    const TARGET: f32 = -21.0;
    const QUIET: f32 = -55.0;

    fn new() -> Self {
        AutoLevel { amount: 0.0, power: 0.0, db: 0.0, gain: 1.0 }
    }

    fn process(&mut self, block: &mut Block) {
        let power = block.iter().map(|x| x * x).sum::<f32>() / BLOCK as f32;
        // Kelime arasındaki düşüşler sayılmaz.
        let speech = decibel(power.sqrt()) > Self::QUIET && power > 0.05 * self.power;
        if speech {
            self.power += (power - self.power) * if self.power == 0.0 { 1.0 } else { 0.05 };
        } else {
            // Yeni biri çok daha kısık konuşursa birkaç saniyede ona alışılır.
            self.power *= 0.995;
        }
        let want = if self.amount == 0.0 {
            0.0
        } else if speech {
            (Self::TARGET - decibel(self.power.sqrt())).clamp(-12.0, 24.0) * self.amount
        } else {
            self.db
        };
        // Saniyede 12 dB yükselir, 40 dB iner.
        self.db += (want - self.db).clamp(-0.4, 0.12);
        let (from, to) = (self.gain, gain(self.db));
        self.gain = to;
        for (i, x) in block.iter_mut().enumerate() {
            *x *= from + (to - from) * (i + 1) as f32 / BLOCK as f32;
        }
    }
}

/// Lambalı cihazların yumuşak bozulması ve biraz bas.
struct Warm {
    low: Biquad,
    still: Biquad,
    amount: Smooth,
}

impl Warm {
    fn new() -> Self {
        Warm {
            low: Biquad::lowpass(220.0),
            still: Biquad::highpass(25.0),
            amount: Smooth::new(0.0),
        }
    }

    fn step(&mut self, x: f32) -> f32 {
        // Eğri simetrik değildir: çift katlar sesi sıcak, tek katlar sert yapar.
        const LEAN: f32 = 0.25;
        let low = self.low.step(x);
        let bent = ((3.0 * x + LEAN).tanh() - LEAN.tanh()) / 2.6;
        let added = self.still.step(bent - x + 0.5 * low);
        x + added * self.amount.step()
    }
}

/// Netlik ve hava: konuşmanın anlaşıldığı bölge ve en üstteki parıltı.
struct Air {
    high: Biquad,
    middle: Biquad,
    sparkle: Smooth,
    presence: Smooth,
}

impl Air {
    fn new() -> Self {
        Air {
            high: Biquad::highpass(7000.0),
            middle: Biquad::peak(3200.0, 0.8, 9.0),
            sparkle: Smooth::new(0.0),
            presence: Smooth::new(0.0),
        }
    }

    fn set(&mut self, sparkle: f32, presence: f32) {
        self.sparkle.set(sparkle);
        self.presence.set(presence);
    }

    fn step(&mut self, x: f32) -> f32 {
        let high = self.high.step(x);
        let clear = self.middle.step(x) - x;
        x + clear * self.presence.step() + 1.5 * (high * 6.0).tanh() / 6.0 * self.sparkle.step()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dsp::testsig::*;

    fn with(knobs: &[(usize, i16)]) -> MicTune {
        let mut t = START;
        knobs.iter().for_each(|(k, v)| t.knobs[*k] = *v);
        t
    }

    fn run(t: &MicTune, x: &[f32]) -> Vec<f32> {
        let mut m = Microphone::new();
        m.set(t);
        let mut y = x.to_vec();
        for b in y.as_chunks_mut::<BLOCK>().0 {
            m.before(b);
            m.after(b);
            m.finish(b);
        }
        y
    }

    fn db(x: &[f32]) -> f32 {
        decibel(rms(x))
    }

    /// `hz` çevresindeki ses, dB.
    fn tone_at(x: &[f32], hz: f32) -> f32 {
        let turn = |i: usize| i as f32 * hz * std::f32::consts::TAU / 48_000.0;
        let sum = |f: fn(f32) -> f32| {
            x.iter().enumerate().map(|(i, v)| v * f(turn(i))).sum::<f32>() / x.len() as f32
        };
        decibel(sum(f32::sin).hypot(sum(f32::cos)))
    }

    fn sine(hz: f32, size: f32, secs: f32) -> Vec<f32> {
        let n = (secs * 48_000.0) as usize;
        (0..n).map(|i| size * (i as f32 * hz * std::f32::consts::TAU / 48_000.0).sin()).collect()
    }

    #[test]
    fn untouched_settings_change_nothing() {
        let x = voice(130.0, 900.0, 1.0);
        for (a, b) in x.iter().zip(run(&START, &x)) {
            assert!((a - b).abs() < 1e-5, "{a} {b}");
        }
    }

    /// Hiçbir düğme boşuna durmaz, hiçbiri sesi bozup susturmaz.
    #[test]
    fn every_knob_is_heard() {
        // Konuşma, kısa duraklar, biraz fısıltı ve "p" vuruşu.
        let mut x = voice(120.0, 900.0, 3.0);
        for (i, (v, n)) in x.iter_mut().zip(noise(3.0)).enumerate() {
            *v = if i % 48_000 < 20_000 { *v + 0.1 * n } else { 0.08 * n };
            if i % 48_000 < 1500 {
                *v += 0.6 * (i as f32 * 60.0 * std::f32::consts::TAU / 48_000.0).sin();
            }
        }
        let plain = run(&START, &x);
        for (k, about) in KNOBS.iter().enumerate() {
            // Gürültü azaltma `denoise.rs` içindedir.
            for v in [about.low, about.high].into_iter().filter(|v| *v != 0 && k != DENOISE) {
                let y = run(&with(&[(k, v)]), &x);
                let gap: Vec<f32> = plain.iter().zip(&y).map(|(a, b)| a - b).collect();
                let change = rms(&gap) / rms(&plain);
                assert!(change > 0.03, "{} {v}: {change}", about.id);
                assert!(y.iter().all(|v| v.is_finite()) && rms(&y) > 0.01, "{}", about.id);
            }
        }
    }

    #[test]
    fn boost_is_exact() {
        let x = sine(500.0, 0.01, 1.0);
        let y = run(&with(&[(GAIN, 20)]), &x);
        assert!((db(&y[24_000..]) - db(&x[24_000..]) - 20.0).abs() < 0.1);
    }

    #[test]
    fn hum_goes_and_the_voice_stays() {
        let (hum, voice) = (sine(50.0, 0.1, 3.0), sine(440.0, 0.1, 3.0));
        let t = with(&[(HUM, 50)]);
        let drop = |x: &[f32]| db(&x[96_000..]) - db(&run(&t, x)[96_000..]);
        assert!(drop(&hum) > 30.0, "{}", drop(&hum));
        assert!(drop(&voice) < 0.5, "{}", drop(&voice));
    }

    #[test]
    fn the_gate_closes_between_words_and_opens_at_once() {
        let mut x: Vec<f32> = noise(3.0).iter().map(|v| v * 0.01).collect();
        let word = voice(130.0, 900.0, 1.0);
        x[48_000..96_000].iter_mut().zip(&word).for_each(|(a, b)| *a += b);
        let y = run(&with(&[(GATE, 50)]), &x);
        assert!(db(&y[24_000..47_000]) < db(&x[24_000..47_000]) - 40.0);
        assert!(db(&y[130_000..]) < db(&x[130_000..]) - 40.0);
        assert!((db(&y[49_000..95_000]) - db(&x[49_000..95_000])).abs() < 0.3);
    }

    #[test]
    fn a_quiet_speaker_is_raised_but_a_quiet_room_is_not() {
        let x: Vec<f32> = voice(130.0, 900.0, 6.0).iter().map(|v| v * 0.05).collect();
        let t = with(&[(AUTO_LEVEL, 100)]);
        let (before, after) = (db(&x[240_000..]), db(&run(&t, &x)[240_000..]));
        assert!(after > before + 12.0 && after < -15.0, "{before} {after}");
        let room: Vec<f32> = noise(4.0).iter().map(|v| v * 0.005).collect();
        assert!((db(&run(&t, &room)[96_000..]) - db(&room[96_000..])).abs() < 0.5);
    }

    #[test]
    fn a_burst_of_air_is_softened_and_a_deep_voice_is_not() {
        let t = with(&[(POP, 100)]);
        let mut x = voice(120.0, 900.0, 1.0);
        let deep = run(&t, &voice(95.0, 700.0, 1.0));
        assert!((db(&deep[9600..]) - db(&voice(95.0, 700.0, 1.0)[9600..])).abs() < 1.0);
        for (v, p) in x[24_000..28_000].iter_mut().zip(sine(45.0, 0.8, 0.1)) {
            *v = 0.05 * *v + p;
        }
        let y = run(&t, &x);
        assert!(db(&y[24_000..28_000]) < db(&x[24_000..28_000]) - 6.0);
    }

    #[test]
    fn a_sharp_s_is_softened_and_a_vowel_is_not() {
        let t = with(&[(SOFT_S, 100)]);
        let drop = |x: &[f32]| db(&x[9600..]) - db(&run(&t, x)[9600..]);
        let hiss = sine(7000.0, 0.2, 1.0);
        assert!(drop(&hiss) > 6.0, "{}", drop(&hiss));
        assert!(drop(&voice(130.0, 900.0, 1.0)) < 0.5);
    }

    /// Yankılı odada kelimeden kalan kuyruk kısalır, kelimenin kendisi kısılmaz.
    #[test]
    fn room_echo_dies_sooner() {
        let word = voice(130.0, 900.0, 1.0);
        let mut x = vec![0.0; 96_000];
        for (i, v) in x.iter_mut().enumerate() {
            let late = i.saturating_sub(47_000) as f32;
            *v = word[i % 48_000] * 10f32.powf(-3.0 * late / 24_000.0);
        }
        let y = run(&with(&[(ROOM, 100)]), &x);
        let drop = |from: usize, to: usize| db(&x[from..to]) - db(&y[from..to]);
        assert!(drop(9600, 46_000) < 1.5, "{}", drop(9600, 46_000));
        assert!(drop(54_000, 60_000) > 6.0, "{}", drop(54_000, 60_000));
    }

    #[test]
    fn a_band_raises_only_its_own_place() {
        let mut t = START;
        t.bands[5] = 12;
        let change = |hz: f32| {
            let x = sine(hz, 0.1, 1.0);
            tone_at(&run(&t, &x)[24_000..], hz) - tone_at(&x[24_000..], hz)
        };
        assert!((change(1000.0) - 12.0).abs() < 0.3, "{}", change(1000.0));
        assert!(change(125.0).abs() < 1.0 && change(8000.0).abs() < 1.0);
    }

    #[test]
    fn a_ready_setting_keeps_your_own_levels() {
        let mine = with(&[(GAIN, 9), (OUTPUT, -3), (HUM, 50), (GATE, 80)]);
        for r in &READY {
            let t = r.over(&mine);
            assert_eq!((t.knobs[GAIN], t.knobs[OUTPUT], t.knobs[HUM]), (9, -3, 50));
            for (v, k) in t.knobs.iter().zip(&KNOBS) {
                assert!((k.low..=k.high).contains(v), "{} {}", r.names[0], k.id);
            }
        }
        assert_eq!(READY[0].over(&START), START);
    }

    #[test]
    fn changing_settings_does_not_click() {
        let x = sine(110.0, 0.3, 4.0);
        let mut m = Microphone::new();
        let mut y = x.clone();
        for (i, b) in y.as_chunks_mut::<BLOCK>().0.iter_mut().enumerate() {
            m.set(&READY[i / 20 % READY.len()].over(&START));
            m.before(b);
            m.after(b);
            m.finish(b);
        }
        // Tıkırtı, sesin kendisinden çok daha tiz bir sıçramadır.
        let bend =
            |y: &[f32]| y.windows(3).fold(0.0f32, |m, w| m.max((w[0] - 2.0 * w[1] + w[2]).abs()));
        assert!(bend(&y) < 0.02, "{}", bend(&y));
    }
}

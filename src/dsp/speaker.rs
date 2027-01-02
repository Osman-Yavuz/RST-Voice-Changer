//! Hoparlör sekmesi: bilgisayarın çaldığı sesi işler. İki kanallıdır; mikrofonla ilgisi yoktur.
//! Ayarların hepsi sıfırdayken ses yalnızca sınırlayıcının 2 ms'si kadar gecikir, değişmez.

use super::SAMPLE_RATE;
use super::biquad::Biquad;
use super::parts::{Hall, Line, Noise, Vibrato, Wave};
use super::tools::{Ceiling, Compressor, Equalizer, Smooth, Switched, gain};
use super::tune::{Knob, Tune, knob};

const RATE: f32 = SAMPLE_RATE as f32;
pub type Frame = [f32; 2];

pub const KNOBS: [Knob; 18] = [
    knob("volume", -20, 20),
    knob("balance", -100, 100),
    knob("bass", 0, 100),
    knob("deep", 0, 100),
    knob("clear", 0, 100),
    knob("speech", 0, 100),
    knob("full", 0, 100),
    knob("night", 0, 100),
    knob("width", -100, 100),
    knob("surround", 0, 100),
    knob("crossfeed", 0, 100),
    knob("vocals", 0, 100),
    knob("key", -6, 6),
    knob("place", 0, PLACES.len() as i16),
    Knob { id: "place_amount", low: 0, high: 100, start: 50 },
    knob("special", 0, 7),
    Knob { id: "special_amount", low: 0, high: 100, start: 60 },
    knob("repair", 0, 100),
];

// `KNOBS` içindeki yerleri.
/// dB.
pub const VOLUME: usize = 0;
pub const BALANCE: usize = 1;
pub const BASS: usize = 2;
/// Küçük hoparlörün veremediği bası, duyurabildiği katlarıyla sezdirir.
pub const DEEP: usize = 3;
pub const CLEAR: usize = 4;
pub const SPEECH: usize = 5;
/// Kısık dinlerken kaybolan bas ve tizi geri getirir.
pub const FULL: usize = 6;
pub const NIGHT: usize = 7;
/// -100 tek kanal, 100 çok geniş.
pub const WIDTH: usize = 8;
pub const SURROUND: usize = 9;
pub const CROSSFEED: usize = 10;
pub const VOCALS: usize = 11;
/// Yarım ses.
pub const KEY: usize = 12;
/// 0 kapalı, sonrası `PLACES` sırası.
pub const PLACE: usize = 13;
pub const PLACE_AMOUNT: usize = 14;
/// 0 kapalı, sonrası `SPECIALS` sırası.
pub const SPECIAL: usize = 15;
pub const SPECIAL_AMOUNT: usize = 16;
/// Sıkıştırılmış kayıtların yitirdiği en tiz bölüm.
pub const REPAIR: usize = 17;

pub type SpeakerTune = Tune<18>;
pub const START: SpeakerTune = Tune::start(&KNOBS);

/// Sesin çaldığı yer.
pub struct Place {
    pub names: [&'static str; 2],
    /// 60 dB sönme süresi, saniye.
    decay: f32,
    /// Tizin sönme süresinin oranı.
    bright: f32,
    size: f32,
    level: f32,
    /// Yankının gelmeye başladığı an, ms.
    wait: f32,
    /// Uzaktan geri dönen yankının payı.
    echo: f32,
    /// Sesin kendisinin üst sınırı, Hz; 0 dokunmaz.
    lid: f32,
}

#[rustfmt::skip]
const fn place(
    names: [&'static str; 2],
    [decay, bright, size, level, wait, echo, lid]: [f32; 7],
) -> Place {
    Place { names, decay, bright, size, level, wait, echo, lid }
}

/// Oyun ses kartlarının yıllardır kullandığı 23 ortam; sönme süreleri de onların.
#[rustfmt::skip]
pub const PLACES: [Place; 23] = [
    place(["Oda", "Room"],                         [0.40, 0.83, 0.25, 0.55, 2.0, 0.0, 0.0]),
    place(["Oturma odası", "Living room"],         [0.50, 0.20, 0.30, 0.45, 3.0, 0.0, 0.0]),
    place(["Banyo", "Bathroom"],                   [1.49, 0.54, 0.20, 0.80, 7.0, 0.0, 0.0]),
    place(["Yalıtımlı oda", "Padded cell"],        [0.17, 0.15, 0.15, 0.60, 1.0, 0.0, 7000.0]),
    place(["Taş oda", "Stone room"],               [2.31, 0.64, 0.55, 0.65, 12.0, 0.0, 0.0]),
    place(["Genel", "Generic"],                    [1.49, 0.83, 0.60, 0.50, 7.0, 0.0, 0.0]),
    place(["Konferans salonu", "Auditorium"],      [4.32, 0.59, 0.90, 0.60, 20.0, 0.0, 0.0]),
    place(["Konser salonu", "Concert hall"],       [3.92, 0.70, 1.00, 0.65, 20.0, 0.0, 0.0]),
    place(["Stadyum", "Arena"],                    [7.24, 0.33, 1.00, 0.70, 30.0, 0.15, 0.0]),
    place(["Hangar", "Hangar"],                    [10.05, 0.23, 1.00, 0.80, 20.0, 0.0, 0.0]),
    place(["Mağara", "Cave"],                      [2.91, 1.00, 0.80, 0.75, 15.0, 0.1, 0.0]),
    place(["Koridor", "Hallway"],                  [1.49, 0.59, 0.40, 0.65, 7.0, 0.0, 0.0]),
    place(["Halılı koridor", "Carpeted hallway"],  [0.30, 0.10, 0.35, 0.45, 2.0, 0.0, 0.0]),
    place(["Taş koridor", "Stone corridor"],       [2.70, 0.79, 0.60, 0.70, 13.0, 0.0, 0.0]),
    place(["Ara sokak", "Alley"],                  [1.49, 0.86, 0.50, 0.40, 11.0, 0.25, 0.0]),
    place(["Orman", "Forest"],                     [1.49, 0.54, 1.00, 0.30, 162.0, 0.15, 0.0]),
    place(["Şehir", "City"],                       [1.49, 0.67, 0.90, 0.30, 90.0, 0.2, 0.0]),
    place(["Dağlar", "Mountains"],                 [1.49, 0.21, 1.00, 0.45, 300.0, 0.45, 0.0]),
    place(["Taş ocağı", "Quarry"],                 [1.49, 0.83, 1.00, 0.50, 161.0, 0.4, 0.0]),
    place(["Açık alan", "Plain"],                  [1.49, 0.50, 1.00, 0.20, 179.0, 0.1, 0.0]),
    place(["Otopark", "Parking lot"],              [1.65, 1.00, 0.80, 0.55, 8.0, 0.1, 0.0]),
    place(["Kanalizasyon borusu", "Sewer pipe"],   [2.81, 0.14, 0.35, 1.00, 14.0, 0.2, 0.0]),
    place(["Su altı", "Underwater"],               [1.49, 0.10, 0.60, 1.00, 7.0, 0.0, 500.0]),
];

pub const SPECIALS: [[&str; 2]; 7] = [
    ["8D ses", "8D sound"],
    ["Plak", "Vinyl"],
    ["Kaset", "Cassette"],
    ["Eski radyo", "Old radio"],
    ["Yan oda", "Next room"],
    ["Eski oyun", "Retro game"],
    ["Uzay", "Space"],
];

/// Ekolayzırı ve ses ayarlarını kuran hazır ayar.
pub struct Ready {
    pub names: [&'static str; 2],
    pub bands: [i16; 10],
    knobs: &'static [(usize, i16)],
}

impl Ready {
    /// Kullanıcının düzeyi, dengesi, ortamı ve özel efekti olduğu gibi kalır.
    pub fn over(&self, mine: &SpeakerTune) -> SpeakerTune {
        let mut tune = SpeakerTune { bands: self.bands, ..START };
        for (k, v) in self.knobs {
            tune.knobs[*k] = *v;
        }
        for k in
            [VOLUME, BALANCE, VOCALS, KEY, PLACE, PLACE_AMOUNT, SPECIAL, SPECIAL_AMOUNT, CROSSFEED]
        {
            tune.knobs[k] = mine.knobs[k];
        }
        tune
    }
}

#[rustfmt::skip]
const fn ready(
    names: [&'static str; 2], bands: [i16; 10], knobs: &'static [(usize, i16)],
) -> Ready {
    Ready { names, bands, knobs }
}

#[rustfmt::skip]
pub const READY: [Ready; 22] = [
    ready(["Düz", "Flat"],                   [0; 10], &[]),
    ready(["Bas", "Bass"],                   [6, 6, 5, 2, 0, 0, 0, 0, 0, 0], &[(BASS, 30)]),
    ready(["Tiz", "Treble"],                 [0, 0, 0, 0, 0, 1, 2, 4, 6, 6], &[]),
    ready(["Vokal", "Vocal"],                [-3, -2, -1, 1, 3, 4, 4, 3, 1, 0], &[]),
    ready(["Pop", "Pop"],                    [-1, 1, 3, 3, 1, -1, 0, 1, 2, 3], &[(CLEAR, 15)]),
    ready(["Rock", "Rock"],                  [4, 4, 3, 1, -2, -2, 1, 3, 4, 4], &[]),
    ready(["Canlı", "Live"],                 [-2, 0, 1, 2, 3, 3, 3, 2, 2, 1], &[(WIDTH, 25)]),
    ready(["Kulüp", "Club"],                 [1, 2, 4, 4, 3, 3, 2, 1, 0, 0], &[(BASS, 25)]),
    ready(["Dans", "Dance"],                 [6, 5, 2, 0, 0, -2, -1, 1, 3, 3], &[(BASS, 25)]),
    ready(["Parti", "Party"],                [5, 5, 2, 0, 0, 0, 0, 1, 4, 5], &[(BASS, 20), (WIDTH, 20)]),
    ready(["Elektronik", "Electronic"],      [5, 5, 2, 0, -2, 1, 0, 1, 4, 5], &[(CLEAR, 20)]),
    ready(["Hip-hop", "Hip-hop"],            [6, 5, 2, 3, -1, -1, 1, 0, 2, 3], &[(BASS, 30)]),
    ready(["Klasik", "Classical"],           [3, 3, 2, 1, 0, 0, 0, 1, 2, 3], &[]),
    ready(["Caz", "Jazz"],                   [3, 2, 1, 2, -1, -1, 0, 1, 2, 3], &[]),
    ready(["Akustik", "Acoustic"],           [3, 3, 2, 1, 1, 1, 2, 2, 2, 1], &[(CLEAR, 15)]),
    ready(["Yumuşak", "Soft"],               [2, 1, 0, -1, -1, 0, -1, -2, -3, -4], &[]),
    ready(["Güçlü", "Powerful"],             [5, 5, 3, 0, 0, 1, 2, 3, 4, 4], &[(NIGHT, 30), (CLEAR, 25)]),
    ready(["Film", "Movie"],                 [4, 4, 2, 0, 0, 1, 2, 2, 1, 1], &[(SPEECH, 35), (SURROUND, 45)]),
    ready(["Oyun (ayak sesi)", "Gaming (footsteps)"], [-5, -4, -2, 0, 1, 2, 4, 5, 3, 1], &[(NIGHT, 35), (WIDTH, 15)]),
    ready(["Konuşma", "Speech"],             [-6, -4, -2, 0, 1, 2, 3, 2, 0, -1], &[(SPEECH, 60), (NIGHT, 30)]),
    ready(["Küçük hoparlör", "Small speaker"], [-6, -2, 2, 2, 0, 0, 1, 2, 2, 1], &[(DEEP, 70), (CLEAR, 20)]),
    ready(["Gece", "Night"],                 [-4, -3, -1, 0, 1, 1, 1, 0, -1, -1], &[(NIGHT, 80), (SPEECH, 30)]),
];

pub struct Speaker {
    now: SpeakerTune,
    head: Smooth,
    key: Key,
    vocals: Vocals,
    sides: [Side; 2],
    speech: [Biquad; 2],
    spoken: Smooth,
    middle: Smooth,
    side: Smooth,
    surround: Surround,
    crossfeed: Crossfeed,
    night: Compressor,
    place: Venue,
    special: Special,
    volume: [Smooth; 2],
    ceiling: Ceiling,
}

impl Default for Speaker {
    fn default() -> Self {
        Self::new()
    }
}

impl Speaker {
    /// 2 ms. Ton değişince ortalama 32 ms daha eklenir.
    pub const LATENCY: usize = Ceiling::AHEAD;

    pub fn new() -> Self {
        Speaker {
            now: START,
            head: Smooth::new(1.0),
            key: Key::new(),
            vocals: Vocals::new(),
            sides: [Side::new(), Side::new()],
            speech: [Biquad::peak(2300.0, 0.7, 7.0), Biquad::highpass(110.0)],
            spoken: Smooth::new(0.0),
            middle: Smooth::new(1.0),
            side: Smooth::new(1.0),
            surround: Surround::new(),
            crossfeed: Crossfeed::new(),
            night: Compressor::new(8.0, 260.0, -32.0, 4.0, 9.0),
            place: Venue::new(),
            special: Special::new(),
            volume: [Smooth::new(1.0), Smooth::new(1.0)],
            ceiling: Ceiling::new(),
        }
    }

    pub fn set(&mut self, t: &SpeakerTune) {
        if self.now == *t {
            return;
        }
        self.now = *t;
        let part = |k: usize| t.knobs[k] as f32 / 100.0;
        // Yükseltilen bantlara yer açılır; yoksa sınırlayıcı sürekli bastırır ve ses şişip iner.
        let most = t.bands.iter().copied().max().unwrap_or(0).max(t.knobs[BASS] / 10);
        self.head.set(gain(-0.5 * most.max(0) as f32));
        self.key.set(t.knobs[KEY]);
        self.vocals.amount.set(part(VOCALS));
        self.sides.iter_mut().for_each(|s| s.set(t));
        self.spoken.set(part(SPEECH));
        let width = part(WIDTH);
        self.side.set(if width < 0.0 { 1.0 + width } else { 1.0 + 1.2 * width });
        self.middle.set(1.0 - 0.15 * width.max(0.0));
        self.surround.amount.set(part(SURROUND));
        self.crossfeed.amount.set(part(CROSSFEED));
        self.night.set(part(NIGHT));
        self.place.set(t.knobs[PLACE], part(PLACE_AMOUNT));
        self.special.set(t.knobs[SPECIAL], part(SPECIAL_AMOUNT));
        let (volume, balance) = (gain(t.knobs[VOLUME] as f32), part(BALANCE));
        self.volume[0].set(volume * (1.0 - balance.max(0.0)));
        self.volume[1].set(volume * (1.0 + balance.min(0.0)));
    }

    pub fn process(&mut self, frames: &mut [Frame]) {
        for x in frames {
            // Bozuk bir örnek süzgeçlerde kalıp sesi sonsuza dek bozmasın.
            let y = x.map(|v| if v.is_finite() { v.clamp(-4.0, 4.0) } else { 0.0 });
            *x = self.step(y);
        }
    }

    fn step(&mut self, x: Frame) -> Frame {
        let head = self.head.step();
        let x = self.vocals.step(self.key.step(x.map(|v| v * head)));
        let [l, r] = [self.sides[0].step(x[0]), self.sides[1].step(x[1])];
        let (mut mid, mut side) = ((l + r) / 2.0, (l - r) / 2.0);
        let spoken = self.spoken.step();
        let near = self.speech.iter_mut().fold(mid, |x, f| f.step(x));
        mid += (near - mid) * spoken;
        side *= (1.0 - 0.45 * spoken) * self.side.step();
        mid *= self.middle.step();
        let x = self.surround.step([mid + side, mid - side]);
        let x = self.crossfeed.step(x);
        let even = self.night.step(x[0].abs().max(x[1].abs()));
        let x = self.special.step(self.place.step(x.map(|v| v * even)));
        self.ceiling.step([x[0] * self.volume[0].step(), x[1] * self.volume[1].step()])
    }
}

/// Bir kanalın ton ayarları.
struct Side {
    equalizer: Equalizer,
    bass: Switched<1>,
    full: Switched<2>,
    low: [Biquad; 2],
    over: [Biquad; 2],
    deep: Smooth,
    high: Biquad,
    mud: Biquad,
    clear: Smooth,
    top: [Biquad; 2],
    repair: Smooth,
}

impl Side {
    fn new() -> Self {
        Side {
            equalizer: Equalizer::new(),
            bass: Switched::new(|_| Biquad::bass(95.0, 0.0)),
            full: Switched::new(|i| Self::fuller(i, 0.0)),
            low: [Biquad::lowpass(115.0), Biquad::highpass(28.0)],
            over: [Biquad::highpass(95.0), Biquad::lowpass(420.0)],
            deep: Smooth::new(0.0),
            high: Biquad::highpass(3800.0),
            mud: Biquad::peak(300.0, 0.8, -3.0),
            clear: Smooth::new(0.0),
            top: [Biquad::highpass(5500.0), Biquad::highpass(9500.0)],
            repair: Smooth::new(0.0),
        }
    }

    fn fuller(i: usize, amount: f64) -> Biquad {
        if i == 0 {
            Biquad::bass(130.0, 9.0 * amount)
        } else {
            Biquad::treble(6500.0, 5.0 * amount)
        }
    }

    fn set(&mut self, t: &SpeakerTune) {
        let part = |k: usize| t.knobs[k] as f32 / 100.0;
        self.equalizer.set(&t.bands);
        let (bass, full) = (t.knobs[BASS], t.knobs[FULL]);
        self.bass.set(bass, |_| Biquad::bass(95.0, 0.1 * bass as f64));
        self.full.set(full, |i| Self::fuller(i, 0.01 * full as f64));
        self.deep.set(part(DEEP));
        self.clear.set(part(CLEAR));
        self.repair.set(part(REPAIR));
    }

    fn step(&mut self, x: f32) -> f32 {
        let y = self.full.step(self.bass.step(self.equalizer.step(x)));
        // Bükülen bas, kendi katlarını üretir; kulak bunlardan asıl notayı duyar.
        let low = self.low.iter_mut().fold(x, |x, f| f.step(x));
        let bent = (low.abs() - 0.5 * low * low.abs()) * 1.8 + (3.0 * low).tanh() * 0.4;
        let over = self.over.iter_mut().fold(bent, |x, f| f.step(x));
        let high = self.high.step(x);
        let clear = self.mud.step(y) - y + 0.9 * (4.0 * high).tanh() / 4.0;
        let [near, top] = &mut self.top;
        let lost = top.step(near.step(x).abs());
        y + 1.6 * over * self.deep.step()
            + clear * self.clear.step()
            + 1.8 * lost * self.repair.step()
    }
}

/// Ortadaki sesi, yani çoğu kayıtta şarkıcıyı kısar; bas ve en tizler kalır.
struct Vocals {
    low: Biquad,
    high: Biquad,
    amount: Smooth,
}

impl Vocals {
    fn new() -> Self {
        Vocals {
            low: Biquad::lowpass(170.0),
            high: Biquad::highpass(9000.0),
            amount: Smooth::new(0.0),
        }
    }

    fn step(&mut self, [l, r]: Frame) -> Frame {
        let mid = (l + r) / 2.0;
        let kept = self.low.step(mid) + self.high.step(mid);
        let change = (kept - mid) * self.amount.step();
        [l + change, r + change]
    }
}

/// Müziğin tonunu değiştirir, hızını değiştirmez: iki okuyucu sırayla geriden gelir.
struct Key {
    lines: [Line; 2],
    /// Okuyucunun penceredeki yeri, 0..1.
    at: f32,
    step: f32,
    mix: Smooth,
}

impl Key {
    const WINDOW: f32 = 64.0;

    fn new() -> Self {
        let line = || Line::new(Self::WINDOW + 1.0);
        Key { lines: [line(), line()], at: 0.0, step: 0.0, mix: Smooth::new(0.0) }
    }

    fn set(&mut self, half_tones: i16) {
        self.mix.set(if half_tones == 0 { 0.0 } else { 1.0 });
        if half_tones != 0 {
            let speed = 2f32.powf(half_tones as f32 / 12.0);
            self.step = (1.0 - speed) * 1000.0 / (Self::WINDOW * RATE);
        }
    }

    fn step(&mut self, x: Frame) -> Frame {
        self.lines.iter_mut().zip(x).for_each(|(l, x)| l.push(x));
        let mix = self.mix.step();
        if mix == 0.0 {
            return x;
        }
        self.at = (self.at + self.step).rem_euclid(1.0);
        let other = (self.at + 0.5).fract();
        let weight = (std::f32::consts::PI * self.at).sin().powi(2);
        std::array::from_fn(|i| {
            let read = |at: f32| self.lines[i].read(at * Self::WINDOW);
            let y = read(self.at) * weight + read(other) * (1.0 - weight);
            x[i] + (y - x[i]) * mix
        })
    }
}

/// Sesi hoparlörlerin dışına taşır: yan sesler karşı kulağa gecikmeli ve ters gider.
struct Surround {
    lines: [Line; 2],
    low: Biquad,
    high: Biquad,
    amount: Smooth,
}

impl Surround {
    fn new() -> Self {
        Surround {
            lines: [Line::new(20.0), Line::new(20.0)],
            low: Biquad::highpass(250.0),
            high: Biquad::lowpass(7000.0),
            amount: Smooth::new(0.0),
        }
    }

    fn step(&mut self, [l, r]: Frame) -> Frame {
        let side = self.high.step(self.low.step((l - r) / 2.0));
        self.lines[0].push(side);
        self.lines[1].push((l + r) / 2.0);
        let a = self.amount.step();
        let far = 0.9 * self.lines[0].read(11.0) + 0.5 * side;
        // Ortadaki ses de iki kulağa biraz farklı gelir; tek kanallı kayıt böyle açılır.
        let near = 0.22 * (self.lines[1].read(9.3) - self.lines[1].read(15.7));
        [l + a * (far + near), r - a * (far + near)]
    }
}

/// Kulaklıkta her kulağa, hoparlörden olduğu gibi karşı kanaldan da biraz ses gider.
struct Crossfeed {
    lines: [Line; 2],
    low: [Biquad; 2],
    amount: Smooth,
}

impl Crossfeed {
    fn new() -> Self {
        Crossfeed {
            lines: [Line::new(1.0), Line::new(1.0)],
            low: [Biquad::lowpass(700.0), Biquad::lowpass(700.0)],
            amount: Smooth::new(0.0),
        }
    }

    fn step(&mut self, x: Frame) -> Frame {
        let low = [self.low[0].step(x[0]), self.low[1].step(x[1])];
        self.lines.iter_mut().zip(low).for_each(|(l, x)| l.push(x));
        let a = 0.42 * self.amount.step();
        [
            x[0] + a * (self.lines[1].read(0.3) - low[0]),
            x[1] + a * (self.lines[0].read(0.3) - low[1]),
        ]
    }
}

/// Seçimi değiştirirken önce kısar, sonra değiştirir, sonra açar.
struct Choice {
    now: i16,
    next: i16,
    mix: f32,
}

impl Choice {
    fn new() -> Self {
        Choice { now: 0, next: 0, mix: 0.0 }
    }

    /// İkinci değer, yeni seçimin şu an kurulması gerektiğini söyler.
    fn step(&mut self) -> (f32, bool) {
        const STEP: f32 = 1.0 / (0.03 * RATE);
        if self.now != self.next {
            self.mix -= STEP;
            if self.mix <= 0.0 {
                (self.now, self.mix) = (self.next, 0.0);
                return (0.0, true);
            }
        } else if self.now != 0 {
            self.mix = (self.mix + STEP).min(1.0);
        }
        (self.mix, false)
    }
}

/// Seçilen ortamın yankısı.
struct Venue {
    choice: Choice,
    hall: Hall,
    far: Line,
    lid: [Biquad; 2],
    amount: Smooth,
}

impl Venue {
    fn new() -> Self {
        Venue {
            choice: Choice::new(),
            hall: Hall::new(1.0, 0.3),
            far: Line::new(310.0),
            lid: [Biquad::lowpass(20_000.0), Biquad::lowpass(20_000.0)],
            amount: Smooth::new(0.5),
        }
    }

    fn set(&mut self, place: i16, amount: f32) {
        self.choice.next = place;
        self.amount.set(amount);
    }

    fn step(&mut self, x: Frame) -> Frame {
        let (mix, new) = self.choice.step();
        if self.choice.now == 0 {
            return x;
        }
        let Some(p) = PLACES.get(self.choice.now as usize - 1) else { return x };
        if new {
            self.hall.shape(p.size, p.decay, p.bright);
            self.far.clear();
            let hz = if p.lid > 0.0 { p.lid as f64 } else { 20_000.0 };
            self.lid = [Biquad::lowpass(hz), Biquad::lowpass(hz)];
        }
        let old = self.far.read(p.wait);
        // Ses yankıya birden girerse girişteki çıtırtı salonda dolaşır.
        self.far.push((x[0] + x[1]) / 2.0 * mix + p.echo * old);
        let wet = self.hall.pair(old * self.hall.evenness());
        let a = self.amount.step();
        std::array::from_fn(|i| {
            let lidded = self.lid[i].step(x[i]);
            let own = if p.lid > 0.0 { x[i] + (lidded - x[i]) * a.sqrt() } else { x[i] };
            let y = own * (1.0 - 0.35 * a) + (2.4 * wet[i] + 0.9 * p.echo * old) * p.level * a;
            x[i] + (y - x[i]) * mix
        })
    }
}

/// Müziğe uygulanan eğlenceli efektler.
struct Special {
    choice: Choice,
    amount: Smooth,
    turn: Wave,
    lines: [Line; 2],
    wow: [Vibrato; 2],
    flutter: [Vibrato; 2],
    low: [[Biquad; 2]; 2],
    high: [Biquad; 2],
    noise: Noise,
    crackle: f32,
    hiss: Biquad,
    held: Frame,
    count: f32,
    phase: [[f32; 2]; 4],
}

impl Special {
    fn new() -> Self {
        let pair = |f: fn() -> Biquad| [f(), f()];
        Special {
            choice: Choice::new(),
            amount: Smooth::new(0.6),
            turn: Wave::new(0.11),
            lines: [Line::new(2.0), Line::new(2.0)],
            wow: [Vibrato::new(0.55, 1.6), Vibrato::new(0.55, 1.6)],
            flutter: [Vibrato::new(6.3, 0.12), Vibrato::new(6.3, 0.12)],
            low: [pair(|| Biquad::lowpass(20_000.0)), pair(|| Biquad::lowpass(20_000.0))],
            high: pair(|| Biquad::highpass(20.0)),
            noise: Noise::new(),
            crackle: 0.0,
            hiss: Biquad::highpass(1200.0),
            held: [0.0; 2],
            count: 0.0,
            phase: [[0.0; 2]; 4],
        }
    }

    fn set(&mut self, special: i16, amount: f32) {
        self.choice.next = special;
        self.amount.set(amount);
    }

    /// Seçilen efektin süzgeçleri: üst ve alt sınır, Hz.
    fn limits(special: i16) -> (f64, f64) {
        match special {
            2 => (9000.0, 45.0),
            3 => (10_500.0, 35.0),
            4 => (3300.0, 320.0),
            5 => (420.0, 30.0),
            6 => (9000.0, 60.0),
            _ => (20_000.0, 20.0),
        }
    }

    fn filter(&mut self, i: usize, x: f32) -> f32 {
        let y = self.low[i].iter_mut().fold(x, |x, f| f.step(x));
        self.high[i].step(y)
    }

    fn step(&mut self, x: Frame) -> Frame {
        let (mix, new) = self.choice.step();
        if self.choice.now == 0 {
            return x;
        }
        if new {
            let (top, bottom) = Self::limits(self.choice.now);
            self.low = [(); 2].map(|_| [(); 2].map(|_| Biquad::lowpass(top)));
            self.high = [(); 2].map(|_| Biquad::highpass(bottom));
            self.lines.iter_mut().for_each(Line::clear);
            self.wow.iter_mut().chain(&mut self.flutter).for_each(Vibrato::clear);
            (self.held, self.phase, self.crackle) = ([0.0; 2], [[0.0; 2]; 4], 0.0);
        }
        let a = self.amount.step();
        let mono = (x[0] + x[1]) / 2.0;
        let y = match self.choice.now {
            1 => self.around(x, mono, a),
            2 => {
                let hit = self.noise.next();
                // Saniyede birkaç çıt; boyları farklı.
                if hit.abs() > 1.0 - 0.000_06 * (1.0 + 2.0 * a) {
                    self.crackle = 0.11 * (0.3 + a) * self.noise.next();
                }
                self.crackle *= 0.86;
                let dust = self.crackle + 0.0014 * a * self.noise.next();
                std::array::from_fn(|i| {
                    let y = self.wow[i].step(x[i], 0.55 * a);
                    self.filter(i, y) * 0.95 + dust
                })
            }
            3 => {
                let noise = self.noise.next();
                let hiss = 0.0035 * a * self.hiss.step(noise);
                std::array::from_fn(|i| {
                    let y = self.flutter[i].step(x[i], a);
                    let y = self.wow[i].step(y, 0.25 * a);
                    let drive = 1.0 + 2.5 * a;
                    self.filter(i, (drive * y).tanh() / drive.sqrt()) + hiss
                })
            }
            4 => {
                let drive = 1.0 + 6.0 * a;
                let y = self.filter(0, mono);
                let y = (drive * y).tanh() / drive.powf(0.6) * 1.25;
                let static_ = 0.006 * a * self.noise.next();
                [y + static_; 2]
            }
            5 => {
                let y = self.filter(0, mono) * 1.3;
                x.map(|v| y + (v - y) * 0.12 * (1.0 - a))
            }
            6 => {
                // 48 kHz'den en az 5 kHz'e iner, 4-8 bitle yuvarlanır.
                self.count += 1.0;
                if self.count >= 1.5 + 8.0 * a {
                    self.count = 0.0;
                    let steps = 2f32.powf(7.0 - 3.5 * a);
                    self.held = x.map(|v| (v * steps).round() / steps);
                }
                let held = self.held;
                std::array::from_fn(|i| self.filter(i, held[i]))
            }
            _ => self.space(x, a),
        };
        std::array::from_fn(|i| x[i] + (y[i] - x[i]) * mix)
    }

    /// Ses başın çevresinde döner: uzak kulağa geç, kısık ve boğuk gelir.
    fn around(&mut self, x: Frame, mono: f32, a: f32) -> Frame {
        let way = self.turn.next() * a;
        self.lines.iter_mut().for_each(|l| l.push(mono));
        let side = (x[0] - x[1]) / 2.0 * (1.0 - 0.8 * a);
        std::array::from_fn(|i| {
            let sign = if i == 0 { -1.0 } else { 1.0 };
            let near = 0.5 + 0.5 * sign * way;
            let y = self.lines[i].read(0.65 * (1.0 - near));
            1.25 * y * (0.12 + 0.88 * near).sqrt() - sign * side
        })
    }

    /// Yavaşça gezen çukurlar; sol ve sağda farklı yerde.
    fn space(&mut self, x: Frame, a: f32) -> Frame {
        let way = self.turn.next();
        std::array::from_fn(|i| {
            let sign = if i == 0 { 1.0 } else { -1.0 };
            let hz = 700.0 * 2f32.powf(1.8 * way * sign);
            let w = (std::f32::consts::PI * hz / RATE).tan();
            let c = (w - 1.0) / (w + 1.0);
            let mut y = x[i];
            for p in &mut self.phase {
                let out = c * y + p[i];
                p[i] = super::parts::flush(y - c * out);
                y = out;
            }
            x[i] + 0.9 * a * y
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dsp::limiter::CEILING;
    use crate::dsp::testsig::*;
    use crate::dsp::tools::decibel;

    fn with(knobs: &[(usize, i16)]) -> SpeakerTune {
        let mut t = START;
        knobs.iter().for_each(|(k, v)| t.knobs[*k] = *v);
        t
    }

    fn run(t: &SpeakerTune, x: &[Frame]) -> Vec<Frame> {
        let mut s = Speaker::new();
        s.set(t);
        let mut y = x.to_vec();
        s.process(&mut y);
        y
    }

    /// Ortada bir ses, soldan bas, sağdan tiz; kısa duraklarla.
    fn music(secs: f32) -> Vec<Frame> {
        let (a, b) = (voice(140.0, 900.0, secs), noise(secs));
        (0..a.len())
            .map(|i| {
                let bass = 0.12 * (i as f32 * 55.0 * std::f32::consts::TAU / RATE).sin();
                let on = if i % 30_000 < 22_000 { 1.0 } else { 0.1 };
                [on * (0.4 * a[i] + bass + 0.1 * b[i]), on * (0.4 * a[i] + 0.3 * b[i])]
            })
            .collect()
    }

    fn side(x: &[Frame], i: usize) -> Vec<f32> {
        x.iter().map(|f| f[i]).collect()
    }

    fn all(x: &[Frame]) -> Vec<f32> {
        x.iter().flatten().copied().collect()
    }

    fn db(x: &[Frame]) -> f32 {
        decibel(rms(&all(x)))
    }

    #[test]
    fn untouched_settings_change_nothing() {
        let x = music(1.0);
        let y = run(&START, &x);
        for (a, b) in x.iter().zip(&y[Ceiling::AHEAD..]) {
            assert!((a[0] - b[0]).abs() < 1e-4 && (a[1] - b[1]).abs() < 1e-4, "{a:?} {b:?}");
        }
    }

    /// Hiçbir düğme, ortam ve özel efekt boşuna durmaz; hiçbiri sesi bozup susturmaz.
    #[test]
    fn everything_is_heard() {
        let x = music(1.5);
        let plain = run(&START, &x);
        let mut tries: Vec<(String, SpeakerTune)> = Vec::new();
        for (k, about) in KNOBS.iter().enumerate() {
            if ![PLACE, PLACE_AMOUNT, SPECIAL, SPECIAL_AMOUNT].contains(&k) {
                for v in [about.low, about.high].into_iter().filter(|v| *v != 0) {
                    tries.push((format!("{} {v}", about.id), with(&[(k, v)])));
                }
            }
        }
        for (i, p) in PLACES.iter().enumerate() {
            tries.push((p.names[0].into(), with(&[(PLACE, i as i16 + 1)])));
        }
        for (i, s) in SPECIALS.iter().enumerate() {
            tries.push((s[0].into(), with(&[(SPECIAL, i as i16 + 1)])));
        }
        for r in &READY[1..] {
            tries.push((r.names[0].into(), r.over(&START)));
        }
        for (name, t) in tries {
            let y = run(&t, &x);
            let gap: Vec<f32> = all(&plain).iter().zip(all(&y)).map(|(a, b)| a - b).collect();
            let change = rms(&gap) / rms(&all(&plain));
            assert!(change > 0.02, "{name}: {change}");
            assert!(y.iter().flatten().all(|v| v.abs() <= CEILING), "{name}");
            let louder = db(&y) - db(&plain);
            let free = name.starts_with("volume") || name.starts_with("balance");
            assert!(free || louder.abs() < 7.5, "{name}: {louder} dB");
        }
    }

    #[test]
    fn the_louder_button_never_breaks_the_sound() {
        let x = music(1.0);
        let y = run(&with(&[(VOLUME, 20), (BASS, 100), (FULL, 100)]), &x);
        assert!(y.iter().flatten().all(|v| v.abs() <= CEILING));
        assert!(db(&y) > db(&x) + 6.0);
    }

    #[test]
    fn every_place_dies_away() {
        let mut x = music(0.5);
        x.resize(16 * 48_000, [0.0; 2]);
        for i in 1..=PLACES.len() as i16 {
            let y = run(&with(&[(PLACE, i), (PLACE_AMOUNT, 100)]), &x);
            let end = y[15 * 48_000..].iter().flatten().fold(0.0f32, |m, v| m.max(v.abs()));
            assert!(end < 2e-4, "{}: {end}", PLACES[i as usize - 1].names[0]);
        }
    }

    #[test]
    fn a_hangar_rings_longer_than_a_room() {
        let mut x = music(0.45);
        x.resize(3 * 48_000, [0.0; 2]);
        let tail = |name: &str| {
            let i = PLACES.iter().position(|p| p.names[1] == name).unwrap() as i16 + 1;
            db(&run(&with(&[(PLACE, i)]), &x)[48_000..96_000])
        };
        assert!(tail("Hangar") > tail("Room") + 25.0);
        assert!(tail("Concert hall") > tail("Living room") + 20.0);
    }

    #[test]
    fn the_key_moves_the_pitch() {
        let x: Vec<Frame> = voice(200.0, 900.0, 2.0).iter().map(|v| [*v; 2]).collect();
        for half in [-6, -2, 3, 6] {
            let y = side(&run(&with(&[(KEY, half)]), &x), 0);
            let found = f0_of(&y[30_000..60_000]).expect("perde kayboldu");
            let want = 200.0 * 2f32.powf(half as f32 / 12.0);
            assert!((found / want - 1.0).abs() < 0.03, "{half}: {found} {want}");
        }
    }

    #[test]
    fn the_singer_goes_and_the_sides_stay() {
        let (v, n) = (voice(300.0, 1200.0, 1.0), noise(1.0));
        let t = with(&[(VOCALS, 100)]);
        let singer: Vec<Frame> = v.iter().map(|v| [*v; 2]).collect();
        let sides: Vec<Frame> = n.iter().map(|v| [*v, -v]).collect();
        let drop = |x: &[Frame]| db(&x[9600..]) - db(&run(&t, x)[9600..]);
        assert!(drop(&singer) > 9.0, "{}", drop(&singer));
        assert!(drop(&sides).abs() < 0.2);
    }

    #[test]
    fn mono_and_balance_do_what_they_say() {
        let x = music(1.0);
        let y = run(&with(&[(WIDTH, -100)]), &x);
        assert!(y[9600..].iter().all(|f| (f[0] - f[1]).abs() < 1e-5));
        let y = run(&with(&[(BALANCE, 100)]), &x);
        assert!(rms(&side(&y[9600..], 0)) < 1e-5 && rms(&side(&y[9600..], 1)) > 0.01);
    }

    #[test]
    fn broken_samples_do_not_poison_the_sound() {
        let mut x = music(1.0);
        for (i, v) in [f32::NAN, f32::INFINITY, -1e30].iter().enumerate() {
            x[1000 * i + 500] = [*v; 2];
        }
        let t = with(&[(PLACE, 8), (SPECIAL, 7), (KEY, 2), (SURROUND, 50), (NIGHT, 50)]);
        let y = run(&t, &x);
        assert!(y.iter().flatten().all(|v| v.abs() <= CEILING) && db(&y[24_000..]) > -60.0);
    }

    #[test]
    fn changing_settings_does_not_click() {
        let wave = |i: usize| 0.25 * (i as f32 * 110.0 * std::f32::consts::TAU / RATE).sin();
        let mut s = Speaker::new();
        let mut y: Vec<Frame> = (0..192_000).map(|i| [wave(i), 0.8 * wave(i)]).collect();
        for (i, b) in y.chunks_mut(480).enumerate() {
            let n = i / 20;
            let mut t = READY[n % READY.len()].over(&START);
            t.knobs[PLACE] = (n * 5 % 24) as i16;
            s.set(&t);
            s.process(b);
        }
        let y = side(&y, 0);
        let bend = y.windows(3).fold(0.0f32, |m, w| m.max((w[0] - 2.0 * w[1] + w[2]).abs()));
        assert!(bend < 0.02, "{bend}");
    }

    #[test]
    fn a_ready_setting_keeps_your_own_choices() {
        let mine = with(&[(VOLUME, 5), (PLACE, 3), (KEY, -2), (BASS, 90)]);
        for r in &READY {
            let t = r.over(&mine);
            assert_eq!((t.knobs[VOLUME], t.knobs[PLACE], t.knobs[KEY]), (5, 3, -2));
            for (v, k) in t.knobs.iter().zip(&KNOBS) {
                assert!((k.low..=k.high).contains(v), "{} {}", r.names[0], k.id);
            }
        }
    }
}

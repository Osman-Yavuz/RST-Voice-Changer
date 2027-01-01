//! Perdeden sonra eklenen efektler. Her sesin kendi efekti ve ona özel üç ayarı vardır.

use super::biquad::Biquad;
use super::parts::{Echo, Follow, Hall, Line, Noise, Vibrato, Wave, flush};
use super::psola::Manner;
use super::{BLOCK, Block, SAMPLE_RATE, fade};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Effect {
    Own,
    Girl,
    Child,
    Deep,
    High,
    Giant,
    Squirrel,
    Robot,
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

/// Sese özel üç ayar, 0..1.
type Own = [f32; 3];

fn share(own: [u8; 3]) -> Own {
    own.map(|v| v.min(100) as f32 / 100.0)
}

impl Effect {
    /// Tanımdaki sırayla.
    pub const ALL: [Effect; 18] = [
        Effect::Own,
        Effect::Girl,
        Effect::Child,
        Effect::Deep,
        Effect::High,
        Effect::Giant,
        Effect::Squirrel,
        Effect::Robot,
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

    /// Sese özel ayarların ses tellerine düşen payı.
    pub fn manner(self, own: [u8; 3]) -> Manner {
        let plain = Manner::default();
        let [a, b, c] = share(own);
        match self {
            Effect::Girl | Effect::High => Manner { life: 1.0 + 0.8 * c, jitter: 0.1, ..plain },
            Effect::Child => Manner { life: 1.0 + 0.9 * c, jitter: 0.15, ..plain },
            Effect::Deep => Manner { rough: 0.6 * c, jitter: 0.3 * c, ..plain },
            Effect::Giant => Manner { rough: 0.3 * a + 0.5 * b, jitter: 0.5 * b, ..plain },
            Effect::Squirrel => Manner { life: 1.0 + 0.9 * c, shake: 0.9 * b, speed: 8.5, ..plain },
            Effect::Monster => Manner { rough: 0.2 + 0.8 * a, jitter: 0.7 * a, ..plain },
            Effect::Ghost => Manner { life: 1.3, shake: 1.3 * a, speed: 4.3, ..plain },
            Effect::Grandpa => {
                Manner { life: 1.1, shake: 0.9 * a, speed: 5.7, rough: 0.35 * b, jitter: 0.8 * b }
            }
            _ => plain,
        }
    }

    fn part(self) -> Box<dyn Part> {
        match self {
            Effect::Own => Box::new(Plain::new()),
            Effect::Girl => Box::new(Young::new(&GIRL)),
            Effect::Child => Box::new(Young::new(&CHILD)),
            Effect::High => Box::new(Young::new(&HIGH)),
            Effect::Squirrel => Box::new(Young::new(&SQUIRREL)),
            Effect::Deep => Box::new(Deep::new()),
            Effect::Giant => Box::new(Giant::new()),
            Effect::Robot => Box::new(Robot::new()),
            Effect::Radio => Box::new(Radio::new()),
            Effect::Cave => Box::new(Cave::new()),
            Effect::Monster => Box::new(Monster::new()),
            Effect::Alien => Box::new(Alien::new()),
            Effect::Ghost => Box::new(Ghost::new()),
            Effect::Choir => Box::new(Choir::new()),
            Effect::Underwater => Box::new(Underwater::new()),
            Effect::Megaphone => Box::new(Megaphone::new()),
            Effect::Mountain => Box::new(Mountain::new()),
            Effect::Grandpa => Box::new(Grandpa::new()),
        }
    }
}

trait Part: Send {
    /// Ayarlara bağlı süzgeçleri kurar; ayar değiştikçe blok başında çağrılır.
    fn tune(&mut self, _own: &Own) {}

    /// `air`, sesin perdesiz fısıltısıdır.
    fn step(&mut self, x: f32, air: f32, own: &Own) -> f32;

    /// İçinde kalan sesi siler.
    fn clear(&mut self);

    /// Ayar blok boyunca `from` değerinden `to` değerine kayar.
    fn run(&mut self, block: &Block, air: &Block, from: &Own, to: &Own) -> Block {
        std::array::from_fn(|i| {
            let t = (i + 1) as f32 / BLOCK as f32;
            let own = std::array::from_fn(|k| from[k] + (to[k] - from[k]) * t);
            self.step(block[i], air[i], &own)
        })
    }
}

pub(crate) struct Effects {
    /// `Effect::ALL` sırasıyla.
    parts: [Box<dyn Part>; 18],
    current: Effect,
    wanted: Effect,
    own: Own,
    goal: Own,
}

impl Effects {
    pub fn new() -> Self {
        Effects {
            parts: Effect::ALL.map(Effect::part),
            current: Effect::Own,
            wanted: Effect::Own,
            own: [0.0; 3],
            goal: [0.0; 3],
        }
    }

    pub fn set(&mut self, effect: Effect, own: [u8; 3]) {
        (self.wanted, self.goal) = (effect, share(own));
    }

    pub fn process(&mut self, block: &mut Block, air: &Block) {
        let (from, to) = (self.current, self.wanted);
        if from == to {
            // Ayar hedefine birkaç blokta varır; ani değişim çıtlar.
            let old = self.own;
            for (now, goal) in self.own.iter_mut().zip(self.goal) {
                *now += (goal - *now) * 0.25;
                if (goal - *now).abs() < 0.002 {
                    *now = goal;
                }
            }
            let part = &mut self.parts[to as usize];
            if old != self.own {
                part.tune(&self.own);
            }
            *block = part.run(block, air, &old, &self.own);
            return;
        }
        // Yeni efekt boş başlar ve bir blok boyunca eskisinin yerine geçer.
        let old = self.parts[from as usize].run(block, air, &self.own, &self.own);
        (self.current, self.own) = (to, self.goal);
        let part = &mut self.parts[to as usize];
        part.tune(&self.own);
        part.clear();
        *block = fade(&old, &part.run(block, air, &self.own, &self.own));
    }
}

impl Default for Effects {
    fn default() -> Self {
        Self::new()
    }
}

/// Yumuşak bozulma; kısık seste kazancı 1'dir.
fn warm(x: f32, drive: f32) -> f32 {
    (x * drive).tanh() / drive
}

/// Kendi sesin: tokluk, parlaklık, ses dengesi. Hepsi sıfırken ses hiç değişmez.
struct Plain {
    bass: Biquad,
    treble: Biquad,
    level: Follow,
}

impl Plain {
    fn new() -> Self {
        Plain {
            bass: Biquad::bass(190.0, 0.0),
            treble: Biquad::treble(4200.0, 0.0),
            level: Follow::new(4.0, 160.0),
        }
    }
}

impl Part for Plain {
    fn tune(&mut self, own: &Own) {
        self.bass.retune(Biquad::bass(190.0, 10.0 * own[0] as f64));
        self.treble.retune(Biquad::treble(4200.0, 10.0 * own[1] as f64));
    }

    fn step(&mut self, x: f32, _: f32, own: &Own) -> f32 {
        let y = self.treble.step(self.bass.step(x));
        let level = self.level.step(y);
        if *own == [0.0; 3] {
            return x;
        }
        // Kısık konuşmayı yükseltir; fısıltıdan kısık olan gürültüdür, ona dokunmaz.
        let lift = (0.22 / level.max(0.02)).clamp(0.5, 5.0) * (level / 0.02).min(1.0);
        y * (1.0 + own[2] * (lift.max(0.5) - 1.0) * (level / 0.02).min(1.0))
    }

    fn clear(&mut self) {
        self.bass.clear();
        self.treble.clear();
        self.level.clear();
    }
}

/// Ağzı küçük konuşanların tınısı. Kadın ve çocuk sesinde en güçlü katman perdenin kendisidir,
/// 1 kHz çevresi daha sakindir; yalnızca perdeyi yükseltmek bunu vermez.
struct Look {
    /// Göğüs sesinin kesildiği yer.
    cut: f64,
    /// Perdenin bulunduğu yer ve oradaki artış; 900 Hz çevresindeki azalma.
    root: (f64, f64),
    calm: f64,
    /// Nefesin ayarsız payı ve ayarla eklenen.
    breath: [f32; 2],
    /// Genizden gelen tınının en çoğu.
    nose: f64,
}

/// Ayarlar: parlaklık, nefes, canlılık.
const GIRL: Look =
    Look { cut: 130.0, root: (215.0, 7.0), calm: -3.5, breath: [0.03, 0.8], nose: 0.0 };
/// Ayarlar: parlaklık, genizden, canlılık.
const CHILD: Look =
    Look { cut: 170.0, root: (290.0, 6.0), calm: -2.0, breath: [0.12, 0.0], nose: 9.0 };
/// Ayarlar: parlaklık, nefes, canlılık.
const HIGH: Look =
    Look { cut: 100.0, root: (190.0, 2.0), calm: -1.5, breath: [0.0, 1.1], nose: 0.0 };
/// Ayarlar: parlaklık, cıvıltı, canlılık.
const SQUIRREL: Look =
    Look { cut: 150.0, root: (250.0, 2.0), calm: 0.0, breath: [0.0, 0.0], nose: 0.0 };

struct Young {
    look: &'static Look,
    cut: [Biquad; 2],
    root: Biquad,
    calm: Biquad,
    bright: Biquad,
    nose: Biquad,
    /// Havanın yalnızca üst bölgesi duyulur; altı sesi boğuk yapardı.
    air: [Biquad; 2],
}

impl Young {
    fn new(look: &'static Look) -> Self {
        Young {
            look,
            cut: [Biquad::highpass(look.cut), Biquad::highpass(look.cut)],
            root: Biquad::peak(look.root.0, 1.0, look.root.1),
            calm: Biquad::peak(900.0, 0.8, look.calm),
            bright: Biquad::treble(3000.0, 0.0),
            nose: Biquad::peak(1150.0, 1.6, 0.0),
            air: [Biquad::highpass(1900.0), Biquad::highpass(1900.0)],
        }
    }
}

impl Part for Young {
    fn tune(&mut self, own: &Own) {
        self.bright.retune(Biquad::treble(3000.0, 12.0 * (own[0] as f64 - 0.5)));
        self.nose.retune(Biquad::peak(1150.0, 1.6, self.look.nose * own[1] as f64));
    }

    fn step(&mut self, x: f32, air: f32, own: &Own) -> f32 {
        let [low, more] = self.look.breath;
        let air = self.air.iter_mut().fold(air, |x, f| f.step(x));
        let y = self.cut.iter_mut().fold(x, |x, f| f.step(x));
        let y = self.nose.step(self.calm.step(self.root.step(y))) + air * (low + more * own[1]);
        self.bright.step(y)
    }

    fn clear(&mut self) {
        self.cut.iter_mut().chain(&mut self.air).for_each(Biquad::clear);
        let rest = [&mut self.root, &mut self.calm, &mut self.bright, &mut self.nose];
        rest.into_iter().for_each(Biquad::clear);
    }
}

/// Kalın: tokluk, sıcaklık, çatallık (ses tellerinde).
struct Deep {
    bass: Biquad,
}

impl Deep {
    fn new() -> Self {
        Deep { bass: Biquad::bass(170.0, 0.0) }
    }
}

impl Part for Deep {
    fn tune(&mut self, own: &Own) {
        self.bass.retune(Biquad::bass(170.0, 10.0 * own[0] as f64));
    }

    fn step(&mut self, x: f32, _: f32, own: &Own) -> f32 {
        let y = self.bass.step(x);
        y + (1.35 * warm(y, 5.0) - y) * own[1]
    }

    fn clear(&mut self) {
        self.bass.clear();
    }
}

/// Dev: gümbürtü, homurtu (ikisi de ses tellerinde), içinde konuştuğu taş salon.
struct Giant {
    bass: Biquad,
    hall: Hall,
}

impl Giant {
    fn new() -> Self {
        Giant { bass: Biquad::bass(120.0, 0.0), hall: Hall::new(1.1, 0.45) }
    }
}

impl Part for Giant {
    fn tune(&mut self, own: &Own) {
        self.bass.retune(Biquad::bass(120.0, 12.0 * own[0] as f64));
    }

    fn step(&mut self, x: f32, _: f32, own: &Own) -> f32 {
        let y = self.bass.step(x);
        let y = y + (1.2 * warm(y, 6.0) - y) * own[1];
        y + 0.8 * own[2] * self.hall.step(y)
    }

    fn clear(&mut self) {
        self.bass.clear();
        self.hall.clear();
    }
}

/// Robot: metal gövde, sayısal bozulma, dalgalanma.
struct Robot {
    /// Metal bir borunun çınlaması.
    pipes: [Line; 3],
    /// Basamaklanan sesin tutulan değeri ve kaç örnektir tutulduğu.
    held: (f32, f32),
    sweep: Wave,
    line: Line,
}

impl Robot {
    const PIPES: [f32; 3] = [2.27, 3.41, 4.55];

    fn new() -> Self {
        Robot {
            pipes: Self::PIPES.map(|ms| Line::new(ms + 0.1)),
            held: (0.0, 0.0),
            sweep: Wave::new(0.35),
            line: Line::new(8.0),
        }
    }
}

impl Part for Robot {
    fn step(&mut self, x: f32, _: f32, own: &Own) -> f32 {
        let [metal, digital, wave] = *own;
        let mut rung = 0.0;
        for (line, ms) in self.pipes.iter_mut().zip(Self::PIPES) {
            let old = line.read(ms);
            line.push(x + 0.78 * old);
            rung += old;
        }
        let y = x * (1.0 - 0.5 * metal) + 0.22 * metal * rung;
        // Örnek sayısı 48 binden 4 bine, basamak 2048'den 16'ya kadar iner.
        self.held.1 += 1.0;
        if self.held.1 >= 1.0 + 11.0 * digital {
            self.held.1 -= 1.0 + 11.0 * digital;
            let steps = (11.0 - 7.0 * digital).exp2();
            self.held.0 = (y * steps).round() / steps;
        }
        let y = if digital > 0.0 { self.held.0 } else { y };
        let old = self.line.read(3.8 + 3.2 * self.sweep.next());
        self.line.push(y + 0.35 * wave * old);
        y + 0.8 * wave * old
    }

    fn clear(&mut self) {
        self.pipes.iter_mut().for_each(Line::clear);
        self.line.clear();
        self.held = (0.0, 0.0);
    }
}

/// Telsiz: cızırtı, bozulma ve konuşma bitince duyulan "kşş-bip".
struct Radio {
    band: [Biquad; 4],
    level: Follow,
    noise: Noise,
    hiss: [Biquad; 2],
    /// Verici açık mı, kaç örnektir ses yok, kapanışın neresinde?
    open: bool,
    quiet: u32,
    tail: u32,
    beep: Wave,
}

impl Radio {
    /// Ses kesilince verici bu kadar sonra kapanır.
    const HOLD: u32 = SAMPLE_RATE * 35 / 100;
    /// Kapanıştaki hışırtının ve ardından bip sesinin bittiği yer.
    const SQUELCH: u32 = SAMPLE_RATE * 9 / 100;
    const END: u32 = SAMPLE_RATE * 21 / 100;

    fn new() -> Self {
        Radio {
            band: [
                Biquad::highpass(380.0),
                Biquad::highpass(380.0),
                Biquad::lowpass(2900.0),
                Biquad::lowpass(2900.0),
            ],
            level: Follow::new(3.0, 60.0),
            noise: Noise::new(),
            hiss: [Biquad::highpass(500.0), Biquad::lowpass(3300.0)],
            open: false,
            quiet: 0,
            tail: Self::END,
            beep: Wave::new(1250.0),
        }
    }
}

impl Part for Radio {
    fn step(&mut self, x: f32, _: f32, own: &Own) -> f32 {
        let [hiss, dirt, beep] = *own;
        let level = self.level.step(x);
        if level > 0.015 {
            (self.open, self.quiet) = (true, 0);
        } else if self.open {
            self.quiet += 1;
            if self.quiet > Self::HOLD {
                (self.open, self.tail) = (false, 0);
            }
        }
        let y = self.band.iter_mut().fold(x, |x, f| f.step(x));
        // Telsiz kısık sesi de yüksek sesi de aynı yükseklikte verir.
        let drive = 2.5 + 11.0 * dirt;
        let mut y = (0.34 + 0.06 * (1.0 - dirt)) * (drive * y).tanh();
        if !self.open && self.tail >= Self::END {
            return y;
        }
        // Cızırtı: sürekli hışırtı ve seyrek çıtırtılar.
        let n = self.noise.next();
        let n = n * 0.5 + if n > 0.9985 { 6.0 } else { 0.0 };
        let n = self.hiss.iter_mut().fold(n, |x, f| f.step(x));
        if self.open {
            return y + 0.22 * hiss * n;
        }
        if self.tail < Self::SQUELCH {
            y += 0.55 * beep.max(hiss * 0.5) * n;
        } else {
            let t = (self.tail - Self::SQUELCH) as f32 / (Self::END - Self::SQUELCH) as f32;
            y += 0.28 * beep * self.beep.next() * (t * std::f32::consts::PI).sin().sqrt();
        }
        self.tail += 1;
        y
    }

    fn clear(&mut self) {
        self.band.iter_mut().chain(&mut self.hiss).for_each(Biquad::clear);
        self.level.clear();
        (self.open, self.quiet, self.tail) = (false, 0, Self::END);
    }
}

/// Mağara: yankı, mağaranın büyüklüğü ve konuşurken damlayan sular.
struct Cave {
    hall: Hall,
    level: Follow,
    dice: Noise,
    drop: Wave,
    /// Damlanın başından beri geçen süre (sn) ve perdesi.
    age: f32,
    pitch: f32,
}

impl Cave {
    fn new() -> Self {
        Cave {
            hall: Hall::new(2.0, 0.3),
            level: Follow::new(20.0, 350.0),
            dice: Noise::new(),
            drop: Wave::new(1.0),
            age: 1.0,
            pitch: 1500.0,
        }
    }
}

impl Part for Cave {
    fn tune(&mut self, own: &Own) {
        self.hall.decay(0.7 + 3.0 * own[1]);
    }

    fn step(&mut self, x: f32, _: f32, own: &Own) -> f32 {
        let level = self.level.step(x).min(0.2);
        self.age += 1.0 / SAMPLE_RATE as f32;
        // Ortalama saniyede üç damla.
        if self.age > 0.12 && self.dice.next() > 1.0 - 6.0 / SAMPLE_RATE as f32 {
            self.age = 0.0;
            self.pitch = 1500.0 + 700.0 * self.dice.next();
        }
        let drip = if self.age < 0.12 {
            let rise = 1.0 + 2.5 * self.age;
            self.drop.bent(self.pitch * rise)
                * (-self.age * 45.0).exp()
                * (self.age * 900.0).min(1.0)
        } else {
            0.0
        };
        let x = x + 1.6 * own[2] * level * drip;
        let wet = 0.1 + 0.8 * own[0];
        x * (1.0 - 0.45 * own[0]) + wet * self.hall.step(x)
    }

    fn clear(&mut self) {
        self.hall.clear();
        self.level.clear();
        self.age = 1.0;
    }
}

/// Canavar: hırıltı (ses tellerinde), bozulma, derinlik.
struct Monster {
    bass: Biquad,
    edge: Biquad,
    block: Biquad,
}

impl Monster {
    fn new() -> Self {
        Monster {
            bass: Biquad::bass(150.0, 0.0),
            edge: Biquad::lowpass(5200.0),
            block: Biquad::highpass(45.0),
        }
    }
}

impl Part for Monster {
    fn tune(&mut self, own: &Own) {
        self.bass.retune(Biquad::bass(150.0, 13.0 * own[2] as f64));
    }

    fn step(&mut self, x: f32, air: f32, own: &Own) -> f32 {
        // Hırıltıda nefes de duyulur.
        let y = self.bass.step(x + 0.5 * own[0] * air);
        let drive = 1.5 + 14.0 * own[1];
        // Yukarısı aşağısından farklı ezilir; boğaz da öyle yapar.
        let lean = 0.3 * own[1];
        let y = (drive * y + lean).tanh() - lean.tanh();
        let y = self.block.step(self.edge.step(y));
        y * (0.62 / drive + 0.3 * own[1])
    }

    fn clear(&mut self) {
        [&mut self.bass, &mut self.edge, &mut self.block].into_iter().for_each(Biquad::clear);
    }
}

/// Uzaylı: metal, dalgalanma, titreşim hızı.
struct Alien {
    ring: [Wave; 2],
    sweep: Wave,
    line: Line,
}

impl Alien {
    fn new() -> Self {
        Alien {
            ring: [Wave::new(1.0), Wave::new(1.0)],
            sweep: Wave::new(0.45),
            line: Line::new(7.0),
        }
    }
}

impl Part for Alien {
    fn step(&mut self, x: f32, _: f32, own: &Own) -> f32 {
        let [metal, wave, rate] = *own;
        let hz = 35.0 + 190.0 * rate;
        let ring = 0.65 * self.ring[0].bent(hz) + 0.35 * self.ring[1].bent(hz * 1.498);
        let y = 1.45 * x * (1.0 - 0.75 * metal + 1.5 * metal * ring);
        let old = self.line.read(3.2 + 2.9 * self.sweep.next());
        self.line.push(y + 0.62 * wave * old);
        y + 0.9 * wave * old
    }

    fn clear(&mut self) {
        self.line.clear();
    }
}

/// Hayalet: titreme (ses tellerinde), yankı, fısıltı.
struct Ghost {
    low: Biquad,
    hall: Hall,
    fade: Wave,
}

impl Ghost {
    fn new() -> Self {
        Ghost { low: Biquad::highpass(230.0), hall: Hall::new(2.2, 0.2), fade: Wave::new(0.9) }
    }
}

impl Part for Ghost {
    fn step(&mut self, x: f32, air: f32, own: &Own) -> f32 {
        let [_, echo, whisper] = *own;
        let y = self.low.step(x * (1.0 - 0.75 * whisper) + 1.3 * whisper * air);
        // Ses uzaklaşıp yaklaşır.
        let y = 1.3 * y * (1.0 + 0.25 * self.fade.next());
        y * (1.0 - 0.6 * echo) + 1.25 * echo * self.hall.step(y)
    }

    fn clear(&mut self) {
        self.low.clear();
        self.hall.clear();
    }
}

/// Koro: kalabalık, dağınıklık, salon. Herkes biraz geç kalır, perdesini biraz kaydırır.
struct Choir {
    line: Line,
    /// Her kişinin gecikmesi (ms) ve onu oynatan, birbirini tutmayan iki dalga.
    others: [(f32, Wave, Wave); 7],
    hall: Hall,
}

impl Choir {
    fn new() -> Self {
        let others = [
            (9.0, 0.83, 0.31),
            (17.0, 0.61, 0.47),
            (13.0, 1.07, 0.23),
            (23.0, 0.71, 0.53),
            (28.0, 0.97, 0.37),
            (20.0, 0.53, 0.29),
            (32.0, 0.89, 0.41),
        ];
        Choir {
            line: Line::new(64.0),
            others: others.map(|(ms, a, b)| (ms, Wave::new(a), Wave::new(b))),
            hall: Hall::new(1.9, 0.3),
        }
    }
}

impl Part for Choir {
    fn step(&mut self, x: f32, _: f32, own: &Own) -> f32 {
        let [crowd, loose, hall] = *own;
        self.line.push(x);
        let mut sum = x;
        let mut power = 1.0;
        for (i, (ms, a, b)) in self.others.iter_mut().enumerate() {
            let sway = (0.5 + 2.6 * loose) * (0.6 * a.next() + 0.4 * b.next());
            let here = (1.0 + 6.0 * crowd - i as f32).clamp(0.0, 1.0) * 0.85;
            if here > 0.0 {
                sum += here * self.line.read(*ms * (0.6 + 1.1 * loose) + 1.0 + sway);
                power += here * here;
            }
        }
        let y = 0.95 * sum / power.sqrt();
        y * (1.0 - 0.3 * hall) + 0.9 * hall * self.hall.step(y)
    }

    fn clear(&mut self) {
        self.line.clear();
        self.hall.clear();
    }
}

/// Bir hava kabarcığı: küçüldükçe incelen, çabuk sönen bir çınlama.
struct Bubble {
    wave: Wave,
    /// Başından beri geçen ve bir sonrakine kalan süre, sn.
    age: f32,
    wait: f32,
    hz: f32,
    size: f32,
}

impl Bubble {
    fn step(&mut self, dice: &mut Noise) -> f32 {
        self.age += 1.0 / SAMPLE_RATE as f32;
        if self.age >= self.wait {
            let luck = dice.next() * 0.5 + 0.5;
            self.hz = 320.0 + 900.0 * luck * luck;
            self.size = 1.0 - 0.6 * luck;
            self.wait = 0.05 + 0.2 * (dice.next() * 0.5 + 0.5).powi(2);
            self.age = 0.0;
        }
        let t = self.age;
        let shape = (t * 400.0).min(1.0) * (-t * 38.0).exp();
        self.size * shape * self.wave.bent(self.hz * (1.0 + 9.0 * t))
    }
}

/// Su altı: derinlik, kabarcık, dalga.
struct Underwater {
    muffle: [Biquad; 3],
    sway: Vibrato,
    swell: Wave,
    level: Follow,
    dice: Noise,
    bubbles: [Bubble; 3],
}

impl Underwater {
    fn new() -> Self {
        let bubble = |wait| Bubble { wave: Wave::new(1.0), age: 0.0, wait, hz: 500.0, size: 0.0 };
        Underwater {
            muffle: [Biquad::lowpass(700.0), Biquad::lowpass(900.0), Biquad::peak(350.0, 1.2, 5.0)],
            sway: Vibrato::new(1.1, 3.0),
            swell: Wave::new(0.7),
            level: Follow::new(10.0, 180.0),
            dice: Noise::new(),
            bubbles: [bubble(0.02), bubble(0.07), bubble(0.13)],
        }
    }
}

impl Part for Underwater {
    fn tune(&mut self, own: &Own) {
        let hz = 1500.0 * 0.2f64.powf(own[0] as f64);
        self.muffle[0].retune(Biquad::lowpass(hz));
        self.muffle[1].retune(Biquad::lowpass(hz * 1.3));
    }

    fn step(&mut self, x: f32, _: f32, own: &Own) -> f32 {
        let [_, pops, wave] = *own;
        let level = self.level.step(x);
        let y = self.muffle.iter_mut().fold(self.sway.step(x, wave), |x, f| f.step(x));
        let y = y * (1.0 + 0.3 * wave * self.swell.next());
        let pop: f32 = self.bubbles.iter_mut().map(|b| b.step(&mut self.dice)).sum();
        0.85 * y + 1.8 * pops * level * pop
    }

    fn clear(&mut self) {
        self.muffle.iter_mut().for_each(Biquad::clear);
        self.sway.clear();
        self.level.clear();
    }
}

/// Megafon: yankılanma, geri dönüş süresi, bozulma.
struct Megaphone {
    band: [Biquad; 3],
    /// Borunun kendi çınlamaları.
    horn: [Biquad; 2],
    wall: Echo,
    dull: Biquad,
}

impl Megaphone {
    fn new() -> Self {
        Megaphone {
            band: [Biquad::highpass(480.0), Biquad::highpass(480.0), Biquad::lowpass(4600.0)],
            horn: [Biquad::peak(1250.0, 2.2, 8.0), Biquad::peak(2600.0, 3.0, 6.0)],
            wall: Echo::new(520.0),
            dull: Biquad::lowpass(2200.0),
        }
    }
}

impl Part for Megaphone {
    fn step(&mut self, x: f32, _: f32, own: &Own) -> f32 {
        let [echo, time, dirt] = *own;
        let y = self.band.iter_mut().fold(x, |x, f| f.step(x));
        let drive = 2.0 + 14.0 * dirt;
        let y = (0.42 - 0.12 * dirt) * (drive * y).tanh();
        let y = self.horn.iter_mut().fold(y, |x, f| f.step(x)) * 0.6;
        let back = self.dull.step(self.wall.read(70.0 + 430.0 * time));
        self.wall.line.push(y + 0.55 * echo * back);
        y + 0.9 * echo * back
    }

    fn clear(&mut self) {
        self.band.iter_mut().chain(&mut self.horn).for_each(Biquad::clear);
        self.wall.line.clear();
        self.dull.clear();
    }
}

/// Dağ: yankının gücü, geri dönüş süresi, tekrar sayısı. Her tekrar biraz daha boğuk ve dağınıktır.
struct Mountain {
    valley: Echo,
    far: [Biquad; 2],
    /// Uzak kayalar sesi tek parça geri vermez.
    rocks: [(Line, f32); 2],
}

impl Mountain {
    fn new() -> Self {
        Mountain {
            valley: Echo::new(960.0),
            far: [Biquad::lowpass(3200.0), Biquad::highpass(180.0)],
            rocks: [13.7, 31.3].map(|ms| (Line::new(ms + 0.1), ms)),
        }
    }
}

impl Part for Mountain {
    fn step(&mut self, x: f32, _: f32, own: &Own) -> f32 {
        let [loud, time, again] = *own;
        let mut back = self.valley.read(150.0 + 800.0 * time);
        for (line, ms) in &mut self.rocks {
            let old = line.read(*ms);
            let new = back + 0.45 * old;
            line.push(new);
            back = old - 0.45 * new;
        }
        let back = self.far.iter_mut().fold(back, |x, f| f.step(x));
        self.valley.line.push(x + (0.12 + 0.63 * again) * back);
        x + 1.15 * loud * back
    }

    fn clear(&mut self) {
        self.valley.line.clear();
        self.far.iter_mut().for_each(Biquad::clear);
        self.rocks.iter_mut().for_each(|(line, _)| line.clear());
    }
}

/// Dede: titreme ve kısıklık (ses tellerinde), zayıflık.
struct Grandpa {
    thin: Biquad,
    soft: Biquad,
    air: Biquad,
    strength: Wave,
    tired: f32,
}

impl Grandpa {
    fn new() -> Self {
        Grandpa {
            thin: Biquad::highpass(150.0),
            soft: Biquad::treble(3500.0, 0.0),
            air: Biquad::highpass(900.0),
            strength: Wave::new(5.1),
            tired: 0.0,
        }
    }
}

impl Part for Grandpa {
    fn tune(&mut self, own: &Own) {
        self.thin.retune(Biquad::highpass(90.0 + 330.0 * own[2] as f64));
        self.soft.retune(Biquad::treble(3500.0, -8.0 * own[2] as f64));
    }

    fn step(&mut self, x: f32, air: f32, own: &Own) -> f32 {
        let [shake, hoarse, _] = *own;
        let y = x + 0.8 * hoarse * self.air.step(air);
        let y = self.soft.step(self.thin.step(y));
        // Gücü düzenli bir dalgayla değil, yavaşça dolanarak azalıp çoğalır.
        let wave = self.strength.next();
        self.tired = flush(self.tired + (wave - self.tired) * 0.002);
        1.25 * y * (1.0 - 0.35 * shake * (0.5 + 0.5 * self.tired))
    }

    fn clear(&mut self) {
        [&mut self.thin, &mut self.soft, &mut self.air].into_iter().for_each(Biquad::clear);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dsp::testsig::{f0_of, rms};
    use crate::presets::PRESETS;

    fn sine(hz: f32, secs: f32) -> Vec<f32> {
        let w = hz * std::f32::consts::TAU / SAMPLE_RATE as f32;
        (0..(secs * SAMPLE_RATE as f32) as usize).map(|i| 0.1 * (i as f32 * w).sin()).collect()
    }

    fn start(effect: Effect) -> [u8; 3] {
        PRESETS.iter().find(|p| p.effect == effect).unwrap().own()
    }

    /// Sırası gelen blokta `wanted(blok)` efekti ve ayarı geçerlidir.
    fn run(wanted: impl Fn(usize) -> (Effect, [u8; 3]), x: &[f32]) -> Vec<f32> {
        let mut e = Effects::new();
        let mut out = x.to_vec();
        for (i, b) in out.as_chunks_mut::<BLOCK>().0.iter_mut().enumerate() {
            let (effect, own) = wanted(i);
            e.set(effect, own);
            let air = b.map(|x| 0.5 * x);
            e.process(b, &air);
        }
        out
    }

    fn alone(effect: Effect, x: &[f32]) -> Vec<f32> {
        run(|_| (effect, start(effect)), x)
    }

    fn with(effect: Effect, own: [u8; 3], x: &[f32]) -> Vec<f32> {
        run(|_| (effect, own), x)
    }

    fn db(ratio: f32) -> f32 {
        20.0 * ratio.max(1e-20).log10()
    }

    fn pulse(secs: usize) -> Vec<f32> {
        let mut x = vec![0.0; secs * 48_000];
        x[0] = 1.0;
        x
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

    /// En yüksek ve en kısık 5 ms arasındaki fark, dB.
    fn swing(y: &[f32]) -> f32 {
        let parts: Vec<f32> = y.chunks_exact(240).map(rms).collect();
        let (low, high) = parts.iter().fold((f32::MAX, 0.0f32), |(l, h), v| (l.min(*v), h.max(*v)));
        db(high / low)
    }

    #[test]
    fn your_own_voice_is_bit_exact_until_a_setting_is_touched() {
        let x = sine(440.0, 0.2);
        assert_eq!(alone(Effect::Own, &x), x);
        let level = |own, hz| db(rms(&with(Effect::Own, own, &sine(hz, 0.5))[9600..]) / 0.0707);
        assert!(level([100, 0, 0], 90.0) > 6.0 && level([100, 0, 0], 2000.0).abs() < 1.0);
        assert!(level([0, 100, 0], 9000.0) > 6.0 && level([0, 100, 0], 300.0).abs() < 1.0);
    }

    /// Ses dengesi kısık konuşmayı yükseltir, yüksek sesi kısar, sessizliğe dokunmaz.
    #[test]
    fn even_loudness_brings_voices_closer() {
        let level = |gain: f32| {
            let x: Vec<f32> = sine(300.0, 1.0).iter().map(|v| v * gain).collect();
            rms(&with(Effect::Own, [0, 0, 100], &x)[24_000..])
        };
        assert!(db(level(6.0) / level(0.6)) < 8.0, "{}", db(level(6.0) / level(0.6)));
        assert!(level(0.01) < 0.0015, "{}", level(0.01));
    }

    #[test]
    fn every_effect_forgets_the_old_sound() {
        let mut x = vec![0.0; 48_000];
        x[..9600].copy_from_slice(&sine(440.0, 0.2));
        for effect in Effect::ALL {
            let y = run(
                |i| {
                    let e = if (20..30).contains(&i) { Effect::Own } else { effect };
                    (e, start(e))
                },
                &x,
            );
            assert!(rms(&y[4800..9600]) > 0.01, "{effect:?} hiç ses vermedi");
            assert_eq!(rms(&y[30 * BLOCK..]), 0.0, "{effect:?}");
        }
    }

    fn jump(y: &[f32]) -> f32 {
        y.windows(2).fold(0.0f32, |m, w| m.max((w[1] - w[0]).abs()))
    }

    #[test]
    fn effect_changes_fade() {
        let x = sine(200.0, 1.0);
        let steady = Effect::ALL.map(|e| jump(&alone(e, &x)));
        for from in Effect::ALL {
            for to in Effect::ALL {
                let pick = |i| if i / 7 % 2 == 0 { from } else { to };
                let changing = jump(&run(|i| (pick(i), start(pick(i))), &x));
                let steady = steady[from as usize].max(steady[to as usize]);
                assert!(changing <= 2.0 * steady, "{from:?}-{to:?}: {changing} / {steady}");
            }
        }
    }

    /// Sürgü çekilirken çıtırtı olmaz.
    #[test]
    fn settings_move_without_clicks() {
        let x = sine(200.0, 1.0);
        for effect in Effect::ALL {
            for k in 0..3 {
                let at = |v: u8| {
                    let mut own = start(effect);
                    own[k] = v;
                    own
                };
                let steady = [0, 50, 100].map(|v| jump(&with(effect, at(v), &x)));
                let steady = steady.into_iter().fold(0.0, f32::max);
                let moving = jump(&run(|i| (effect, at(if i / 9 % 2 == 0 { 0 } else { 100 })), &x));
                assert!(moving <= 2.0 * steady, "{effect:?} {k}: {moving} / {steady}");
            }
        }
    }

    #[test]
    fn a_girl_voice_has_a_strong_root_and_no_chest() {
        let level = |hz| db(rms(&alone(Effect::Girl, &sine(hz, 0.5))[9600..]) / 0.0707);
        assert!(level(215.0) > 3.0 && level(80.0) < -12.0, "{} {}", level(215.0), level(80.0));
        assert!(level(900.0) < 0.0, "{}", level(900.0));
    }

    #[test]
    fn radio_keeps_only_the_middle() {
        let level = |hz| rms(&with(Effect::Radio, [0, 0, 0], &sine(hz, 0.5))[9600..]);
        for hz in [100.0, 9000.0] {
            let drop = db(level(hz) / level(1000.0));
            assert!(drop < -15.0, "{hz} Hz: {drop} dB");
        }
    }

    /// Konuşma bitince bir kez bipler, sonra tamamen susar.
    #[test]
    fn radio_beeps_once_after_you_stop() {
        let mut x = sine(500.0, 0.5);
        x.resize(96_000, 0.0);
        let y = alone(Effect::Radio, &x);
        let beeps: Vec<bool> = y[24_000..]
            .as_chunks::<2400>()
            .0
            .iter()
            .map(|p| tone(p, 1250.0) > 0.03 && f0_of(&p.repeat(2)).is_some())
            .collect();
        let starts = beeps.windows(2).filter(|w| !w[0] && w[1]).count();
        assert_eq!(starts, 1, "{beeps:?}");
        assert!(rms(&y[72_000..]) < 1e-6);
        let quiet = with(Effect::Radio, [0, 45, 0], &x);
        assert!(rms(&quiet[43_200..]) < 1e-6, "kapalı bip duyuldu");
    }

    #[test]
    fn cave_rings_and_dies_out() {
        let y = alone(Effect::Cave, &pulse(6));
        let peak = |from: usize| db(y[from..][..4800].iter().fold(0.0, |m, v| m.max(v.abs())));
        assert!(peak(14_400) > -60.0, "{}", peak(14_400));
        assert!(peak(240_000) < -80.0, "{}", peak(240_000));
        let size = |v| rms(&with(Effect::Cave, [50, v, 0], &pulse(3))[72_000..]);
        assert!(size(100) > 5.0 * size(0));
    }

    #[test]
    fn monster_is_distorted_and_deep() {
        let y = with(Effect::Monster, [0, 100, 0], &sine(300.0, 1.0));
        assert!(tone(&y, 600.0) > 0.03 * tone(&y, 300.0), "bozulma yok");
        let low = |v| rms(&with(Effect::Monster, [0, 0, v], &sine(70.0, 0.5))[9600..]);
        assert!(db(low(100) / low(0)) > 4.0, "{}", db(low(100) / low(0)));
    }

    #[test]
    fn alien_adds_metallic_partials() {
        let y = with(Effect::Alien, [100, 0, 30], &sine(1000.0, 1.0));
        for hz in [908.0, 1092.0] {
            assert!(tone(&y, hz) > 0.01, "{hz}: {}", tone(&y, hz));
        }
    }

    #[test]
    fn choir_voices_drift_apart() {
        let level = swing(&alone(Effect::Choir, &sine(800.0, 2.0))[9600..]);
        assert!(level > 6.0, "{level}");
    }

    #[test]
    fn underwater_is_muffled_with_bubbles_only_while_you_speak() {
        let level = |own, hz| rms(&with(Effect::Underwater, own, &sine(hz, 0.5))[9600..]);
        let muffled = db(level([50, 0, 0], 5000.0) / level([50, 0, 0], 300.0));
        assert!(muffled < -25.0, "{muffled}");
        assert!(level([50, 100, 0], 5000.0) > 0.002, "kabarcık yok");
        assert_eq!(rms(&alone(Effect::Underwater, &[0.0; 48_000])), 0.0);
    }

    #[test]
    fn megaphone_is_harsh_and_answers_after_the_set_time() {
        let level = |hz| rms(&with(Effect::Megaphone, [0, 0, 45], &sine(hz, 0.5))[9600..]);
        for hz in [100.0, 15_000.0] {
            assert!(db(level(hz) / level(1000.0)) < -12.0, "{hz} Hz");
        }
        let loud: Vec<f32> = sine(1000.0, 0.5).iter().map(|x| x * 3.0).collect();
        let y = alone(Effect::Megaphone, &loud);
        assert!(tone(&y, 3000.0) > 0.1 * tone(&y, 1000.0), "bozulma yok");
        for (time, ms) in [(0, 70), (100, 500)] {
            let mut x = sine(1000.0, 0.02);
            x.resize(48_000, 0.0);
            let y = with(Effect::Megaphone, [80, time, 45], &x);
            let (at, _) = y[2400..]
                .as_chunks::<480>()
                .0
                .iter()
                .map(|b| rms(b))
                .enumerate()
                .fold((0, 0.0), |m, v| if v.1 > m.1 { v } else { m });
            assert!((at * 10 + 50).abs_diff(ms + 10) <= 10, "{ms} ms yerine {}", at * 10 + 50);
        }
    }

    #[test]
    fn mountain_repeats_and_dies_out() {
        let mut x = sine(800.0, 0.05);
        x.resize(5 * 48_000, 0.0);
        let y = with(Effect::Mountain, [100, 50, 50], &x);
        // Geri dönüş süresi yarıda 550 ms'dir.
        let part = |n: usize| rms(&y[n * 26_400..][..7200]);
        assert!(part(1) > 0.01 && part(2) > 0.1 * part(1) && part(2) < part(1));
        assert!(rms(&y[12_000..24_000]) < 0.1 * part(1), "yankı erken geldi");
        assert!(y[216_000..].iter().all(|v| v.abs() < 1e-3));
    }

    #[test]
    fn ghost_lingers() {
        let mut x = sine(800.0, 0.2);
        x.resize(48_000, 0.0);
        let y = alone(Effect::Ghost, &x);
        assert!(rms(&y[24_000..28_800]) > 0.003, "{}", rms(&y[24_000..28_800]));
    }
}

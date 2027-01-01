//! Hazır sesler. Yalnızca sayılardan oluşur.

use crate::dsp::effects::Effect;
use crate::dsp::psola::Pitch;
use crate::lang::t;

/// Yalnızca bir sese özel ayar, yüzde.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Knob {
    /// Türkçesi ve İngilizcesi.
    names: [&'static str; 2],
    pub start: u8,
}

impl Knob {
    pub fn name(&self) -> &'static str {
        t(self.names[0], self.names[1])
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Preset {
    /// Ayar dosyasına yazılan ad; değişmez.
    pub id: &'static str,
    /// Türkçesi ve İngilizcesi.
    names: [&'static str; 2],
    pub pitch: Pitch,
    pub formant: f32,
    pub effect: Effect,
    /// Sırası `Effect` içindeki anlamıyla aynıdır.
    pub knobs: [Knob; 3],
}

impl Preset {
    pub fn name(&self) -> &'static str {
        t(self.names[0], self.names[1])
    }

    pub fn own(&self) -> [u8; 3] {
        self.knobs.map(|k| k.start)
    }
}

type Row = (&'static str, &'static str, u8);

const fn preset(
    id: &'static str,
    names: [&'static str; 2],
    (pitch, formant): (Pitch, f32),
    effect: Effect,
    [a, b, c]: [Row; 3],
) -> Preset {
    const fn knob((tr, en, start): Row) -> Knob {
        Knob { names: [tr, en], start }
    }
    Preset { id, names, pitch, formant, effect, knobs: [knob(a), knob(b), knob(c)] }
}

const fn by(st: f32) -> Pitch {
    Pitch::Shift(st)
}

pub const PRESETS: [Preset; 18] = [
    preset(
        "kendi",
        ["Kendi sesim", "My voice"],
        (by(0.0), 0.0),
        Effect::Own,
        [("Tokluk", "Bass", 0), ("Parlaklık", "Brightness", 0), ("Denge", "Leveling", 0)],
    ),
    preset(
        "kiz",
        ["Kız", "Girl"],
        (Pitch::Around(215.0), 3.0),
        Effect::Girl,
        [("Parlaklık", "Brightness", 50), ("Nefes", "Breath", 25), ("Canlılık", "Liveliness", 35)],
    ),
    preset(
        "cocuk",
        ["Çocuk", "Child"],
        (Pitch::Around(290.0), 4.0),
        Effect::Child,
        [("Parlaklık", "Brightness", 50), ("Genizden", "Nasal", 25), ("Neşe", "Cheer", 50)],
    ),
    preset(
        "kalin",
        ["Kalın", "Deep"],
        (by(-4.0), -2.0),
        Effect::Deep,
        [("Tokluk", "Bass", 40), ("Sıcaklık", "Warmth", 25), ("Çatallık", "Rasp", 10)],
    ),
    preset(
        "ince",
        ["İnce", "High"],
        (by(5.0), 2.5),
        Effect::High,
        [("Parlaklık", "Brightness", 50), ("Nefes", "Breath", 20), ("Canlılık", "Liveliness", 15)],
    ),
    preset(
        "dev",
        ["Dev", "Giant"],
        (by(-9.0), -5.0),
        Effect::Giant,
        [("Gümbürtü", "Rumble", 45), ("Homurtu", "Grunt", 20), ("Salon", "Hall", 20)],
    ),
    preset(
        "sincap",
        ["Sincap", "Chipmunk"],
        (by(11.0), 6.0),
        Effect::Squirrel,
        [("Parlaklık", "Brightness", 50), ("Cıvıltı", "Chirp", 20), ("Canlılık", "Liveliness", 30)],
    ),
    preset(
        "robot",
        ["Robot", "Robot"],
        (Pitch::Fixed(110.0), 0.0),
        Effect::Robot,
        [("Metal", "Metal", 50), ("Dijital", "Digital", 20), ("Dalgalanma", "Wobble", 25)],
    ),
    preset(
        "telsiz",
        ["Telsiz", "Radio"],
        (by(0.0), 0.0),
        Effect::Radio,
        [("Cızırtı", "Static", 35), ("Bozulma", "Distortion", 45), ("Bip sesi", "End beep", 45)],
    ),
    preset(
        "magara",
        ["Mağara", "Cave"],
        (by(-1.0), 0.0),
        Effect::Cave,
        [("Yankı", "Echo", 50), ("Büyüklük", "Size", 50), ("Damla", "Drips", 30)],
    ),
    preset(
        "canavar",
        ["Canavar", "Monster"],
        (by(-7.0), -3.0),
        Effect::Monster,
        [("Hırıltı", "Growl", 60), ("Bozulma", "Distortion", 40), ("Derinlik", "Depth", 45)],
    ),
    preset(
        "uzayli",
        ["Uzaylı", "Alien"],
        (by(4.0), -3.0),
        Effect::Alien,
        [("Metal", "Metal", 45), ("Dalgalanma", "Wobble", 50), ("Hız", "Speed", 30)],
    ),
    preset(
        "hayalet",
        ["Hayalet", "Ghost"],
        (by(3.0), -1.0),
        Effect::Ghost,
        [("Titreme", "Trembling", 45), ("Yankı", "Echo", 55), ("Fısıltı", "Whisper", 45)],
    ),
    preset(
        "koro",
        ["Koro", "Choir"],
        (by(0.0), 0.0),
        Effect::Choir,
        [("Kalabalık", "Crowd", 60), ("Dağınıklık", "Looseness", 45), ("Salon", "Hall", 35)],
    ),
    preset(
        "sualti",
        ["Su altı", "Underwater"],
        (by(-2.0), 0.0),
        Effect::Underwater,
        [("Derinlik", "Depth", 50), ("Kabarcık", "Bubbles", 50), ("Dalga", "Waves", 40)],
    ),
    preset(
        "megafon",
        ["Megafon", "Megaphone"],
        (by(0.0), 0.0),
        Effect::Megaphone,
        [
            ("Yankılanma", "Echo", 35),
            ("Yankı arası", "Echo gap", 30),
            ("Bozulma", "Distortion", 45),
        ],
    ),
    preset(
        "dag",
        ["Dağ", "Mountain"],
        (by(0.0), 0.0),
        Effect::Mountain,
        [("Yankı", "Echo", 50), ("Yankı arası", "Echo gap", 35), ("Tekrar", "Repeats", 35)],
    ),
    preset(
        "dede",
        ["Dede", "Grandpa"],
        (by(1.0), 1.0),
        Effect::Grandpa,
        [("Titreme", "Trembling", 45), ("Kısıklık", "Hoarseness", 40), ("Zayıflık", "Frailty", 35)],
    ),
];

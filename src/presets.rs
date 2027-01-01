//! Hazır sesler. Yalnızca sayılardan oluşur.

use crate::dsp::effects::Effect;
use crate::dsp::psola::Pitch;
use crate::lang::t;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Preset {
    /// Ayar dosyasına yazılan ad; değişmez.
    pub id: &'static str,
    /// Türkçesi ve İngilizcesi.
    names: [&'static str; 2],
    pub pitch: Pitch,
    pub formant: f32,
    pub effect: Effect,
}

impl Preset {
    pub fn name(&self) -> &'static str {
        t(self.names[0], self.names[1])
    }
}

const fn preset(
    id: &'static str,
    names: [&'static str; 2],
    pitch: Pitch,
    formant: f32,
    effect: Effect,
) -> Preset {
    Preset { id, names, pitch, formant, effect }
}

pub const PRESETS: [Preset; 8] = [
    preset("kendi", ["Kendi sesim", "My voice"], Pitch::Shift(0.0), 0.0, Effect::None),
    preset("kalin", ["Kalın", "Deep"], Pitch::Shift(-4.0), -2.0, Effect::None),
    preset("ince", ["İnce", "High"], Pitch::Shift(5.0), 2.5, Effect::None),
    preset("dev", ["Dev", "Giant"], Pitch::Shift(-9.0), -5.0, Effect::None),
    preset("sincap", ["Sincap", "Chipmunk"], Pitch::Shift(11.0), 6.0, Effect::None),
    preset("robot", ["Robot", "Robot"], Pitch::Fixed(110.0), 0.0, Effect::None),
    preset("telsiz", ["Telsiz", "Radio"], Pitch::Shift(0.0), 0.0, Effect::Radio),
    preset("magara", ["Mağara", "Cave"], Pitch::Shift(-1.0), 0.0, Effect::Cave),
];

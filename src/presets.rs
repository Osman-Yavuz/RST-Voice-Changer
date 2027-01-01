//! Hazır sesler. Yalnızca sayılardan oluşur.

use crate::dsp::effects::Effect;
use crate::dsp::psola::Pitch;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Preset {
    /// Ayar dosyasına yazılan ad; değişmez.
    pub id: &'static str,
    pub name: &'static str,
    pub pitch: Pitch,
    pub formant: f32,
    pub effect: Effect,
}

const fn preset(
    id: &'static str,
    name: &'static str,
    pitch: Pitch,
    formant: f32,
    effect: Effect,
) -> Preset {
    Preset { id, name, pitch, formant, effect }
}

pub const PRESETS: [Preset; 8] = [
    preset("kendi", "Kendi sesim", Pitch::Shift(0.0), 0.0, Effect::None),
    preset("kalin", "Kalın", Pitch::Shift(-4.0), -2.0, Effect::None),
    preset("ince", "İnce", Pitch::Shift(5.0), 2.5, Effect::None),
    preset("dev", "Dev", Pitch::Shift(-9.0), -5.0, Effect::None),
    preset("sincap", "Sincap", Pitch::Shift(11.0), 6.0, Effect::None),
    preset("robot", "Robot", Pitch::Fixed(110.0), 0.0, Effect::None),
    preset("telsiz", "Telsiz", Pitch::Shift(0.0), 0.0, Effect::Radio),
    preset("magara", "Mağara", Pitch::Shift(-1.0), 0.0, Effect::Cave),
];

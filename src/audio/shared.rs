//! Pencere ile ses iş parçacığının ortak değerleri. Yalnızca atomik sayılar:
//! ses iş parçacığı hiçbir zaman beklemez.

use crate::dsp::effects::Effect;
use crate::dsp::engine::Params;
use crate::dsp::psola::Pitch;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Meters {
    /// Son okumadan beri en yüksek değer, 0..1.
    pub input_peak: f32,
    pub output_peak: f32,
    /// Mikrofondan çıkışa; Windows'un verdiği zamanlardan hesaplanır.
    pub latency_ms: f32,
    /// Başlangıçtan beri sesin kaç kez koptuğu.
    pub dropouts: u32,
}

#[derive(Default)]
pub struct Shared {
    /// Bütün ayarlar tek sayıda durur; yarısı eski yarısı yeni okunamaz.
    params: AtomicU64,
    input_peak: AtomicU32,
    output_peak: AtomicU32,
    latency: AtomicU32,
    dropouts: AtomicU32,
    /// Aygıtların kaç kez çağırdığı; durduklarını anlamak için.
    captures: AtomicU32,
    plays: AtomicU32,
}

const ENABLED: u64 = 1;
const DENOISE: u64 = 1 << 1;
const FIXED: u64 = 1 << 2;
const EFFECT: u32 = 3;
const FORMANT: u32 = 16;
const PITCH: u32 = 32;

impl Shared {
    pub fn new(p: Params) -> Self {
        let shared = Shared::default();
        shared.set(p);
        shared
    }

    pub fn set(&self, p: Params) {
        let (fixed, pitch) = match p.pitch {
            Pitch::Shift(v) => (0, v),
            Pitch::Fixed(v) => (FIXED, v),
        };
        let effect = match p.effect {
            Effect::None => 0u64,
            Effect::Radio => 1,
            Effect::Cave => 2,
        };
        // Karakter yüzde bir yarım ses olarak 16 bite sığar.
        let formant = (p.formant * 100.0).round() as i16 as u16;
        let flags = if p.enabled { ENABLED } else { 0 } | if p.denoise { DENOISE } else { 0 };
        let all = (pitch.to_bits() as u64) << PITCH
            | (formant as u64) << FORMANT
            | effect << EFFECT
            | fixed
            | flags;
        self.params.store(all, Relaxed);
    }

    pub fn params(&self) -> Params {
        let all = self.params.load(Relaxed);
        let pitch = f32::from_bits((all >> PITCH) as u32);
        Params {
            enabled: all & ENABLED != 0,
            denoise: all & DENOISE != 0,
            pitch: if all & FIXED != 0 { Pitch::Fixed(pitch) } else { Pitch::Shift(pitch) },
            formant: (all >> FORMANT) as u16 as i16 as f32 / 100.0,
            effect: match all >> EFFECT & 3 {
                1 => Effect::Radio,
                2 => Effect::Cave,
                _ => Effect::None,
            },
        }
    }

    /// Tepe değerlerini sıfırlar; tek bir okuyan olmalıdır.
    pub fn meters(&self) -> Meters {
        Meters {
            input_peak: f32::from_bits(self.input_peak.swap(0, Relaxed)),
            output_peak: f32::from_bits(self.output_peak.swap(0, Relaxed)),
            latency_ms: f32::from_bits(self.latency.load(Relaxed)),
            dropouts: self.dropouts.load(Relaxed),
        }
    }

    /// Mikrofonun ve çıkışın çağrı sayıları.
    pub(super) fn activity(&self) -> (u32, u32) {
        (self.captures.load(Relaxed), self.plays.load(Relaxed))
    }

    pub(super) fn saw_input(&self, peak: f32) {
        self.captures.fetch_add(1, Relaxed);
        raise(&self.input_peak, peak);
    }

    pub(super) fn saw_output(&self, peak: f32) {
        self.plays.fetch_add(1, Relaxed);
        raise(&self.output_peak, peak);
    }

    pub(super) fn measured(&self, latency_ms: f32) {
        self.latency.store(latency_ms.to_bits(), Relaxed);
    }

    pub(super) fn lost(&self, times: u32) {
        self.dropouts.fetch_add(times, Relaxed);
    }
}

/// Artı sayılarda bitlerin sırası değerlerin sırasıyla aynıdır.
fn raise(peak: &AtomicU32, value: f32) {
    if value > 0.0 {
        peak.fetch_max(value.min(1.0).to_bits(), Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::presets::PRESETS;

    #[test]
    fn settings_survive_the_trip() {
        for p in &PRESETS {
            for i in 0..4 {
                let sent = Params { enabled: i & 1 == 0, ..Params::from_preset(p, i & 2 == 0) };
                assert_eq!(Shared::new(sent).params(), sent);
            }
        }
        let odd = Params {
            enabled: true,
            denoise: false,
            pitch: Pitch::Shift(-3.217),
            formant: -4.326,
            effect: Effect::None,
        };
        let back = Shared::new(odd).params();
        assert_eq!(back.pitch, odd.pitch);
        assert!((back.formant - odd.formant).abs() <= 0.0051, "{}", back.formant);
    }

    #[test]
    fn peaks_start_over_after_reading() {
        let s = Shared::default();
        for v in [0.2, 0.7, 0.4, f32::NAN] {
            s.saw_input(v);
        }
        assert_eq!(s.meters().input_peak, 0.7);
        assert_eq!(s.meters().input_peak, 0.0);
    }
}

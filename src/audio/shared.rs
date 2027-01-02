//! Pencere ile ses iş parçacığının ortak değerleri. Yalnızca atomik sayılar:
//! ses iş parçacığı hiçbir zaman beklemez.

use crate::dsp::effects::Effect;
use crate::dsp::engine::Params;
use crate::dsp::microphone::{self, MicTune};
use crate::dsp::psola::Pitch;
use crate::dsp::speaker::{self, SpeakerTune};
use crate::dsp::tune::Tune;
use std::sync::atomic::{AtomicI16, AtomicU32, AtomicU64, Ordering::Relaxed};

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

/// Başlangıçtan beri ölçülen gecikmelerin dağılımı, ms.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Delays {
    /// Yarısı bundan kısaydı.
    pub usual: u32,
    /// Yüzde 95'i bundan kısaydı.
    pub p95: u32,
    pub worst: u32,
}

/// Her milisaniye için kaç blok ölçüldüğü; son göz daha uzunları da sayar.
struct Counts([AtomicU32; 512]);

impl Default for Counts {
    fn default() -> Self {
        Counts(std::array::from_fn(|_| AtomicU32::new(0)))
    }
}

/// Bir sekmenin ayarları. Her düğme kendi başına anlamlıdır ve yumuşayarak değişir; yarısı
/// eski yarısı yeni okunan bir takım duyulmaz.
struct Dials<const K: usize> {
    bands: [AtomicI16; 10],
    knobs: [AtomicI16; K],
}

impl<const K: usize> Dials<K> {
    fn new(t: &Tune<K>) -> Self {
        Dials { bands: t.bands.map(AtomicI16::new), knobs: t.knobs.map(AtomicI16::new) }
    }

    fn set(&self, t: &Tune<K>) {
        let all = self.bands.iter().chain(&self.knobs).zip(t.bands.iter().chain(&t.knobs));
        all.for_each(|(to, v)| to.store(*v, Relaxed));
    }

    fn get(&self) -> Tune<K> {
        Tune {
            bands: std::array::from_fn(|i| self.bands[i].load(Relaxed)),
            knobs: std::array::from_fn(|i| self.knobs[i].load(Relaxed)),
        }
    }
}

pub struct Shared {
    /// Bütün ayarlar tek sayıda durur; yarısı eski yarısı yeni okunamaz.
    params: AtomicU64,
    microphone: Dials<{ microphone::KNOBS.len() }>,
    input_peak: AtomicU32,
    output_peak: AtomicU32,
    latency: AtomicU32,
    dropouts: AtomicU32,
    /// Aygıtların kaç kez çağırdığı; durduklarını anlamak için.
    captures: AtomicU32,
    plays: AtomicU32,
    listens: AtomicU32,
    delays: Counts,
}

impl Default for Shared {
    fn default() -> Self {
        Shared {
            params: AtomicU64::default(),
            microphone: Dials::new(&microphone::START),
            input_peak: AtomicU32::default(),
            output_peak: AtomicU32::default(),
            latency: AtomicU32::default(),
            dropouts: AtomicU32::default(),
            captures: AtomicU32::default(),
            plays: AtomicU32::default(),
            listens: AtomicU32::default(),
            delays: Counts::default(),
        }
    }
}

// Ayarların 64 bitteki yerleri.
const ENABLED: u64 = 1;
const DENOISE: u64 = 1 << 1;
const KIND: u32 = 2;
const EFFECT: u32 = 4;
const OWN: [u32; 3] = [9, 16, 23];
const FORMANT: u32 = 32;
const PITCH: u32 = 48;

impl Shared {
    pub fn new(p: Params) -> Self {
        let shared = Shared::default();
        shared.set(p);
        shared
    }

    pub fn set(&self, p: Params) {
        // Yarım ses ve Hz, yüzde bir ayrıntıyla 16 bite sığar.
        let (kind, pitch) = match p.pitch {
            Pitch::Shift(v) => (0u64, (v * 100.0).round() as i16 as u16),
            Pitch::Fixed(v) => (1, (v * 100.0).round() as u16),
            Pitch::Around(v) => (2, (v * 100.0).round() as u16),
        };
        let formant = (p.formant * 100.0).round() as i16 as u16;
        let flags = if p.enabled { ENABLED } else { 0 } | if p.denoise { DENOISE } else { 0 };
        let own = p.own.iter().zip(OWN).fold(0, |all, (v, at)| all | (*v.min(&100) as u64) << at);
        let all = (pitch as u64) << PITCH
            | (formant as u64) << FORMANT
            | own
            | (p.effect as u64) << EFFECT
            | kind << KIND
            | flags;
        self.params.store(all, Relaxed);
    }

    pub fn params(&self) -> Params {
        let all = self.params.load(Relaxed);
        let pitch = (all >> PITCH) as u16;
        let hz = pitch as f32 / 100.0;
        Params {
            enabled: all & ENABLED != 0,
            denoise: all & DENOISE != 0,
            pitch: match all >> KIND & 3 {
                0 => Pitch::Shift(pitch as i16 as f32 / 100.0),
                1 => Pitch::Fixed(hz),
                _ => Pitch::Around(hz),
            },
            formant: (all >> FORMANT) as u16 as i16 as f32 / 100.0,
            effect: Effect::ALL[(all >> EFFECT & 31) as usize % Effect::ALL.len()],
            own: OWN.map(|at| (all >> at & 127) as u8),
        }
    }

    pub fn set_microphone(&self, t: &MicTune) {
        self.microphone.set(t);
    }

    pub fn microphone(&self) -> MicTune {
        self.microphone.get()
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

    /// "Kendimi duy" çıkışının çağrı sayısı.
    pub(super) fn listens(&self) -> u32 {
        self.listens.load(Relaxed)
    }

    pub(super) fn saw_monitor(&self) {
        self.listens.fetch_add(1, Relaxed);
    }

    pub(super) fn delayed(&self, ms: f64) {
        // Sayı olmayan değer 0 sayılır.
        let i = (ms as usize).min(self.delays.0.len() - 1);
        self.delays.0[i].fetch_add(1, Relaxed);
    }

    /// Henüz ölçüm yoksa `None`.
    pub fn delays(&self) -> Option<Delays> {
        let counts: Vec<u64> = self.delays.0.iter().map(|n| n.load(Relaxed) as u64).collect();
        let total: u64 = counts.iter().sum();
        let below = |percent: u64| {
            let mut left = (total * percent).div_ceil(100);
            counts.iter().position(|n| {
                left = left.saturating_sub(*n);
                left == 0
            })
        };
        let worst = counts.iter().rposition(|n| *n > 0)? as u32;
        Some(Delays { usual: below(50)? as u32, p95: below(95)? as u32, worst })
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

/// Hoparlör yolunun ortak değerleri.
pub struct SpeakerShared {
    tune: Dials<{ speaker::KNOBS.len() }>,
    /// Windows'un ses tuşlarıyla istenen kazanç, 0..1.
    level: AtomicU32,
    peak: AtomicU32,
    latency: AtomicU32,
    captures: AtomicU32,
    plays: AtomicU32,
}

impl SpeakerShared {
    pub fn new(t: &SpeakerTune) -> Self {
        SpeakerShared {
            tune: Dials::new(t),
            level: AtomicU32::new(1f32.to_bits()),
            peak: AtomicU32::default(),
            latency: AtomicU32::default(),
            captures: AtomicU32::default(),
            plays: AtomicU32::default(),
        }
    }

    pub fn set(&self, t: &SpeakerTune) {
        self.tune.set(t);
    }

    pub(super) fn tune(&self) -> SpeakerTune {
        self.tune.get()
    }

    pub(super) fn set_level(&self, gain: f32) {
        self.level.store(gain.to_bits(), Relaxed);
    }

    pub(super) fn level(&self) -> f32 {
        f32::from_bits(self.level.load(Relaxed))
    }

    /// Çıkan sesin son okumadan beri en yüksek değeri ve eklenen gecikme, ms.
    pub fn meters(&self) -> (f32, f32) {
        let peak = f32::from_bits(self.peak.swap(0, Relaxed));
        (peak, f32::from_bits(self.latency.load(Relaxed)))
    }

    /// Yakalamanın ve çıkışın çağrı sayıları.
    pub(super) fn activity(&self) -> (u32, u32) {
        (self.captures.load(Relaxed), self.plays.load(Relaxed))
    }

    pub(super) fn captured(&self) {
        self.captures.fetch_add(1, Relaxed);
    }

    pub(super) fn played(&self, peak: f32) {
        self.plays.fetch_add(1, Relaxed);
        raise(&self.peak, peak);
    }

    pub(super) fn measured(&self, latency_ms: f32) {
        self.latency.store(latency_ms.to_bits(), Relaxed);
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
            pitch: Pitch::Around(217.38),
            formant: -4.326,
            effect: Effect::Grandpa,
            own: [0, 100, 37],
        };
        let back = Shared::new(odd).params();
        assert_eq!((back.pitch, back.effect, back.own), (odd.pitch, odd.effect, odd.own));
        assert!((back.formant - odd.formant).abs() <= 0.0051, "{}", back.formant);
    }

    #[test]
    fn the_delay_spread_is_counted() {
        let s = Shared::default();
        assert_eq!(s.delays(), None);
        for i in 0..100 {
            s.delayed(if i < 90 { 80.4 } else { 120.0 });
        }
        s.delayed(9000.0);
        s.delayed(f64::NAN);
        let spread = s.delays().unwrap();
        assert_eq!((spread.usual, spread.p95), (80, 120));
        assert_eq!(spread.worst, 511);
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

//! Mikrofon ve hoparlör sekmelerinin ayarları: on bantlı ekolayzır ve düğmeler. Hepsi tam
//! sayıdır; böylece dosyaya kısa yazılır, ses iş parçacığına kilitsiz geçer.

use super::biquad::Biquad;
use std::collections::BTreeMap;

/// Bantların ortası, Hz. İlk ve son bant rafı yükseltir, ötekiler yalnızca çevresini.
pub const BANDS: [u32; 10] = [31, 62, 125, 250, 500, 1000, 2000, 4000, 8000, 16_000];
/// Bir bandın en çok değişimi, dB.
pub const REACH: i16 = 12;

/// Bir düğmenin dosyadaki adı, sınırları ve ilk değeri.
pub struct Knob {
    pub id: &'static str,
    pub low: i16,
    pub high: i16,
    pub start: i16,
}

/// Sıfırda hiçbir şey yapmayan düğme.
pub const fn knob(id: &'static str, low: i16, high: i16) -> Knob {
    Knob { id, low, high, start: 0 }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tune<const K: usize> {
    /// dB.
    pub bands: [i16; 10],
    pub knobs: [i16; K],
}

impl<const K: usize> Tune<K> {
    pub const fn start(about: &[Knob; K]) -> Self {
        let mut knobs = [0; K];
        let mut i = 0;
        while i < K {
            knobs[i] = about[i].start;
            i += 1;
        }
        Tune { bands: [0; 10], knobs }
    }

    /// Dosyadan gelene güvenilmez: bilinmeyen ad atlanır, değerler sınırına çekilir.
    pub fn read(about: &[Knob; K], bands: &[i16], knobs: &BTreeMap<String, i16>) -> Self {
        let mut tune = Self::start(about);
        for (mine, v) in tune.bands.iter_mut().zip(bands) {
            *mine = (*v).clamp(-REACH, REACH);
        }
        for (mine, k) in tune.knobs.iter_mut().zip(about) {
            if let Some(v) = knobs.get(k.id) {
                *mine = (*v).clamp(k.low, k.high);
            }
        }
        tune
    }

    /// Yalnızca ilk değerinden ayrılan düğmeler.
    pub fn changed(&self, about: &[Knob; K]) -> BTreeMap<String, i16> {
        let all = self.knobs.iter().zip(about).filter(|(v, k)| **v != k.start);
        all.map(|(v, k)| (k.id.to_owned(), *v)).collect()
    }
}

/// Ekolayzırın bir bandı.
pub(super) fn band(i: usize, db: f64) -> Biquad {
    match i {
        0 => Biquad::bass(44.0, db),
        9 => Biquad::treble(11_300.0, db),
        _ => Biquad::peak(BANDS[i] as f64, 1.3, db),
    }
}

/// Bütün bantların `hz` frekansında birlikte yaptığı değişim, dB. Ekrandaki eğri budur.
pub fn curve(bands: &[i16; 10], hz: f32) -> f32 {
    let all = bands.iter().enumerate();
    all.map(|(i, db)| band(i, *db as f64).db_at(hz as f64)).sum::<f64>() as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    const ABOUT: [Knob; 2] = [knob("a", 0, 100), Knob { id: "b", low: -5, high: 5, start: 2 }];

    #[test]
    fn a_file_cannot_push_a_setting_out_of_range() {
        let knobs = [("a", 999), ("b", -999), ("yok", 7)].map(|(k, v)| (k.to_owned(), v));
        let t = Tune::read(&ABOUT, &[99, -99, 3], &knobs.into());
        assert_eq!((t.knobs, &t.bands[..4]), ([100, -5], &[12, -12, 3, 0][..]));
        assert_eq!(Tune::read(&ABOUT, &[0; 50], &BTreeMap::new()), Tune::start(&ABOUT));
    }

    #[test]
    fn only_changes_are_written_and_they_come_back() {
        let mut t = Tune::start(&ABOUT);
        assert!(t.changed(&ABOUT).is_empty());
        t.knobs[1] = 0;
        let saved = t.changed(&ABOUT);
        assert_eq!(saved.len(), 1);
        assert_eq!(Tune::read(&ABOUT, &t.bands, &saved), t);
    }

    #[test]
    fn the_curve_passes_near_each_band() {
        assert!(BANDS.iter().all(|hz| curve(&[0; 10], *hz as f32).abs() < 1e-6));
        for (i, hz) in BANDS.iter().enumerate() {
            let mut bands = [0; 10];
            bands[i] = 12;
            let top = curve(&bands, *hz as f32);
            assert!((8.5..12.5).contains(&top), "{hz} Hz: {top}");
        }
    }
}

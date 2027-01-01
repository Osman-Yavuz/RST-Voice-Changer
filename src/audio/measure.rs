//! Gerçek gecikmeyi ölçer: mikrofonu ve kablonun çıkan ucunu birlikte dinler, aynı sesin
//! ikisine ne kadar arayla ulaştığını bulur. Kayıt yalnızca bellekte durur.

use super::devices::{Problem, Setup, list, pick};
use super::stream::record;
use crate::dsp::SAMPLE_RATE;
use std::ops::RangeInclusive;
use std::time::Duration;

/// Aranan en uzun gecikme: 400 ms.
const LONGEST: usize = 19_200;

/// `processed` içindeki sesin `direct`'e göre kaç örnek (48 kHz) geciktiği. İkisi aynı
/// sese benzemiyorsa `None`.
pub fn delay_between(direct: &[f32], processed: &[f32]) -> Option<usize> {
    // Önce sekizde bir ayrıntıyla bütün gecikmelere, sonra en iyisinin çevresine bakılır.
    const COARSE: usize = 8;
    let n = direct.len().min(processed.len());
    let (direct, processed) = (centred(&direct[..n]), centred(&processed[..n]));
    let thin = |x: &[f32]| -> Vec<f32> {
        x.as_chunks::<COARSE>().0.iter().map(|c| c.iter().sum()).collect()
    };
    let (d, p) = (thin(&direct), thin(&processed));
    let near = best(&d, &p, 0..=(LONGEST / COARSE).min(d.len() / 2))?.0 * COARSE;
    let (delay, likeness) =
        best(&direct, &processed, near.saturating_sub(COARSE)..=(near + COARSE).min(n / 2))?;
    (likeness > 0.5).then_some(delay)
}

fn centred(x: &[f32]) -> Vec<f32> {
    let mean = x.iter().sum::<f32>() / x.len().max(1) as f32;
    x.iter().map(|v| v - mean).collect()
}

/// En benzer gecikme ve benzerliği, en çok 1.
fn best(a: &[f32], b: &[f32], delays: RangeInclusive<usize>) -> Option<(usize, f32)> {
    let dot = |x: &[f32], y: &[f32]| x.iter().zip(y).map(|(x, y)| x * y).sum::<f32>();
    delays
        .map(|delay| {
            let (a, b) = (&a[..a.len() - delay], &b[delay..]);
            (delay, dot(a, b) / (dot(a, a) * dot(b, b)).sqrt().max(1e-9))
        })
        .max_by(|x, y| x.1.total_cmp(&y.1))
}

/// Mikrofondan kablonun çıkan ucuna geçen süre, milisaniye: Discord'un sesi ne kadar geç
/// aldığı. `time` boyunca bekler. Ses değiştirme kapalı olmalıdır, yoksa iki ses birbirine
/// benzemez; o zaman ve hiç konuşulmadığında `None`. Açıkken de gecikme aynıdır.
pub fn cable_delay(setup: &Setup, time: Duration) -> Result<Option<f32>, Problem> {
    let all = list()?;
    let (microphone, _) = pick(&all, setup)?;
    let cable = all.iter().find(|d| d.input && d.cable).ok_or(Problem::NoCable)?;
    let [direct, processed] = record([microphone, cable], time)?;

    let ends = |r: &Recording| Some((r.stamps.first()?.1, r.stamps.last()?.1));
    let (Some(a), Some(b)) = (ends(&direct), ends(&processed)) else { return Ok(None) };
    let (from, to) = (a.0.max(b.0), a.1.min(b.1));
    let len = to.saturating_sub(from) as f64 * SAMPLE_RATE as f64 / 1e9;
    let (direct, processed) =
        (direct.on_clock(from, len as usize), processed.on_clock(from, len as usize));
    Ok(delay_between(&direct, &processed).map(|n| n as f32 * 1e3 / SAMPLE_RATE as f32))
}

/// Bir aygıttan kaydedilen ses.
pub(super) struct Recording {
    pub rate: f64,
    pub samples: Vec<f32>,
    /// Paketlerin ilk örneğinin sırası ve alındığı an, nanosaniye.
    pub stamps: Vec<(u64, u64)>,
}

impl Recording {
    /// `from` anından başlayan `len` örneği 48 kHz'de verir. Zamanlar Windows'un ortak
    /// saatinden geldiği için aygıtların saat farkı sonuca karışmaz.
    fn on_clock(&self, from: u64, len: usize) -> Vec<f32> {
        let mut stamps = self.stamps.iter().copied().peekable();
        let mut stamp = (0, u64::MAX);
        (0..len)
            .map(|i| {
                let now = from as f64 + i as f64 * 1e9 / SAMPLE_RATE as f64;
                while let Some(next) = stamps.next_if(|s| s.1 as f64 <= now) {
                    stamp = next;
                }
                // İlk paketten önce yer eksi çıkar: sessizlik.
                let at = stamp.0 as f64 + (now - stamp.1 as f64) * self.rate / 1e9;
                let x = |k: usize| self.samples.get(k).copied().unwrap_or(0.0);
                let (k, part) = (at.max(0.0) as usize, at.fract() as f32);
                if at < 0.0 { 0.0 } else { x(k) + (x(k + 1) - x(k)) * part }
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn noise(seed: u32, len: usize) -> Vec<f32> {
        let mut x = seed;
        let mut next = || {
            x ^= x << 13;
            x ^= x >> 17;
            x ^= x << 5;
            x as f32 / u32::MAX as f32 - 0.5
        };
        (0..len).map(|_| next()).collect()
    }

    #[test]
    fn finds_the_delay() {
        let voice = noise(1, 48_000);
        let hiss = noise(2, 48_000);
        for delay in [0, 1_237, 2_400, 9_600] {
            let late: Vec<f32> = (0..48_000)
                .map(|i| if i < delay { 0.0 } else { voice[i - delay] * 0.6 } + hiss[i] * 0.2)
                .collect();
            let found = delay_between(&voice, &late).expect("bulunamadı");
            assert!(found.abs_diff(delay) <= 48, "{delay} yerine {found}");
        }
        assert_eq!(delay_between(&voice, &hiss), None);
        assert_eq!(delay_between(&voice, &[0.0; 48_000]), None);
        assert_eq!(delay_between(&[], &[]), None);
    }

    #[test]
    fn two_clocks_become_one() {
        // Aynı 300 Hz ses, biri 48 kHz biri %0,1 hızlı saatli 192 kHz aygıttan.
        let sound = |ns: f64| (ns * 300.0 * std::f64::consts::TAU / 1e9).sin() as f32;
        let record = |rate: f64, real: f64, start: u64| {
            let n = rate as u64 / 100;
            let at = |i: u64| start as f64 + i as f64 * 1e9 / real;
            Recording {
                rate,
                samples: (0..n * 300).map(|i| sound(at(i))).collect(),
                stamps: (0..300).map(|p| (p * n, at(p * n) as u64)).collect(),
            }
        };
        let a = record(48_000.0, 48_000.0, 5_000_000).on_clock(20_000_000, 96_000);
        let b = record(192_000.0, 192_192.0, 9_000_000).on_clock(20_000_000, 96_000);
        for i in 0..96_000 {
            let real = sound(2e7 + i as f64 * 1e9 / 48_000.0);
            assert!((a[i] - real).abs() < 0.02 && (b[i] - real).abs() < 0.02, "{i}");
        }
    }
}

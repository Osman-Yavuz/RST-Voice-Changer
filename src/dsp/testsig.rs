//! Testlerin kullandığı yapay sesler ve ölçümler.

use super::SAMPLE_RATE;
use std::f32::consts::{PI, TAU};

const SR: f32 = SAMPLE_RATE as f32;

/// Ses telleri yerine darbe dizisi, ağız boşluğu yerine tek rezonans. Tepe 0,5.
pub fn voice(f0: f32, formant: f32, secs: f32) -> Vec<f32> {
    glide(f0, f0, formant, secs)
}

/// Perdesi `from` değerinden `to` değerine kayan ses.
pub fn glide(from: f32, to: f32, formant: f32, secs: f32) -> Vec<f32> {
    let n = (secs * SR) as usize;
    let mut pulses = vec![0.0f32; n + 1];
    let mut phase = 0.0f32;
    for i in 0..n {
        let step = (from + (to - from) * i as f32 / n as f32) / SR;
        phase += step;
        if phase >= 1.0 {
            phase -= 1.0;
            // Darbe iki örnek arasına düşer; payı ikisine bölünür.
            let late = phase / step;
            pulses[i] += late;
            pulses[i + 1] += 1.0 - late;
        }
    }
    let r = (-PI * 120.0 / SR).exp();
    let (a1, a2) = (2.0 * r * (TAU * formant / SR).cos(), -r * r);
    let (mut y1, mut y2) = (0.0, 0.0);
    let mut out: Vec<f32> = pulses[..n]
        .iter()
        .map(|x| {
            let y = x + a1 * y1 + a2 * y2;
            (y2, y1) = (y1, y);
            y
        })
        .collect();
    let peak = out.iter().fold(0.0f32, |m, x| m.max(x.abs()));
    out.iter_mut().for_each(|x| *x *= 0.5 / peak);
    out
}

/// Sabit tohumlu beyaz gürültü. Tepe 0,3.
pub fn noise(secs: f32) -> Vec<f32> {
    let mut s = 0x2545_F491u32;
    (0..(secs * SR) as usize)
        .map(|_| {
            s ^= s << 13;
            s ^= s >> 17;
            s ^= s << 5;
            (s as f32 / u32::MAX as f32 - 0.5) * 0.6
        })
        .collect()
}

pub fn rms(x: &[f32]) -> f32 {
    (x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32).sqrt()
}

/// İki sinyalin benzerliği, -1..1.
pub fn similarity(a: &[f32], b: &[f32]) -> f32 {
    let dot: f32 = a.iter().zip(b).map(|(x, y)| x * y).sum();
    dot / (rms(a) * rms(b) * a.len() as f32 + 1e-12)
}

/// Dilimin ortasındaki perde, 50-2000 Hz. Perde yoksa `None`.
pub fn f0_of(x: &[f32]) -> Option<f32> {
    const WINDOW: usize = 3840;
    const MAX: usize = 960;
    let x = &x[(x.len() - WINDOW - MAX) / 2..][..WINDOW + MAX];
    let r: Vec<f32> = (0..MAX).map(|lag| similarity(&x[..WINDOW], &x[lag..][..WINDOW])).collect();
    let peaks = || (24..MAX - 1).filter(|&i| r[i] > r[i - 1] && r[i] >= r[i + 1]);
    let best = peaks().map(|i| r[i]).fold(0.0, f32::max);
    if best < 0.5 {
        return None;
    }
    let i = peaks().find(|&i| r[i] > 0.95 * best)?;
    let bend = r[i - 1] - 2.0 * r[i] + r[i + 1];
    Some(SR / (i as f32 + 0.5 * (r[i - 1] - r[i + 1]) / bend))
}

/// 300-4000 Hz arasında, harmoniklerden arındırılmış tayfın tepe frekansı.
pub fn formant_of(x: &[f32]) -> f32 {
    const N: usize = 8192;
    let x = &x[(x.len() - N) / 2..][..N];
    let hz = |k: usize| k as f32 * 20.0;
    let power: Vec<f32> = (0..250)
        .map(|k| {
            let w = TAU * hz(k) / SR;
            let (mut re, mut im) = (0.0, 0.0);
            for (i, v) in x.iter().enumerate() {
                let v = v * (0.5 - 0.5 * (TAU * i as f32 / N as f32).cos());
                re += v * (w * i as f32).cos();
                im += v * (w * i as f32).sin();
            }
            re * re + im * im
        })
        .collect();
    let smooth = |k: usize| -> f32 {
        power.iter().enumerate().map(|(j, p)| p * (-((hz(j) - hz(k)) / 150.0).powi(2)).exp()).sum()
    };
    hz((15..=200).max_by(|a, b| smooth(*a).total_cmp(&smooth(*b))).unwrap())
}

/// Ölçüm araçları yanılırsa diğer testlerin sonucu anlamsızdır.
#[test]
fn measurements_agree_with_the_signal() {
    for (f0, formant) in [(75.0, 1000.0), (120.0, 1000.0), (220.0, 1300.0), (440.0, 1100.0)] {
        let x = voice(f0, formant, 0.5);
        let found = f0_of(&x).unwrap();
        assert!((found / f0 - 1.0).abs() < 0.01, "{f0} Hz yerine {found}");
        if f0 < 200.0 {
            let found = formant_of(&x);
            assert!((found / formant - 1.0).abs() < 0.08, "rezonans {formant} yerine {found}");
        }
        assert!((similarity(&x, &x) - 1.0).abs() < 1e-3);
    }
    assert_eq!(f0_of(&noise(0.5)), None);
    assert!((rms(&noise(0.5)) - 0.3 / 3.0f32.sqrt()).abs() < 0.01);
}

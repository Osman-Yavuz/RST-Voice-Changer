//! Mikrofonun hızını motorun 48 kHz'ine çevirir. Hız çok az oynatılabilir: mikrofonla
//! kablonun saatleri aynı hızda gitmez, aradaki fark burada kapanır.

use crate::dsp::{BLOCK, Block, SAMPLE_RATE};
use std::f64::consts::PI;

/// 48 kHz'deki yarı genişlik, örnek cinsinden. Yüksek hızlarda oranla büyür.
const HALF: f64 = 16.0;
/// İki örneğin arası kaç konuma bölünür. Aradakiler doğrusal bulunur.
const PHASES: usize = 64;
/// Duyulan bandın geçirilen payı; kalanı süzgecin eğimi içindir.
const PASS: f64 = 0.92;

#[derive(Clone)]
pub struct Resampler {
    half: usize,
    /// Her satırı bir ara konumun `2 * half` katsayısı.
    table: Box<[f32]>,
    /// Önceki bloktan kalan `2 * half` örnek, ardından yeni giriş.
    buffer: Box<[f32]>,
    /// Sıradaki çıkış örneğinin `buffer` içindeki yeri.
    at: f64,
    ratio: f64,
    speed: f64,
}

impl Resampler {
    pub const MAX_INPUT: usize = 2048;

    /// 8-192 kHz dışındaki hızlar için `None`.
    pub fn new(input_rate: u32) -> Option<Self> {
        if !(8_000..=192_000).contains(&input_rate) {
            return None;
        }
        let ratio = input_rate as f64 / SAMPLE_RATE as f64;
        let half = (HALF * ratio.max(1.0)).ceil() as usize;
        Some(Resampler {
            half,
            table: table(half, PASS * (1.0 / ratio).min(1.0)),
            buffer: vec![0.0; 2 * half + Self::MAX_INPUT].into_boxed_slice(),
            at: half as f64,
            ratio,
            speed: 1.0,
        })
    }

    /// 1'den büyükse girişi daha hızlı tüketir. En çok %0,5 oynar.
    pub fn set_speed(&mut self, speed: f64) {
        self.speed = if speed.is_finite() { speed.clamp(0.995, 1.005) } else { 1.0 };
    }

    fn step(&self) -> f64 {
        self.ratio * self.speed
    }

    /// Sıradaki blok için gereken giriş örneği.
    pub fn needed(&self) -> usize {
        let last = (self.at + (BLOCK - 1) as f64 * self.step()) as usize;
        // Son örneğin `half` ilerisine kadar bakılır; `2 * half` örnek zaten elde.
        (last + 1).saturating_sub(self.half)
    }

    /// Sıradaki çıkış örneğinin, henüz verilmemiş ilk giriş örneğinden ne kadar geride
    /// olduğu; giriş örneği cinsinden.
    pub fn delay(&self) -> f64 {
        2.0 * self.half as f64 - self.at
    }

    /// `input` tam `needed()` örnektir.
    pub fn process(&mut self, input: &[f32], out: &mut Block) {
        debug_assert_eq!(input.len(), self.needed());
        let (width, step) = (2 * self.half, self.step());
        self.buffer[width..][..input.len()].copy_from_slice(input);
        for (i, y) in out.iter_mut().enumerate() {
            let at = self.at + i as f64 * step;
            let whole = at as usize;
            let phase = (at - whole as f64) * PHASES as f64;
            let t = phase.fract() as f32;
            let samples = &self.buffer[whole + 1 - self.half..][..width];
            let rows = &self.table[phase as usize * width..][..2 * width];
            let (low, high) = rows.split_at(width);
            *y = samples
                .iter()
                .zip(low.iter().zip(high))
                .map(|(x, (a, b))| x * (a + (b - a) * t))
                .sum();
        }
        self.at += BLOCK as f64 * step - input.len() as f64;
        self.buffer.copy_within(input.len()..input.len() + width, 0);
    }
}

/// Kaiser pencereli sinc. `cut`, giriş hızının yarısına göre kesim yeridir.
fn table(half: usize, cut: f64) -> Box<[f32]> {
    const BETA: f64 = 8.0;
    let mut table = Vec::with_capacity((PHASES + 1) * 2 * half);
    for phase in 0..=PHASES {
        let row: Vec<f64> = (0..2 * half)
            .map(|i| {
                let t = i as f64 + 1.0 - half as f64 - phase as f64 / PHASES as f64;
                let edge = (1.0 - (t / half as f64).powi(2)).max(0.0);
                let x = PI * cut * t;
                let sinc = if x.abs() < 1e-9 { 1.0 } else { x.sin() / x };
                sinc * bessel(BETA * edge.sqrt())
            })
            .collect();
        let sum: f64 = row.iter().sum();
        table.extend(row.iter().map(|v| (v / sum) as f32));
    }
    table.into_boxed_slice()
}

/// Sıfırıncı derece değiştirilmiş Bessel fonksiyonu; Kaiser penceresi bununla kurulur.
fn bessel(x: f64) -> f64 {
    let mut term = 1.0;
    let mut sum = 1.0;
    for k in 1..40 {
        term *= (x / (2 * k) as f64).powi(2);
        sum += term;
    }
    sum
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sine(hz: f64, rate: u32, secs: f64) -> Vec<f32> {
        let step = 2.0 * PI * hz / rate as f64;
        (0..(secs * rate as f64) as usize).map(|i| (0.5 * (i as f64 * step).sin()) as f32).collect()
    }

    /// Her bloktan önce hız `speed(blok)` olur.
    fn run(rate: u32, x: &[f32], speed: impl Fn(usize) -> f64) -> Vec<f32> {
        let mut r = Resampler::new(rate).unwrap();
        let (mut out, mut from) = (vec![], 0);
        for i in 0.. {
            r.set_speed(speed(i));
            let Some(input) = x.get(from..from + r.needed()) else { break };
            from += input.len();
            let mut block = [0.0; BLOCK];
            r.process(input, &mut block);
            out.extend(block);
        }
        out
    }

    fn db(x: f64) -> f64 {
        20.0 * x.max(1e-12).log10()
    }

    fn rms(x: &[f32]) -> f64 {
        (x.iter().map(|v| (*v as f64).powi(2)).sum::<f64>() / x.len() as f64).sqrt()
    }

    #[test]
    fn keeps_the_tone() {
        for rate in [16_000, 44_100, 48_000, 96_000, 192_000] {
            let y = &run(rate, &sine(1000.0, rate, 0.6), |_| 1.0)[4800..][..19_200];
            // Tam 1 kHz'lik parçayı bul; perde kaydıysa gerisi büyük kalır.
            let wave = |i: usize| (2.0 * PI * i as f64 / 48.0).sin_cos();
            let (mut s, mut c) = (0.0, 0.0);
            for (i, v) in y.iter().enumerate() {
                let w = wave(i);
                s += *v as f64 * w.0 * 2.0 / y.len() as f64;
                c += *v as f64 * w.1 * 2.0 / y.len() as f64;
            }
            let rest: Vec<f32> = y
                .iter()
                .enumerate()
                .map(|(i, v)| (*v as f64 - s * wave(i).0 - c * wave(i).1) as f32)
                .collect();
            let level = db(s.hypot(c) / 0.5);
            let noise = db(rms(&rest) / rms(y));
            assert!(level.abs() < 0.5, "{rate}: seviye {level} dB");
            assert!(noise < -70.0, "{rate}: bozulma {noise} dB");
        }
    }

    #[test]
    fn ultrasound_does_not_fold_back() {
        let x = sine(30_000.0, 192_000, 0.5);
        let y = run(192_000, &x, |_| 1.0);
        assert!(y.len() > 20_000);
        let leak = db(rms(&y[4800..]) / rms(&x));
        assert!(leak < -60.0, "{leak} dB");
    }

    #[test]
    fn speed_changes_do_not_click() {
        let jump = |y: &[f32]| y[4800..].windows(2).fold(0.0f32, |m, w| m.max((w[1] - w[0]).abs()));
        for rate in [44_100, 192_000] {
            let x = sine(1000.0, rate, 1.0);
            let steady = jump(&run(rate, &x, |_| 1.0));
            let moving = jump(&run(rate, &x, |i| if i % 2 == 0 { 0.999 } else { 1.001 }));
            assert!(steady > 0.01 && moving <= 1.05 * steady, "{rate}: {moving} / {steady}");
        }
    }

    #[test]
    fn speed_changes_how_much_is_used() {
        let x = sine(1000.0, 48_000, 10.0);
        let blocks = |speed: f64| run(48_000, &x, |_| speed).len() as f64;
        assert!((blocks(0.995) / blocks(1.005) - 1.01).abs() < 0.002);
        assert_eq!(blocks(7.0), blocks(1.005));
        assert_eq!(blocks(f64::NAN), blocks(1.0));
    }

    #[test]
    fn never_needs_more_than_the_limit() {
        let mut r = Resampler::new(192_000).unwrap();
        r.set_speed(1.005);
        for _ in 0..2000 {
            let n = r.needed();
            assert!((1900..=Resampler::MAX_INPUT).contains(&n), "{n}");
            r.process(&vec![0.0; n], &mut [0.0; BLOCK]);
        }
        for bad in [0, 7_999, 192_001, u32::MAX] {
            assert!(Resampler::new(bad).is_none());
        }
    }
}

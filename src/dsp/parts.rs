//! Efektlerin ortak yapı taşları.

use super::SAMPLE_RATE;
use std::f32::consts::TAU;

const RATE: f32 = SAMPLE_RATE as f32;

/// Sinüs dalgası.
pub struct Wave {
    /// Turun neresinde, 0..1.
    at: f32,
    hz: f32,
}

impl Wave {
    pub fn new(hz: f32) -> Self {
        Wave { at: 0.0, hz }
    }

    pub fn next(&mut self) -> f32 {
        self.bent(1.0)
    }

    /// Hızı `rate` katına çıkarılmış sıradaki değer.
    pub fn bent(&mut self, rate: f32) -> f32 {
        self.at = (self.at + self.hz * rate / RATE).fract();
        (self.at * TAU).sin()
    }
}

/// Beyaz gürültü, -1..1. Her çalışmada aynı sırayı verir.
pub struct Noise(u32);

impl Noise {
    pub fn new() -> Self {
        Noise(0x2545_F491)
    }

    pub fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0 as f32 / u32::MAX as f32 * 2.0 - 1.0
    }
}

/// Sesin o anki yüksekliği: çabuk yükselir, yavaş iner.
pub struct Follow {
    level: f32,
    rise: f32,
    fall: f32,
}

impl Follow {
    pub fn new(rise_ms: f32, fall_ms: f32) -> Self {
        let pace = |ms: f32| 1.0 - (-1000.0 / (ms * RATE)).exp();
        Follow { level: 0.0, rise: pace(rise_ms), fall: pace(fall_ms) }
    }

    pub fn clear(&mut self) {
        self.level = 0.0;
    }

    pub fn step(&mut self, x: f32) -> f32 {
        let x = x.abs();
        self.level += (x - self.level) * if x > self.level { self.rise } else { self.fall };
        self.level = flush(self.level);
        self.level
    }
}

/// Örneklerin arasından da okunabilen gecikme hattı.
pub struct Line {
    past: Box<[f32]>,
    /// Sıradaki yazma yeri.
    at: usize,
}

impl Line {
    /// En çok `ms` kadar geriden okunur.
    pub fn new(ms: f32) -> Self {
        let len = (ms * RATE / 1000.0) as usize + 3;
        Line { past: vec![0.0; len].into_boxed_slice(), at: 0 }
    }

    pub fn clear(&mut self) {
        self.past.fill(0.0);
    }

    pub fn push(&mut self, x: f32) {
        self.past[self.at] = flush(x);
        self.at += 1;
        if self.at == self.past.len() {
            self.at = 0;
        }
    }

    /// Son yazılandan `ms` önceki değer.
    pub fn read(&self, ms: f32) -> f32 {
        let back = (ms * RATE / 1000.0).clamp(0.0, (self.past.len() - 2) as f32);
        let (whole, part) = (back as usize, back.fract());
        let old = |n: usize| {
            let i = self.at + self.past.len() - 1 - n;
            self.past[if i >= self.past.len() { i - self.past.len() } else { i }]
        };
        old(whole) + (old(whole + 1) - old(whole)) * part
    }
}

/// Süresi değişebilen yankı. Yeni süreye kayarak değil karışarak geçer; kaysaydı ses ıslık çalardı.
pub struct Echo {
    pub line: Line,
    now: f32,
    next: f32,
    /// Geçişin neresinde, 0..1.
    way: f32,
}

impl Echo {
    pub fn new(longest_ms: f32) -> Self {
        Echo { line: Line::new(longest_ms), now: 0.0, next: 0.0, way: 1.0 }
    }

    pub fn read(&mut self, ms: f32) -> f32 {
        if self.way >= 1.0 && (ms - self.next).abs() > 0.05 {
            (self.now, self.next, self.way) = (self.next, ms, 0.0);
        }
        if self.way >= 1.0 {
            return self.line.read(self.next);
        }
        let way = self.way;
        self.way += 1000.0 / (40.0 * RATE);
        self.line.read(self.now) * (1.0 - way) + self.line.read(self.next) * way
    }
}

/// Perdeyi bir yukarı bir aşağı oynatır. Sesi ortalama `depth` kadar geciktirir.
pub struct Vibrato {
    line: Line,
    wave: Wave,
    depth: f32,
}

impl Vibrato {
    pub fn new(hz: f32, depth_ms: f32) -> Self {
        Vibrato { line: Line::new(2.0 * depth_ms + 0.2), wave: Wave::new(hz), depth: depth_ms }
    }

    pub fn clear(&mut self) {
        self.line.clear();
    }

    /// `amount` 0..1.
    pub fn step(&mut self, x: f32, amount: f32) -> f32 {
        self.line.push(x);
        self.line.read(self.depth * (1.0 + amount * self.wave.next()) + 0.05)
    }
}

/// Kapalı bir yerin yankısı: birbirini besleyen sekiz gecikme. Her dönüşte tiz sesler daha çok
/// söner; taş ve duvar da öyle yapar.
pub struct Hall {
    lines: [Line; 8],
    lengths: [usize; 8],
    /// Hatların tizi yutan süzgeçleri.
    dull: [f32; 8],
    gains: [f32; 8],
    spread: [Line; 2],
    damp: f32,
}

impl Hall {
    /// Ortak bölensiz boylar (örnek); yoksa yankılar üst üste binip metalik tınlar.
    const LENGTHS: [usize; 8] = [1487, 1693, 1907, 2143, 2371, 2609, 2887, 3163];
    const SPREAD: [usize; 2] = [241, 557];

    /// `damp`, tizin her dönüşte yutulan payı, 0..1.
    pub fn new(decay_secs: f32, damp: f32) -> Self {
        let line = |len: usize| Line::new((len + 1) as f32 * 1000.0 / RATE);
        let mut hall = Hall {
            lines: Self::LENGTHS.map(line),
            lengths: Self::LENGTHS,
            dull: [0.0; 8],
            gains: [0.0; 8],
            spread: Self::SPREAD.map(line),
            damp,
        };
        hall.decay(decay_secs);
        hall
    }

    /// Yankının 60 dB sönmesi için geçen süre.
    pub fn decay(&mut self, secs: f32) {
        self.gains = self.lengths.map(|len| 10f32.powf(-3.0 * len as f32 / (RATE * secs)));
    }

    /// Başka bir yere taşır. `size` 0,1..1: küçük yerde yankılar sıklaşır. `bright`, tizin
    /// sönme süresinin ötekilere oranı.
    pub fn shape(&mut self, size: f32, decay_secs: f32, bright: f32) {
        // Tek sayılar: ortak bölen az olsun.
        self.lengths = Self::LENGTHS.map(|len| (len as f32 * size) as usize | 1);
        self.decay(decay_secs);
        let turn = self.lengths.iter().sum::<usize>() as f32 / (8.0 * RATE);
        // Hattın bir dönüşte 5 kHz'de fazladan yuttuğu pay.
        let keep = 10f32.powf(-3.0 * turn / decay_secs * (1.0 / bright - 1.0)).min(0.9999);
        let (a, b) = (1.0 - keep * keep, 1.0 - keep * keep * 0.7934);
        self.damp = ((b - (b * b - a * a).sqrt()) / a).clamp(0.0, 0.95);
        self.clear();
    }

    /// Uzun yankı ile kısa yankı aynı yükseklikte duyulsun diye girişin çarpılacağı sayı.
    pub fn evenness(&self) -> f32 {
        let kept = self.gains.iter().map(|g| g * g).sum::<f32>() / 8.0;
        (1.0 - kept).sqrt()
    }

    pub fn clear(&mut self) {
        self.lines.iter_mut().chain(&mut self.spread).for_each(Line::clear);
        self.dull = [0.0; 8];
    }

    /// Yalnızca yankıyı verir.
    pub fn step(&mut self, x: f32) -> f32 {
        let out = self.turn(x);
        Self::mix(&out, [1.0, -1.0, 1.0, -1.0, 1.0, -1.0, 1.0, -1.0])
    }

    /// Sol ve sağ kulağa farklı gelen yankı.
    pub fn pair(&mut self, x: f32) -> [f32; 2] {
        let out = self.turn(x);
        [
            Self::mix(&out, [1.0, -1.0, 1.0, -1.0, 1.0, -1.0, 1.0, -1.0]),
            Self::mix(&out, [1.0, 1.0, -1.0, -1.0, 1.0, 1.0, -1.0, -1.0]),
        ]
    }

    fn mix(out: &[f32; 8], signs: [f32; 8]) -> f32 {
        out.iter().zip(signs).map(|(v, s)| v * s).sum::<f32>() * 0.35
    }

    fn turn(&mut self, x: f32) -> [f32; 8] {
        let ms = |len: usize| (len - 1) as f32 * 1000.0 / RATE;
        let mut x = x;
        for (line, len) in self.spread.iter_mut().zip(Self::SPREAD) {
            let old = line.read(ms(len));
            let new = x + 0.6 * old;
            line.push(new);
            x = old - 0.6 * new;
        }
        let mut out = [0.0f32; 8];
        for (i, out) in out.iter_mut().enumerate() {
            let old = self.lines[i].read(ms(self.lengths[i]));
            self.dull[i] = flush(old + (self.dull[i] - old) * self.damp);
            *out = self.dull[i] * self.gains[i];
        }
        let sum: f32 = out.iter().sum::<f32>() / 4.0;
        for (line, old) in self.lines.iter_mut().zip(out) {
            line.push(x + old - sum);
        }
        out
    }
}

/// Sönen yankıda kalan aşırı küçük sayılar işlemciyi yavaşlatır.
pub fn flush(x: f32) -> f32 {
    if x.abs() < 1e-15 { 0.0 } else { x }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dsp::testsig::rms;

    #[test]
    fn a_line_returns_what_was_written() {
        let mut line = Line::new(10.0);
        for i in 0..1000 {
            line.push(i as f32);
        }
        assert_eq!(line.read(0.0), 999.0);
        assert!((line.read(5.0) - 759.0).abs() < 0.01, "{}", line.read(5.0));
        assert!((line.read(0.5 / 48.0) - 998.5).abs() < 0.01);
    }

    /// Yankı verilen sürede 60 dB söner, kabarmaz, tizi daha çabuk yutar.
    #[test]
    fn a_hall_fades_in_the_given_time() {
        for secs in [0.7, 2.0, 3.7] {
            let mut hall = Hall::new(secs, 0.3);
            let mut dice = Noise::new();
            let n = (secs * RATE) as usize;
            let y: Vec<f32> = (0..n + 14_400)
                .map(|i| hall.step(if i < 4800 { 0.3 * dice.next() } else { 0.0 }))
                .collect();
            let drop = 20.0 * (rms(&y[4800..9600]) / rms(&y[n + 4800..n + 9600])).log10();
            assert!((55.0..110.0).contains(&drop), "{secs} sn: {drop} dB");
            assert!(y.iter().all(|v| v.abs() < 1.0));
            hall.clear();
            assert_eq!(hall.step(0.0), 0.0);
        }
    }

    #[test]
    fn a_level_rises_quickly_and_falls_slowly() {
        let mut level = Follow::new(5.0, 100.0);
        let up = (0..960).map(|_| level.step(1.0)).last().unwrap();
        let down = (0..960).map(|_| level.step(0.0)).last().unwrap();
        assert!(up > 0.95 && down > 0.7, "{up} {down}");
    }
}

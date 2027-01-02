//! İkinci derece süzgeç (RBJ katsayıları; geçirenler Butterworth).

use super::{BLOCK, SAMPLE_RATE};

pub struct Biquad {
    b: [f64; 3],
    a: [f64; 2],
    z: [f64; 2],
    /// `retune` ile istenen katsayılar ve oraya varmak için kalan örnek.
    goal: ([f64; 3], [f64; 2]),
    left: u32,
}

impl Biquad {
    pub fn lowpass(hz: f64) -> Self {
        let (cos, alpha) = Self::angle(hz);
        Self::with([(1.0 - cos) / 2.0, 1.0 - cos, (1.0 - cos) / 2.0], cos, alpha)
    }

    pub fn highpass(hz: f64) -> Self {
        let (cos, alpha) = Self::angle(hz);
        Self::with([(1.0 + cos) / 2.0, -(1.0 + cos), (1.0 + cos) / 2.0], cos, alpha)
    }

    /// `hz` altını `db` kadar yükseltir.
    pub fn bass(hz: f64, db: f64) -> Self {
        Self::shelf(hz, db, 1.0)
    }

    /// `hz` üstünü `db` kadar yükseltir.
    pub fn treble(hz: f64, db: f64) -> Self {
        Self::shelf(hz, db, -1.0)
    }

    fn shelf(hz: f64, db: f64, side: f64) -> Self {
        let g = 10f64.powf(db / 40.0);
        let (cos, alpha) = Self::angle(hz);
        let (cos, root) = (cos * side, 2.0 * g.sqrt() * alpha);
        let b = [
            g * ((g + 1.0) - (g - 1.0) * cos + root),
            2.0 * g * side * ((g - 1.0) - (g + 1.0) * cos),
            g * ((g + 1.0) - (g - 1.0) * cos - root),
        ];
        let a = [
            (g + 1.0) + (g - 1.0) * cos + root,
            -2.0 * side * ((g - 1.0) + (g + 1.0) * cos),
            (g + 1.0) + (g - 1.0) * cos - root,
        ];
        Self::of(b.map(|v| v / a[0]), [a[1] / a[0], a[2] / a[0]])
    }

    /// `hz` çevresini `db` kadar yükseltir; `q` büyüdükçe daralır.
    pub fn peak(hz: f64, q: f64, db: f64) -> Self {
        let g = 10f64.powf(db / 40.0);
        let w = std::f64::consts::TAU * hz / SAMPLE_RATE as f64;
        let (cos, alpha) = (w.cos(), w.sin() / (2.0 * q));
        let a0 = 1.0 + alpha / g;
        let b = [1.0 + alpha * g, -2.0 * cos, 1.0 - alpha * g];
        let a = [-2.0 * cos / a0, (1.0 - alpha / g) / a0];
        Self::of(b.map(|v| v / a0), a)
    }

    /// Yalnızca `hz` çevresini siler; `q` büyüdükçe daralır.
    pub fn notch(hz: f64, q: f64) -> Self {
        let w = std::f64::consts::TAU * hz / SAMPLE_RATE as f64;
        let (cos, alpha) = (w.cos(), w.sin() / (2.0 * q));
        Self::with([1.0, -2.0 * cos, 1.0], cos, alpha)
    }

    /// İstenen ayarın `hz` frekansındaki kazancı, dB.
    pub fn db_at(&self, hz: f64) -> f64 {
        let w = std::f64::consts::TAU * hz / SAMPLE_RATE as f64;
        let size = |c: [f64; 3]| {
            let re = c[0] + c[1] * w.cos() + c[2] * (2.0 * w).cos();
            let im = c[1] * w.sin() + c[2] * (2.0 * w).sin();
            re * re + im * im
        };
        let (b, [a1, a2]) = self.goal;
        10.0 * (size(b) / size([1.0, a1, a2])).log10()
    }

    /// Süzgeci çalışırken değiştirir. Katsayılar bir blok boyunca kayar; ani değişim çıtlar.
    /// İki kararlı süzgecin arası da kararlıdır.
    pub fn retune(&mut self, to: Biquad) {
        (self.goal, self.left) = (to.goal, BLOCK as u32);
    }

    /// İçindeki sesi siler, bekleyen ayarı hemen uygular.
    pub fn clear(&mut self) {
        ((self.b, self.a), self.left) = (self.goal, 0);
        self.z = [0.0; 2];
    }

    fn angle(hz: f64) -> (f64, f64) {
        let w = std::f64::consts::TAU * hz / SAMPLE_RATE as f64;
        (w.cos(), w.sin() * std::f64::consts::FRAC_1_SQRT_2)
    }

    fn with(b: [f64; 3], cos: f64, alpha: f64) -> Self {
        let a0 = 1.0 + alpha;
        Self::of(b.map(|v| v / a0), [-2.0 * cos / a0, (1.0 - alpha) / a0])
    }

    fn of(b: [f64; 3], a: [f64; 2]) -> Self {
        Biquad { b, a, z: [0.0; 2], goal: (b, a), left: 0 }
    }

    pub fn step(&mut self, x: f32) -> f32 {
        if self.left > 0 {
            let part = 1.0 / self.left as f64;
            let slide = |now: &mut f64, goal: f64| *now += (goal - *now) * part;
            self.b.iter_mut().zip(self.goal.0).for_each(|(v, goal)| slide(v, goal));
            self.a.iter_mut().zip(self.goal.1).for_each(|(v, goal)| slide(v, goal));
            self.left -= 1;
        }
        let x = x as f64;
        let y = self.b[0] * x + self.z[0];
        self.z[0] = flush(self.b[1] * x - self.a[0] * y + self.z[1]);
        self.z[1] = flush(self.b[2] * x - self.a[1] * y);
        y as f32
    }
}

/// Sönen bir süzgeçte kalan aşırı küçük sayılar işlemciyi yavaşlatır.
fn flush(v: f64) -> f64 {
    if v.abs() < 1e-20 { 0.0 } else { v }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dsp::testsig::rms;

    /// Süzgecin `hz` frekansındaki kazancı, dB.
    fn gain(mut f: Biquad, hz: f32) -> f32 {
        let w = hz * std::f32::consts::TAU / SAMPLE_RATE as f32;
        let x: Vec<f32> = (0..48_000).map(|i| (i as f32 * w).sin()).collect();
        let y: Vec<f32> = x.iter().map(|x| f.step(*x)).collect();
        20.0 * (rms(&y[24_000..]) / rms(&x[24_000..])).log10()
    }

    #[test]
    fn shelves_and_peaks_lift_only_their_own_place() {
        let near = |found: f32, wanted: f32| {
            assert!((found - wanted).abs() < 0.5, "{wanted} dB yerine {found}");
        };
        near(gain(Biquad::bass(300.0, 9.0), 40.0), 9.0);
        near(gain(Biquad::bass(300.0, 9.0), 6000.0), 0.0);
        near(gain(Biquad::treble(4000.0, -6.0), 16_000.0), -6.0);
        near(gain(Biquad::treble(4000.0, -6.0), 200.0), 0.0);
        near(gain(Biquad::peak(1000.0, 1.0, 8.0), 1000.0), 8.0);
        near(gain(Biquad::peak(1000.0, 1.0, 8.0), 50.0), 0.0);
    }
}

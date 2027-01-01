//! İkinci derece süzgeç (RBJ katsayıları, Butterworth).

use super::SAMPLE_RATE;

pub struct Biquad {
    b: [f64; 3],
    a: [f64; 2],
    z: [f64; 2],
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

    fn angle(hz: f64) -> (f64, f64) {
        let w = std::f64::consts::TAU * hz / SAMPLE_RATE as f64;
        (w.cos(), w.sin() * std::f64::consts::FRAC_1_SQRT_2)
    }

    fn with(b: [f64; 3], cos: f64, alpha: f64) -> Self {
        let a0 = 1.0 + alpha;
        Biquad { b: b.map(|v| v / a0), a: [-2.0 * cos / a0, (1.0 - alpha) / a0], z: [0.0; 2] }
    }

    pub fn step(&mut self, x: f32) -> f32 {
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

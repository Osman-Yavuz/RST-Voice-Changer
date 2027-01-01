//! Simge: seçili sesin renginde bir yüz. Ses gitmiyorken uyur.

/// `size` x `size` noktalık RGBA resim.
pub fn rgba(size: u32, back: [u8; 3], ink: [u8; 3], awake: bool) -> Vec<u8> {
    let drawn = |x: f32, y: f32| {
        let far = x.hypot(y);
        if far > 0.97 {
            return None;
        }
        let side = x.abs() - 0.34;
        let line = if awake {
            side.hypot(y + 0.24) < 0.15 || (y > 0.1 && x.hypot(y - 0.1) < 0.48)
        } else {
            (side.abs() < 0.19 && (y + 0.14).abs() < 0.07)
                || (x.abs() < 0.24 && (y - 0.36).abs() < 0.07)
        };
        Some(if line || far > 0.86 { ink } else { back })
    };
    const N: u32 = 4;
    let mut out = Vec::with_capacity((size * size * 4) as usize);
    for py in 0..size {
        for px in 0..size {
            let (mut sum, mut hits) = ([0u32; 3], 0u32);
            for i in 0..N * N {
                let at = |p: u32, part: u32| {
                    (p as f32 + (part as f32 + 0.5) / N as f32) / size as f32 * 2.0 - 1.0
                };
                if let Some(c) = drawn(at(px, i % N), at(py, i / N)) {
                    hits += 1;
                    (0..3).for_each(|j| sum[j] += c[j] as u32);
                }
            }
            sum.iter().for_each(|v| out.push((v / hits.max(1)) as u8));
            out.push((hits * 255 / (N * N)) as u8);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sleeping_face_looks_different() {
        let (a, b) = ([200, 100, 50], [20, 20, 30]);
        let awake = rgba(32, a, b, true);
        assert_eq!(awake.len(), 32 * 32 * 4);
        assert_eq!(awake[3], 0, "köşe saydam olmalı");
        assert_ne!(awake, rgba(32, a, b, false));
    }
}

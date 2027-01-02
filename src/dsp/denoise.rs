//! Gürültü azaltma. Açık da kapalı da olsa sesi tam bir blok geciktirir.
//! Yalnızca `Engine` çağırır; giriş -1..1 aralığında ve sonlu olmalıdır.

use super::{BLOCK, Block, fade};
use nnnoiseless::DenoiseState;

/// Kütüphane 16 bitlik sayı aralığında çalışır.
const SCALE: f32 = 32768.0;

pub struct Denoise {
    state: Box<DenoiseState<'static>>,
    previous: Block,
    /// Temiz sesin payı, 0..1.
    now: f32,
    wanted: f32,
}

impl Denoise {
    pub const LATENCY: usize = BLOCK;

    pub fn new() -> Self {
        let mut state = DenoiseState::new();
        // Kütüphane ilk karede bellek ayırır; bunu şimdi yapsın.
        state.process_frame(&mut [0.0; BLOCK], &[0.0; BLOCK]);
        Denoise { state, previous: [0.0; BLOCK], now: 0.0, wanted: 0.0 }
    }

    /// 0 kapalı, 1 tam.
    pub fn set(&mut self, amount: f32) {
        self.wanted = amount;
    }

    pub fn process(&mut self, block: &mut Block) {
        // Kapalıyken de çalışır: açıldığında ortamın gürültüsünü tanıyor olur.
        let scaled = block.map(|x| x * SCALE);
        let mut clean = [0.0; BLOCK];
        self.state.process_frame(&mut clean, &scaled);
        let original = std::mem::replace(&mut self.previous, *block);
        let clean = clean.map(|x| x / SCALE);
        let mixed = |part: f32| -> Block {
            std::array::from_fn(|i| original[i] * (1.0 - part) + clean[i] * part)
        };
        *block = if self.now == self.wanted {
            mixed(self.now)
        } else {
            fade(&mixed(self.now), &mixed(self.wanted))
        };
        self.now = self.wanted;
    }
}

impl Default for Denoise {
    fn default() -> Self {
        Self::new()
    }
}

//! Gürültü azaltma. Açık da kapalı da olsa sesi tam bir blok geciktirir.
//! Yalnızca `Engine` çağırır; giriş -1..1 aralığında ve sonlu olmalıdır.

use super::{BLOCK, Block, fade};
use nnnoiseless::DenoiseState;

/// Kütüphane 16 bitlik sayı aralığında çalışır.
const SCALE: f32 = 32768.0;

pub struct Denoise {
    state: Box<DenoiseState<'static>>,
    previous: Block,
    on: bool,
    wanted: bool,
}

impl Denoise {
    pub const LATENCY: usize = BLOCK;

    pub fn new() -> Self {
        let mut state = DenoiseState::new();
        // Kütüphane ilk karede bellek ayırır; bunu şimdi yapsın.
        state.process_frame(&mut [0.0; BLOCK], &[0.0; BLOCK]);
        Denoise { state, previous: [0.0; BLOCK], on: false, wanted: false }
    }

    pub fn set(&mut self, on: bool) {
        self.wanted = on;
    }

    pub fn process(&mut self, block: &mut Block) {
        // Kapalıyken de çalışır: açıldığında ortamın gürültüsünü tanıyor olur.
        let scaled = block.map(|x| x * SCALE);
        let mut clean = [0.0; BLOCK];
        self.state.process_frame(&mut clean, &scaled);
        let original = std::mem::replace(&mut self.previous, *block);
        let clean = clean.map(|x| x / SCALE);
        *block = match (self.on, self.wanted) {
            (false, false) => original,
            (true, true) => clean,
            (false, true) => fade(&original, &clean),
            (true, false) => fade(&clean, &original),
        };
        self.on = self.wanted;
    }
}

impl Default for Denoise {
    fn default() -> Self {
        Self::new()
    }
}

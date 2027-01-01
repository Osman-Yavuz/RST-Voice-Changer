//! Ses işleme. İşletim sistemini bilmez; tamamı dosyayla denenebilir.
//! Her parça `process` ile bloğu yerinde değiştirir ve o sırada bellek ayırmaz.

mod biquad;
pub mod effects;
pub mod limiter;
pub mod pitch;
pub mod psola;
#[cfg(test)]
mod testsig;

pub const SAMPLE_RATE: u32 = 48_000;
/// 10 ms. Gürültü azaltma kütüphanesinin kare boyu da budur.
pub const BLOCK: usize = 480;
pub type Block = [f32; BLOCK];

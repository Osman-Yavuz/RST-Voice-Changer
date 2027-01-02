//! Ses işleme. İşletim sistemini bilmez; tamamı dosyayla denenebilir.
//! Her parça `process` ile bloğu yerinde değiştirir ve o sırada bellek ayırmaz.
#![forbid(unsafe_code)]

mod biquad;
mod denoise;
pub mod effects;
pub mod engine;
mod limiter;
pub mod microphone;
mod parts;
pub mod psola;
pub mod speaker;
#[cfg(test)]
mod testsig;
mod tools;
mod tracker;
pub mod tune;

pub const SAMPLE_RATE: u32 = 48_000;
/// 10 ms. Gürültü azaltma kütüphanesinin kare boyu da budur.
pub const BLOCK: usize = 480;
pub type Block = [f32; BLOCK];

/// Blok boyunca `from` sesinden `to` sesine geçer; ani geçiş çıtlar.
fn fade(from: &Block, to: &Block) -> Block {
    std::array::from_fn(|i| {
        let t = (i + 1) as f32 / BLOCK as f32;
        from[i] * (1.0 - t) + to[i] * t
    })
}

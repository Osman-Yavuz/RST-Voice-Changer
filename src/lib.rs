// `unsafe` yalnızca `win.rs` ve `update.rs` içinde, Windows çağrıları için açıktır.
#![deny(unsafe_code)]

pub mod audio;
pub mod config;
pub mod dsp;
mod icon;
pub mod presets;
pub mod ui;
mod update;
pub mod win;

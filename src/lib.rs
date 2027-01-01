// `unsafe` yalnızca `win.rs` ve `update.rs` içinde, Windows çağrıları için açıktır.
#![deny(unsafe_code)]

pub mod audio;
pub mod config;
pub mod dsp;
pub mod hotkey;
mod icon;
pub mod lang;
pub mod presets;
mod signal;
pub mod ui;
mod update;
pub mod win;

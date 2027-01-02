// `unsafe` yalnızca `win.rs`, `endpoint.rs` ve `update.rs` içinde, Windows çağrıları için açıktır.
#![deny(unsafe_code)]

pub mod audio;
pub mod config;
pub mod dsp;
mod endpoint;
pub mod hotkey;
mod icon;
pub mod lang;
pub mod presets;
mod signal;
pub mod ui;
mod update;
pub mod win;

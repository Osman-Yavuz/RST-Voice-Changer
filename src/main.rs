#![windows_subsystem = "windows"]
#![forbid(unsafe_code)]

use rst_voice_changer::config::{self, Config};
use rst_voice_changer::{lang, ui, win};
use std::path::PathBuf;
use std::process::ExitCode;

fn main() -> ExitCode {
    if !win::harden_dll_search() {
        return ExitCode::FAILURE;
    }
    if !win::claim_single_instance() {
        win::ask_running_copy_to_show();
        return ExitCode::SUCCESS;
    }
    let read_only = win::run_as_admin();
    let exe = std::env::current_exe().unwrap_or_default();
    let appdata = std::env::var_os("APPDATA").map(PathBuf::from);
    let path = config::location(exe.parent().unwrap_or(&exe), appdata.as_deref());
    let (config, error) = Config::load(&path);
    lang::set(config.language.unwrap_or_else(win::language));
    let error = error.is_some();
    if error && !read_only {
        config::set_aside(&path);
    }
    // Windows açılınca böyle başlar: pencere açılmaz, simge saatin yanında durur.
    let hidden = std::env::args().skip(1).any(|a| a == "--gizli");
    match ui::run(ui::Start { config, path, error, hidden, read_only }) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            let text = lang::t(
                "Pencere açılamadı. Ekran kartı sürücünü güncelle ve yeniden dene.",
                "The window could not be opened. Update your graphics driver and try again.",
            );
            win::message(&format!("{text}\n\n{e}"));
            ExitCode::FAILURE
        }
    }
}

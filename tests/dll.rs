//! Programın yanına konan DLL'ler yüklenmez.
//!
//! Sahte dosyalar zararsızdır: programın ilk çalışmada yüklediği her Windows DLL'inin kopyası.
//! Sonra hangi klasörden yüklendiklerine bakılır. Mikrofon hiç açılmaz. Pencereyle birlikte
//! denemek için: `RST_PENCERE=1 cargo test --test dll`

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

const SETTINGS: &str = "microphone = \"denemede olmayan aygıt\"\nmuted = true\nwelcome = false\n\
                        check_updates = false\nmute_key = \"\"\neffect_key = \"\"\n";

/// Programı açar, yüklediği dosyaları okur, kapatır.
fn loaded(exe: &Path) -> Vec<PathBuf> {
    let window = std::env::var_os("RST_PENCERE").is_some();
    let mut program = Command::new(exe).args((!window).then_some("--gizli")).spawn().unwrap();
    std::thread::sleep(Duration::from_secs(3));
    let alive = program.try_wait().unwrap().is_none();
    let ask = format!("(Get-Process -Id {}).Modules.FileName", program.id());
    let out = Command::new("powershell").args(["-NoProfile", "-Command", &ask]).output().unwrap();
    let _ = program.kill();
    program.wait().unwrap();
    assert!(alive, "program hemen kapandı; açık bir kopyası varsa önce onu kapat");
    String::from_utf8_lossy(&out.stdout).lines().map(PathBuf::from).collect()
}

#[test]
fn dlls_next_to_the_program_are_ignored() {
    let dir = std::env::temp_dir().join(format!("rst-voice-dll-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let exe = dir.join("deneme.exe");
    std::fs::copy(env!("CARGO_BIN_EXE_RST-Voice-Changer"), &exe).unwrap();
    std::fs::write(dir.join("rst-voice-changer.toml"), SETTINGS).unwrap();

    let is_dll = |p: &PathBuf| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("dll"));
    let mut planted = 0;
    for dll in loaded(&exe).iter().filter(|p| is_dll(p)) {
        planted += std::fs::copy(dll, dir.join(dll.file_name().unwrap())).is_ok() as u32;
    }
    let folder = dir.file_name().unwrap().to_string_lossy().to_lowercase();
    let mut bad = loaded(&exe);
    bad.retain(|p| is_dll(p) && p.to_string_lossy().to_lowercase().contains(&folder));
    println!("{planted} sahte DLL denendi");
    let _ = std::fs::remove_dir_all(&dir);
    assert!(planted > 20, "yalnızca {planted} deneme dosyası kopyalandı");
    assert!(bad.is_empty(), "program klasöründen yüklendi: {bad:?}");
}

//! Kurulum programını gerçekten çalıştırır: kurar, günceller, kaldırır.
//!
//! Kullanıcı hesabına kurulum yaptığı için yalnızca açıkça istenince çalışır. Program zaten
//! kuruluysa hiçbir şeye dokunmadan durur, önceden var olan ayarlara yazmaz:
//!   RST_KURULUM=<kurulum.exe> RST_ESKI_KURULUM=<0.0.9 kurulumu> cargo test --test kurulum -- --ignored
//!
//! Görev adları o anki duruma bağlıdır: kısayol ya da kayıt yoksa "_yok" ile biten geçerlidir.
//! Sessiz kurulum pencere açmaz ve VB-CABLE'ı kurmaz; o adım elle denenir.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus};
use std::time::{Duration, Instant};

const RUN: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
const UNINSTALL: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\{7C1E0C55-3B0E-4C0B-9C4C-5E0B5D7B2A96}_is1";
const SETTINGS: &str = "microphone = \"denemede olmayan aygıt\"\nmuted = true\nwelcome = false\n\
                        check_updates = false\nmute_key = \"\"\neffect_key = \"\"\n";

fn value(key: &str, name: &str) -> Option<String> {
    let out = Command::new("reg").args(["query", key, "/v", name]).output().unwrap();
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    text.split_once("REG_SZ").map(|(_, v)| v.trim().to_string())
}

fn folder(name: &str) -> PathBuf {
    let ask = format!(
        "[Console]::OutputEncoding=[Text.Encoding]::UTF8;[Environment]::GetFolderPath('{name}')"
    );
    let out = Command::new("powershell").args(["-NoProfile", "-Command", &ask]).output().unwrap();
    PathBuf::from(String::from_utf8(out.stdout).unwrap().trim())
}

fn install(setup: &Path, tasks: &str) -> ExitStatus {
    Command::new(setup)
        .args(["/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART", "/LANG=en"])
        .arg(format!("/TASKS={tasks}"))
        .status()
        .unwrap()
}

fn wait(what: &str, f: impl Fn() -> bool) {
    let start = Instant::now();
    while !f() {
        assert!(start.elapsed() < Duration::from_secs(20), "beklenen olmadı: {what}");
        std::thread::sleep(Duration::from_millis(100));
    }
}

#[test]
#[ignore = "kullanıcı hesabına gerçekten kurar"]
fn installs_updates_and_uninstalls() {
    let file = |name| PathBuf::from(std::env::var_os(name).unwrap_or_else(|| panic!("{name} yok")));
    let (new, old) = (file("RST_KURULUM"), file("RST_ESKI_KURULUM"));
    let app = folder("LocalApplicationData").join(r"Programs\RST-Voice-Changer");
    let data = folder("ApplicationData").join("RST-Voice-Changer");
    let desktop = folder("DesktopDirectory").join("RST Voice Changer.lnk");
    let menu = folder("Programs").join("RST Voice Changer.lnk");
    for p in [&app, &desktop, &menu] {
        assert!(!p.exists(), "{} zaten var; bu bilgisayarda denenmez", p.display());
    }
    assert!(value(RUN, "RST-Voice-Changer").is_none(), "başlangıç kaydı zaten var");

    let toml = data.join("rst-voice-changer.toml");
    // Önceden ayar varsa kimse ona dokunmamalı; kurulum da, bu test de.
    let users = fs::read(&toml).ok();
    assert!(users.is_some() || !data.exists(), "ayar klasörü dosyasız duruyor");

    // Tarayıcının indirdiği gibi yan yana dursunlar.
    let dir = std::env::temp_dir().join(format!("rst-voice-kurulum-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let setup = dir.join("RST-Voice-Changer-Kurulum-x64 (1).exe");
    let old_setup = dir.join("RST-Voice-Changer-Kurulum-x64.exe");
    let stranger = dir.join("RST-Voice-Changer-Kurulum-x64 yedek.exe");
    fs::copy(&new, &setup).unwrap();
    fs::copy(&old, &old_setup).unwrap();
    fs::copy(&old, &stranger).unwrap();

    // İlk kurulum: eski sürüm, iki kısayol ve başlangıç kaydıyla.
    assert!(install(&old_setup, "masaustu,menu,acilis_yok").success());
    let exe = app.join("RST-Voice-Changer.exe");
    assert!(exe.exists() && app.join("LICENSE").exists());
    assert!(app.join("THIRD-PARTY-LICENSES.md").exists());
    assert!(desktop.exists() && menu.exists());
    assert_eq!(value(UNINSTALL, "DisplayVersion").as_deref(), Some("0.0.9"));
    let command = value(RUN, "RST-Voice-Changer").unwrap();
    assert_eq!(command.to_lowercase(), format!("\"{}\" --gizli", exe.display()).to_lowercase());
    match &users {
        Some(before) => assert_eq!(&fs::read(&toml).unwrap(), before),
        None => assert_eq!(fs::read_to_string(&toml).unwrap().trim(), "language = \"en\""),
    }

    // Program açıkken üstüne kurulmaz. Ayarı ayrı klasörden okur, mikrofonu açmaz.
    let other = dir.join("RST-Voice-Changer");
    fs::create_dir_all(&other).unwrap();
    fs::write(other.join("rst-voice-changer.toml"), SETTINGS).unwrap();
    let mut program = Command::new(&exe).arg("--gizli").env("APPDATA", &dir).spawn().unwrap();
    std::thread::sleep(Duration::from_secs(3));
    let alive = program.try_wait().unwrap().is_none();
    let refused = !install(&setup, "menu").success();
    let _ = program.kill();
    program.wait().unwrap();
    assert!(alive, "kurulan program çalışmadı");
    assert!(refused, "açık programın üstüne kuruldu");
    assert_eq!(value(UNINSTALL, "DisplayVersion").as_deref(), Some("0.0.9"));

    // Güncelleme: ayar korunur, işareti kaldırılanlar silinir, yalnızca eski kurulum silinir.
    if users.is_none() {
        fs::write(&toml, "language = \"tr\"\n").unwrap();
    }
    let settings = fs::read(&toml).unwrap();
    assert!(install(&setup, "menu,eskiler").success());
    assert_ne!(value(UNINSTALL, "DisplayVersion").as_deref(), Some("0.0.9"));
    assert!(!desktop.exists() && menu.exists());
    assert!(value(RUN, "RST-Voice-Changer").is_none());
    assert_eq!(fs::read(&toml).unwrap(), settings);
    assert!(!old_setup.exists() && setup.exists() && stranger.exists());

    // Kaldırma: program, kısayol ve başlangıç kaydı gider; ayarlar sorulmadan silinmez.
    assert!(install(&setup, "masaustu_yok,menu,acilis_yok").success());
    assert!(desktop.exists());
    assert!(value(RUN, "RST-Voice-Changer").is_some());
    let remover = app.join("unins000.exe");
    let quiet = ["/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART"];
    assert!(Command::new(&remover).args(quiet).status().unwrap().success());
    wait("program klasörü silinmedi", || !app.exists());
    assert!(!desktop.exists() && !menu.exists());
    assert!(value(RUN, "RST-Voice-Changer").is_none());
    assert!(value(UNINSTALL, "DisplayVersion").is_none());
    assert_eq!(fs::read(&toml).unwrap(), settings, "ayarlar sorulmadan silindi");

    if users.is_none() {
        fs::remove_dir_all(&data).unwrap();
    }
    let _ = fs::remove_dir_all(&dir);
}

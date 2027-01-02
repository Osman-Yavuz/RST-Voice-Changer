//! Ayar dosyası. Sınırlı boyutta okunur, yarıda kesilse de bozulmadan yazılır.

use crate::hotkey::Hotkey;
use crate::lang::Lang;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::collections::BTreeMap;
use std::fs;
use std::io::{ErrorKind, Read, Write};
use std::os::windows::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use windows_sys::Win32::Storage::FileSystem::FILE_FLAG_OPEN_REPARSE_POINT;

pub const FILE: &str = "rst-voice-changer.toml";
const FOLDER: &str = "RST-Voice-Changer";

/// Bir sesin sürgüleri, yarım ses. Hedef perdesi olan seslerde (robot, kız) perde ona göredir.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Tune {
    pub pitch: f32,
    pub formant: f32,
    /// Sese özel ayarlar, yüzde. Yoksa hazır sesinki; 0.1 sürümlerinin dosyasında yoktur.
    pub own: Option<[u8; 3]>,
}

/// Mikrofon ya da hoparlör sekmesinin ayarları. Değerleri `dsp::tune` denetler.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Sound {
    /// Ekolayzır, dB; düzse boştur.
    pub bands: Vec<i16>,
    /// Yalnızca değiştirilmiş düğmeler.
    pub knobs: BTreeMap<String, i16>,
}

/// "Kendimi duy" burada yoktur: her açılışta kapalı başlar, hoparlörde ses çınlamasın.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    /// Yoksa Windows'un dili.
    pub language: Option<Lang>,
    /// Seçili sesin `Preset::id` adı.
    pub voice: String,
    pub effect: bool,
    pub denoise: bool,
    pub microphone: Option<String>,
    pub output: Option<String>,
    /// Susturup kapatan, açtığında da susturulmuş bulur.
    pub muted: bool,
    pub close_to_tray: bool,
    /// Açılışta GitHub'a yeni sürüm sorulsun mu?
    pub check_updates: bool,
    /// Pencere kapanınca program da kapanacaksa önce sorulsun mu?
    pub warn_close: bool,
    /// Dosyada boş metin, kısayol yok demektir.
    #[serde(with = "shortcut")]
    pub mute_key: Option<Hotkey>,
    #[serde(with = "shortcut")]
    pub effect_key: Option<Hotkey>,
    /// Kısayola basılınca kısa bir ses çalsın mı?
    pub key_sound: bool,
    /// Pencere ilk açıldığında melodi çalsın mı?
    pub welcome: bool,
    /// İlk açılış yardımı görüldü mü?
    pub helped: bool,
    /// Hoparlör ayarları çalışsın mı? Windows'un ses çıkışını değiştirir, kapalı gelir.
    pub speaker: bool,
    pub speaker_output: Option<String>,
    pub speaker_idle: Option<String>,
    pub microphone_sound: Sound,
    pub speaker_sound: Sound,
    /// Yalnızca değiştirilmiş sürgüler.
    pub tunes: BTreeMap<String, Tune>,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            language: None,
            voice: "kendi".into(),
            effect: true,
            denoise: true,
            microphone: None,
            output: None,
            muted: false,
            // Pencereyi kapatan, mikrofonun da kapandığını sanır; açık kalmasını kendisi ister.
            close_to_tray: false,
            check_updates: true,
            warn_close: true,
            // Ctrl+Alt+F8 EasyPeek'indir.
            mute_key: Some(Hotkey::ctrl_alt_f(9)),
            effect_key: Some(Hotkey::ctrl_alt_f(10)),
            key_sound: true,
            welcome: true,
            helped: false,
            speaker: false,
            speaker_output: None,
            speaker_idle: None,
            microphone_sound: Sound::default(),
            speaker_sound: Sound::default(),
            tunes: BTreeMap::new(),
        }
    }
}

/// TOML'da boş değer yoktur; silinmiş kısayol boş metinle yazılır ki varsayılana dönmesin.
mod shortcut {
    use super::*;

    pub fn serialize<S: Serializer>(k: &Option<Hotkey>, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&k.map(String::from).unwrap_or_default())
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Option<Hotkey>, D::Error> {
        let text = String::deserialize(d)?;
        if text.is_empty() {
            return Ok(None);
        }
        Hotkey::try_from(text).map(Some).map_err(serde::de::Error::custom)
    }
}

/// Programın yanında dosya varsa taşınabilir kullanımdır; yoksa %APPDATA%\RST-Voice-Changer.
pub fn location(exe_dir: &Path, appdata: Option<&Path>) -> PathBuf {
    let portable = exe_dir.join(FILE);
    match appdata {
        Some(dir) if !portable.exists() => dir.join(FOLDER).join(FILE),
        _ => portable,
    }
}

impl Config {
    /// Dosya bozuksa varsayılan ayarlar ve bozukluğun nedeni döner.
    pub fn load(path: &Path) -> (Config, Option<String>) {
        let error = match read_small(path) {
            Ok(text) => match toml::from_str(&text) {
                Ok(c) => return (c, None),
                Err(e) => e.message().to_string(),
            },
            Err(e) if e.kind() == ErrorKind::NotFound => return (Self::default(), None),
            Err(e) => e.to_string(),
        };
        (Self::default(), Some(error))
    }

    pub fn save(&self, path: &Path) -> Result<(), String> {
        let text = toml::to_string_pretty(self).map_err(|e| e.to_string())?;
        write_safely(path, &text).map_err(|e| e.to_string())
    }
}

/// Okunamayan dosyayı silmez, `.bozuk` adıyla kenara koyar.
pub fn set_aside(path: &Path) {
    let _ = fs::rename(path, path.with_extension("bozuk.toml"));
}

/// Dosya birkaç yüz bayttır; dev bir dosya belleği doldurmasın.
pub(crate) fn read_small(path: &Path) -> std::io::Result<String> {
    const LIMIT: u64 = 64 * 1024;
    let mut text = String::new();
    if fs::File::open(path)?.take(LIMIT + 1).read_to_string(&mut text)? as u64 > LIMIT {
        return Err(std::io::Error::other("dosya çok büyük"));
    }
    Ok(text)
}

/// Önce yanına yazar, diske işler, sonra yerine koyar. Geçici dosya hep yeni oluşturulur:
/// önceden konmuş bir bağlantı yazıyı başka bir dosyaya yönlendiremez.
pub(crate) fn write_safely(path: &Path, text: &str) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let next = path.with_extension("yeni.toml");
    match fs::remove_file(&next) {
        Err(e) if e.kind() != ErrorKind::NotFound => return Err(e),
        _ => {}
    }
    let mut f = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
        .open(&next)?;
    f.write_all(text.as_bytes())?;
    f.sync_all()?;
    drop(f);
    fs::rename(next, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("rst-voice-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn settings_survive_a_restart() {
        let path = folder("kalici").join("alt").join(FILE);
        let mut c = Config { voice: "dev".into(), muted: true, ..Config::default() };
        c.language = Some(Lang::English);
        c.microphone = Some(r"{0.0.1}.{a\b}".into());
        c.tunes.insert("dev".into(), Tune { pitch: -7.5, formant: 2.0, own: Some([0, 55, 100]) });
        c.save(&path).unwrap();
        c.close_to_tray = true;
        c.microphone_sound.bands = vec![1, -12];
        c.speaker_sound.knobs.insert("bass".into(), 40);
        c.speaker_idle = Some("wasapi:{0.0.0}.{b}".into());
        c.mute_key = None;
        c.effect_key = Some(Hotkey::ctrl_alt_f(1));
        c.save(&path).unwrap();
        assert_eq!(Config::load(&path), (c, None));
        assert_eq!(fs::read_dir(path.parent().unwrap()).unwrap().count(), 1, "geçici dosya kaldı");
    }

    #[test]
    fn a_missing_file_or_field_means_the_default() {
        let path = folder("eksik").join(FILE);
        assert_eq!(Config::load(&path), (Config::default(), None));
        fs::write(&path, "muted = true\nbilinmeyen = 3\n").unwrap();
        assert_eq!(Config::load(&path), (Config { muted: true, ..Config::default() }, None));
    }

    #[test]
    fn a_broken_or_huge_file_is_refused_and_kept_aside() {
        let path = folder("bozuk").join(FILE);
        for text in
            ["voice = belki".to_string(), "#".repeat(1 << 20), "mute_key = \"Ctrl+C\"".into()]
        {
            fs::write(&path, &text).unwrap();
            let (c, error) = Config::load(&path);
            assert_eq!(c, Config::default());
            assert!(error.is_some());
            set_aside(&path);
            assert_eq!(fs::read_to_string(path.with_extension("bozuk.toml")).unwrap(), text);
        }
    }

    /// Rastgele baytlar programı düşüremez.
    #[test]
    fn noise_never_panics() {
        let path = folder("gurultu").join(FILE);
        let good = toml::to_string_pretty(&Config::default()).unwrap().into_bytes();
        let mut seed = 1u32;
        for _ in 0..500 {
            let mut bytes = good.clone();
            for _ in 0..4 {
                seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                let at = (seed >> 8) as usize % bytes.len();
                bytes[at] = (seed >> 24) as u8;
            }
            fs::write(&path, bytes).unwrap();
            let _ = Config::load(&path);
        }
    }

    #[test]
    fn a_planted_link_cannot_redirect_the_write() {
        let dir = folder("baglanti");
        let victim = dir.join("kurban.txt");
        fs::write(&victim, "dokunma").unwrap();
        // Sabit bağlantı yönetici yetkisi istemez; sembolik bağlantıyla aynı tuzak.
        for name in ["rst-voice-changer.yeni.toml", FILE] {
            let _ = fs::remove_file(dir.join(name));
            fs::hard_link(&victim, dir.join(name)).unwrap();
        }
        Config::default().save(&dir.join(FILE)).unwrap();
        assert_eq!(fs::read_to_string(&victim).unwrap(), "dokunma");
    }

    #[test]
    fn a_file_next_to_the_program_makes_it_portable() {
        let (exe, data) = (folder("exe"), folder("veri"));
        assert_eq!(location(&exe, Some(&data)), data.join(FOLDER).join(FILE));
        fs::write(exe.join(FILE), "").unwrap();
        assert_eq!(location(&exe, Some(&data)), exe.join(FILE));
    }
}

//! Hangi mikrofonun ve hangi çıkışın kullanılacağı.

use crate::lang::{say, t};
use cpal::InterfaceType;
use cpal::traits::{DeviceTrait, HostTrait};

#[derive(Clone, Debug, PartialEq)]
pub struct Device {
    /// Windows'un verdiği kalıcı kimlik; ayar dosyasına bu yazılır.
    pub id: String,
    pub name: String,
    /// Mikrofon mu, çıkış mı.
    pub input: bool,
    pub default: bool,
    /// VB-CABLE'ın uçlarından biri mi.
    pub cable: bool,
    /// Monitör ya da dijital çıkış mı.
    pub digital: bool,
}

/// Kullanıcının seçimi. `None`: program kendisi bulur.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Setup {
    pub microphone: Option<String>,
    pub output: Option<String>,
    /// Kendimi duy.
    pub monitor: bool,
    /// Susturulmuş. Mikrofon açılmaz, açıksa kapatılır.
    pub muted: bool,
    /// Hoparlör ayarları çalışırken sesin asıl duyulduğu çıkış; o sırada Windows'un varsayılan
    /// çıkışı boştaki çıkıştır.
    pub ears: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Problem {
    NoMicrophone,
    NoCable,
    MicrophoneMissing,
    OutputMissing,
    /// Windows'un yanıtı.
    MicrophoneBlocked(String),
    UnsupportedFormat,
    /// Açıldı ama ses alıp vermiyor; aygıtın adı.
    Silent(String),
    /// Sistemin verdiği hata.
    Failed(String),
}

impl Problem {
    /// Ne olduğu ve ne yapılacağı.
    pub fn text(&self) -> String {
        match self {
            Problem::NoMicrophone => t(
                "Kullanılabilir mikrofon bulunamadı. Bir mikrofon tak; \
                 VB-CABLE'ın \"CABLE Output\" ucu mikrofon olarak seçilemez.",
                "No usable microphone found. Connect one; VB-CABLE's \"CABLE \
                 Output\" end can't be used as the microphone here.",
            )
            .into(),
            Problem::NoCable => t(
                "VB-CABLE bulunamadı. Değişen sesin Discord'a ve oyunlara \
                 ulaşması için kurulu olmalı; yeni kurduysan bilgisayarı \
                 yeniden başlat.",
                "VB-CABLE was not found. It must be installed for your changed \
                 voice to reach Discord and games. If you just installed it, \
                 restart the computer.",
            )
            .into(),
            Problem::MicrophoneMissing => t(
                "Seçtiğin mikrofon takılı değil. Tak ya da başka bir \
                 mikrofon seç.",
                "The microphone you chose is not connected. Connect it or \
                 choose another one.",
            )
            .into(),
            Problem::OutputMissing => t(
                "Seçtiğin çıkış bulunamadı. Tak ya da başka bir çıkış seç.",
                "The output you chose was not found. Connect it or choose \
                 another one.",
            )
            .into(),
            Problem::MicrophoneBlocked(detail) => say!(
                "Windows mikrofonu açmadı. Ayarlar > Gizlilik ve güvenlik > \
                 Mikrofon bölümünde masaüstü uygulamalarına izin ver. \
                 ({detail})",
                "Windows did not open the microphone. Allow desktop apps \
                 under Settings > Privacy & security > Microphone. \
                 ({detail})"
            ),
            Problem::UnsupportedFormat => t(
                "Bu mikrofonun ses biçimi desteklenmiyor. Windows'un ses \
                 ayarlarından biçimini değiştir ya da başka bir mikrofon seç.",
                "This microphone's audio format is not supported. Change its \
                 format in Windows sound settings or choose another microphone.",
            )
            .into(),
            Problem::Silent(name) => say!(
                "\"{name}\" açıldı ama çalışmıyor, yeniden deneniyor. \
                 Çıkarıp tak ya da başka bir aygıt seç.",
                "\"{name}\" opened but is not working, trying again. Unplug \
                 it and plug it back in, or choose another device."
            ),
            Problem::Failed(detail) => {
                say!(
                    "Ses aygıtı açılamadı, yeniden denenecek. ({detail})",
                    "The audio device could not be opened, it will be tried \
                     again. ({detail})"
                )
            }
        }
    }
}

pub fn list() -> Result<Vec<Device>, Problem> {
    let host = cpal::default_host();
    let id = |d: cpal::Device| d.id().ok();
    let microphone = host.default_input_device().and_then(id);
    let speaker = host.default_output_device().and_then(id);
    let all = host.devices().map_err(|e| Problem::Failed(e.to_string()))?;
    // Okunamayan tek bir aygıt ötekileri gizlemesin.
    Ok(all
        .filter_map(|d| {
            let (id, about) = (d.id().ok()?, d.description().ok()?);
            let input = d.supports_input();
            Some(Device {
                default: Some(&id) == if input { microphone.as_ref() } else { speaker.as_ref() },
                cable: is_cable(about.name(), about.driver().unwrap_or_default()),
                digital: matches!(
                    about.interface_type(),
                    InterfaceType::Hdmi | InterfaceType::DisplayPort | InterfaceType::Spdif
                ),
                name: about.name().into(),
                id: id.to_string(),
                input,
            })
        })
        .collect())
}

/// Mikrofon ve çıkış. Seçilmiş bir aygıt yoksa yerine başkası geçmez: kullanıcı hangi
/// mikrofonun dinlendiğini her zaman bilmelidir.
pub fn pick<'a>(all: &'a [Device], setup: &Setup) -> Result<(&'a Device, &'a Device), Problem> {
    let microphone = match &setup.microphone {
        Some(id) => {
            all.iter().find(|d| d.input && d.id == *id).ok_or(Problem::MicrophoneMissing)?
        }
        None => {
            let mut real = all.iter().filter(|d| d.input && !d.cable);
            let first = real.clone().next();
            real.find(|d| d.default).or(first).ok_or(Problem::NoMicrophone)?
        }
    };
    // Kablonun çıkan ucu dinlenirse ses kendi içinde döner.
    if microphone.cable {
        return Err(Problem::NoMicrophone);
    }
    let output = match &setup.output {
        Some(id) => all.iter().find(|d| !d.input && d.id == *id).ok_or(Problem::OutputMissing)?,
        None => cable(all).ok_or(Problem::NoCable)?,
    };
    Ok((microphone, output))
}

/// Kablonun, sesi verdiğimiz ucu.
pub fn cable(all: &[Device]) -> Option<&Device> {
    let mut ends = all.iter().filter(|d| !d.input && d.cable);
    // Kullanıcı ucun adını değiştirmiş olabilir; on altı kanallı uç başka bir aygıttır.
    let renamed = ends.clone().find(|d| !d.name.starts_with("CABLE In 16"));
    ends.find(|d| d.name.starts_with("CABLE Input")).or(renamed)
}

/// Kablonun öteki ucunun adı: Discord'da mikrofon olarak bu seçilir.
pub fn cable_microphone(all: &[Device]) -> &str {
    let end = all.iter().find(|d| d.input && d.cable);
    end.and_then(|d| d.name.split(" (").next()).unwrap_or("CABLE Output")
}

/// "Kendimi duy" çıkışı. Kabloya gitmez: ses karşı tarafa iki kez ulaşırdı.
pub fn pick_monitor<'a>(all: &'a [Device], setup: &Setup) -> Option<&'a Device> {
    let real = || all.iter().filter(|d| !d.input && !d.cable);
    let ears = real().find(|d| Some(&d.id) == setup.ears.as_ref());
    ears.or_else(|| real().find(|d| d.default)).or_else(|| real().next())
}

/// VB-CABLE'ın aygıt adları "CABLE Input (VB-Audio Virtual Cable)" biçimindedir. Baştaki
/// adı kullanıcı değiştirebilir, sürücünün adını değiştiremez.
fn is_cable(name: &str, driver: &str) -> bool {
    [name, driver].iter().any(|s| s.contains("VB-Audio Virtual Cable"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn device(name: &str, input: bool, default: bool) -> Device {
        Device {
            id: format!("id {name}"),
            name: name.into(),
            input,
            default,
            cable: is_cable(name, ""),
            digital: false,
        }
    }

    const MIC_END: &str = "CABLE Output (VB-Audio Virtual Cable)";
    const OUT_END: &str = "CABLE Input (VB-Audio Virtual Cable)";

    /// VB-CABLE kurulunca Windows onu varsayılan yapabilir; en kötü hâli budur.
    fn computer() -> Vec<Device> {
        vec![
            device("CABLE In 16ch (VB-Audio Virtual Cable)", false, false),
            device(OUT_END, false, true),
            device("Hoparlör (Realtek(R) Audio)", false, false),
            device(MIC_END, true, true),
            device("Mikrofon (Realtek(R) Audio)", true, false),
            device("Microphone (Camo)", true, false),
        ]
    }

    fn names(all: &[Device], setup: &Setup) -> Result<(String, String), Problem> {
        pick(all, setup).map(|(m, o)| (m.name.clone(), o.name.clone()))
    }

    fn with(microphone: Option<&str>, output: Option<&str>) -> Setup {
        let id = |n: &str| format!("id {n}");
        Setup { microphone: microphone.map(id), output: output.map(id), ..Setup::default() }
    }

    #[test]
    fn finds_the_cable_by_itself() {
        let (_, output) = names(&computer(), &Setup::default()).unwrap();
        assert_eq!(output, OUT_END);
        assert!(is_cable("CABLE Input", "VB-Audio Virtual Cable"));
        assert!(!is_cable("CABLE Input", "Başka Üretici"));
        assert!(!is_cable("VoiceMeeter Input", "VB-Audio VoiceMeeter VAIO"));
        assert!(!is_cable("Mikrofon (Realtek(R) Audio)", "Realtek(R) Audio"));
    }

    #[test]
    fn a_renamed_cable_is_still_the_cable() {
        let mut all = computer();
        for d in &mut all {
            d.name = match d.name.as_str() {
                OUT_END => "Yayın (VB-Audio Virtual Cable)".into(),
                MIC_END => "Discord (VB-Audio Virtual Cable)".into(),
                _ => continue,
            };
            d.cable = is_cable(&d.name, "");
        }
        assert!(is_cable("Yayın", "VB-Audio Virtual Cable"));
        let (microphone, output) = names(&all, &Setup::default()).unwrap();
        assert_eq!(microphone, "Mikrofon (Realtek(R) Audio)");
        assert_eq!(output, "Yayın (VB-Audio Virtual Cable)");
        assert_eq!(names(&all, &with(Some(MIC_END), None)), Err(Problem::NoMicrophone));
        assert_eq!(cable_microphone(&all), "Discord");
        assert_eq!(cable_microphone(&computer()), "CABLE Output");
        assert_eq!(cable_microphone(&[]), "CABLE Output");
    }

    #[test]
    fn the_cable_is_never_the_microphone() {
        let mut all = computer();
        let first = Ok(("Mikrofon (Realtek(R) Audio)".into(), OUT_END.into()));
        assert_eq!(names(&all, &Setup::default()), first);
        assert_eq!(names(&all, &with(Some(MIC_END), None)), Err(Problem::NoMicrophone));
        all.retain(|d| !d.input || d.cable);
        assert_eq!(names(&all, &Setup::default()), Err(Problem::NoMicrophone));
    }

    #[test]
    fn the_default_microphone_comes_first() {
        let mut all = computer();
        all.iter_mut().for_each(|d| d.default = d.name.contains("Camo"));
        assert_eq!(names(&all, &Setup::default()).unwrap().0, "Microphone (Camo)");
    }

    #[test]
    fn says_when_the_cable_is_missing() {
        let mut all = computer();
        all.retain(|d| !d.cable);
        assert_eq!(names(&all, &Setup::default()), Err(Problem::NoCable));
        let speaker = "Hoparlör (Realtek(R) Audio)";
        assert_eq!(names(&all, &with(None, Some(speaker))).unwrap().1, speaker);
    }

    #[test]
    fn a_missing_choice_is_not_replaced() {
        let all = computer();
        let missing = |m, o| names(&all, &with(m, o));
        assert_eq!(missing(Some("yok"), None), Err(Problem::MicrophoneMissing));
        assert_eq!(missing(None, Some("yok")), Err(Problem::OutputMissing));
        // Uçlar karışmaz: çıkış mikrofon, mikrofon çıkış olamaz.
        assert_eq!(missing(Some(OUT_END), None), Err(Problem::MicrophoneMissing));
        assert_eq!(missing(None, Some(MIC_END)), Err(Problem::OutputMissing));
    }

    #[test]
    fn monitor_avoids_the_cable() {
        let mut all = computer();
        let mut setup = Setup::default();
        let name = |all: &[Device]| pick_monitor(all, &Setup::default()).map(|d| d.name.clone());
        all.push(device("Kulaklık (USB)", false, false));
        assert_eq!(name(&all).as_deref(), Some("Hoparlör (Realtek(R) Audio)"));
        all.iter_mut().for_each(|d| d.default = d.name.contains("USB"));
        assert_eq!(name(&all).as_deref(), Some("Kulaklık (USB)"));
        // Hoparlör ayarları çalışırken varsayılan çıkış boştakidir; sesin duyulduğu yere gidilir.
        setup.ears = Some("id Hoparlör (Realtek(R) Audio)".into());
        assert!(pick_monitor(&all, &setup).unwrap().name.starts_with("Hoparlör"));
        all.retain(|d| d.input || d.cable);
        assert_eq!(name(&all), None);
    }

    #[test]
    fn monitor_is_off_by_default() {
        assert!(!Setup::default().monitor);
    }

    #[test]
    fn every_problem_says_what_to_do() {
        let says = |p: Problem, part: &str| {
            let text = p.text();
            assert!(text.contains(part), "{p:?}: {text}");
        };
        says(Problem::NoMicrophone, "mikrofon");
        says(Problem::NoCable, "VB-CABLE");
        says(Problem::MicrophoneMissing, "mikrofon");
        says(Problem::OutputMissing, "çıkış");
        says(Problem::UnsupportedFormat, "mikrofon");
        says(Problem::Silent("Kulaklık".into()), "Kulaklık");
        says(Problem::Failed("0x1".into()), "0x1");
        let blocked = Problem::MicrophoneBlocked("0x80070005".into());
        says(blocked.clone(), "Ayarlar > Gizlilik ve güvenlik > Mikrofon");
        says(blocked, "0x80070005");
    }
}

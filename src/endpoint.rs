//! Windows'un ses çıkışları: hangisi varsayılan, sesi ne kadar açık. Hoparlör sekmesi bunları
//! değiştirir; mikrofonlara dokunulmaz.
#![allow(unsafe_code)]

use std::ffi::c_void;
use windows::Win32::Foundation::RPC_E_CHANGED_MODE;
use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::{
    DigitalAudioDisplayDevice, ERole, IMMDevice, IMMDeviceEnumerator, MMDeviceEnumerator,
    PKEY_AudioEndpoint_FormFactor, SPDIF, UnknownDigitalPassthrough, eConsole, eMultimedia,
    eRender,
};
use windows::Win32::System::Com::{
    CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, STGM_READ,
};
use windows::core::{GUID, HRESULT, HSTRING, IUnknown, Interface, PCWSTR};

/// `cpal`, Windows'un verdiği kimliğin başına bunu koyar.
const HOST: &str = "wasapi:";

// Microsoft'un belgelemediği ama Windows 7'den beri değişmeyen arayüz. Varsayılan çıkışı
// seçtiren bütün programlar bunu kullanır; belgelenmiş bir yolu yoktur.
const POLICY: GUID = GUID::from_u128(0x870af99c_171d_4f9e_af0d_e63df40c2bc9);
const POLICY_TABLE: GUID = GUID::from_u128(0xf8679f50_850a_41cf_9c72_430f290290c8);
/// `SetDefaultEndpoint`: `IUnknown`'ın üç ve arayüzün ilk on işlevinden sonra gelir.
const SET_DEFAULT: usize = 13;
type SetDefault = unsafe extern "system" fn(*mut c_void, PCWSTR, ERole) -> HRESULT;

/// Bir çıkışın Windows'taki ses düzeyi, 0..1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Loudness {
    pub level: f32,
    pub muted: bool,
}

impl Loudness {
    pub fn open(level: f32) -> Self {
        Loudness { level, muted: false }
    }
}

/// Oluşturulduğu iş parçacığında kalır.
pub struct Endpoints {
    all: IMMDeviceEnumerator,
}

impl Endpoints {
    pub fn new() -> Option<Self> {
        // GÜVENLİK: girdisi yoktur. Bu iş parçacığı başka türde kurulmuşsa da nesne çalışır.
        unsafe {
            let ready = CoInitializeEx(None, COINIT_MULTITHREADED);
            if ready.is_err() && ready != RPC_E_CHANGED_MODE {
                return None;
            }
            Some(Endpoints { all: CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()? })
        }
    }

    fn get(&self, id: &str) -> Option<IMMDevice> {
        let id = HSTRING::from(id.strip_prefix(HOST)?);
        // GÜVENLİK: metin çağrı boyunca yaşar.
        unsafe { self.all.GetDevice(&id).ok() }
    }

    /// Monitör ya da dijital çıkış mı. `cpal` bunu söylemez: ekran kartının çıkışını da
    /// "dahili" gösterir.
    pub fn digital(&self, id: &str) -> bool {
        let form = || {
            // GÜVENLİK: yalnızca değer okunur; dönen nesneler kendilerini bırakır.
            let value = unsafe {
                let store = self.get(id)?.OpenPropertyStore(STGM_READ).ok()?;
                store.GetValue(&PKEY_AudioEndpoint_FormFactor).ok()?
            };
            u32::try_from(&value).ok()
        };
        let all = [DigitalAudioDisplayDevice, SPDIF, UnknownDigitalPassthrough];
        form().is_some_and(|f| all.iter().any(|d| d.0 as u32 == f))
    }

    /// Windows'un sesleri gönderdiği çıkış.
    pub fn default_output(&self) -> Option<String> {
        // GÜVENLİK: dönen metni Windows ayırır; kopyalandıktan sonra burada bırakılır.
        unsafe {
            let device = self.all.GetDefaultAudioEndpoint(eRender, eConsole).ok()?;
            let id = device.GetId().ok()?;
            let text = id.to_string().ok();
            windows::Win32::System::Com::CoTaskMemFree(Some(id.0 as _));
            Some(format!("{HOST}{}", text?))
        }
    }

    /// Varsayılan çıkışı değiştirir ve değiştiğini doğrular. Görüşmeler için seçilmiş çıkışa
    /// dokunmaz.
    pub fn set_default_output(&self, id: &str) -> bool {
        let Some(raw_id) = id.strip_prefix(HOST).map(HSTRING::from) else { return false };
        for role in [eConsole, eMultimedia] {
            if set_default(&raw_id, role).is_none() {
                return false;
            }
        }
        self.default_output().as_deref() == Some(id)
    }

    fn volume(&self, id: &str) -> Option<IAudioEndpointVolume> {
        // GÜVENLİK: dönen nesne kendi sayacını taşır.
        unsafe { self.get(id)?.Activate(CLSCTX_ALL, None).ok() }
    }

    pub fn loudness(&self, id: &str) -> Option<Loudness> {
        let volume = self.volume(id)?;
        // GÜVENLİK: yalnızca değer okunur.
        unsafe {
            let level = volume.GetMasterVolumeLevelScalar().ok()?;
            Some(Loudness { level, muted: volume.GetMute().ok()?.as_bool() })
        }
    }

    pub fn set_loudness(&self, id: &str, to: Loudness) -> bool {
        let Some(volume) = self.volume(id) else { return false };
        // GÜVENLİK: olay kimliği verilmeyebilir.
        unsafe {
            volume.SetMasterVolumeLevelScalar(to.level.clamp(0.0, 1.0), std::ptr::null()).is_ok()
                && volume.SetMute(to.muted, std::ptr::null()).is_ok()
        }
    }

    /// Bu çıkıştan yakalanan sese uygulanacak kazanç. Ses tuşları artık bu çıkışı kısar; düzeyi
    /// Windows uyguluyorsa yakalanan ses zaten kısılmıştır, aygıt uyguluyorsa kısılmamıştır.
    /// Sessiz ise iki durumda da yakalanan sesi etkilemez (ölçüldü).
    pub fn missing_gain(&self, id: &str) -> Option<f32> {
        const IN_DEVICE: u32 = 1;
        // GÜVENLİK: yalnızca değer okunur.
        unsafe {
            let volume = self.volume(id)?;
            if volume.GetMute().ok()?.as_bool() {
                return Some(0.0);
            }
            if volume.QueryHardwareSupport().ok()? & IN_DEVICE == 0 {
                return Some(1.0);
            }
            if volume.GetMasterVolumeLevelScalar().ok()? == 0.0 {
                return Some(0.0);
            }
            Some(10f32.powf(volume.GetMasterVolumeLevel().ok()? / 20.0).clamp(0.0, 1.0))
        }
    }
}

fn set_default(id: &HSTRING, role: ERole) -> Option<()> {
    // GÜVENLİK: arayüz kimliğiyle istenir; Windows onu tanımıyorsa `query` hata döndürür ve
    // tabloya hiç bakılmaz. Nesne işlev bitene kadar yaşar, sayacı `held` bırakır.
    unsafe {
        let policy: IUnknown = CoCreateInstance(&POLICY, None, CLSCTX_ALL).ok()?;
        let mut raw: *mut c_void = std::ptr::null_mut();
        policy.query(&POLICY_TABLE, &mut raw).ok().ok()?;
        let held = IUnknown::from_raw(raw);
        let table = *(raw as *const *const *const c_void);
        let call: SetDefault = std::mem::transmute(*table.add(SET_DEFAULT));
        let done = call(held.as_raw(), PCWSTR(id.as_ptr()), role);
        done.ok().ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Ses aygıtı olmayan bir bilgisayarda da (GitHub) geçmelidir.
    #[test]
    fn reading_changes_nothing() {
        let Some(all) = Endpoints::new() else { return };
        let Some(id) = all.default_output() else { return };
        assert!(id.starts_with(HOST));
        let level = all.loudness(&id).expect("düzey okunamadı");
        assert!((0.0..=1.0).contains(&level.level));
        assert!((0.0..=1.0).contains(&all.missing_gain(&id).expect("kazanç okunamadı")));
        assert_eq!(all.default_output(), Some(id));
    }

    #[test]
    fn an_unknown_output_is_refused() {
        let Some(all) = Endpoints::new() else { return };
        let before = all.default_output();
        assert!(!all.set_default_output("wasapi:{yok}"));
        assert!(!all.set_default_output("yok"));
        assert_eq!(all.loudness("wasapi:{yok}"), None);
        assert_eq!(all.default_output(), before);
    }
}

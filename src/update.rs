//! Yeni sürüm var mı? Programın tek ağ bağlantısı bu dosyadadır. GitHub'a yalnızca son sürüm
//! sorulur; hiçbir şey indirilmez ve çalıştırılmaz. Cevaptan yalnızca sürüm numarası okunur.
#![allow(unsafe_code)]

use crate::win::wide;
use std::ptr::{null, null_mut};
use windows_sys::Win32::Networking::WinHttp::*;

const HOST: &str = "github.com";
const LATEST: &str = "/Osman-Yavuz/RST-Voice-Changer/releases/latest";
const TAG: &str = "https://github.com/Osman-Yavuz/RST-Voice-Changer/releases/tag/v";
/// GitHub, yayımlanmış sürüm yokken buraya yönlendirir.
const EMPTY: &str = "https://github.com/Osman-Yavuz/RST-Voice-Changer/releases";
/// Kullanıcının tarayıcısında açılan sayfa; adres cevaptan alınmaz.
pub const PAGE: &str = "https://github.com/Osman-Yavuz/RST-Voice-Changer/releases/latest";
const TIMEOUT_MS: i32 = 10_000;

pub type Version = [u32; 3];

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Answer {
    Newer(Version),
    Current,
    /// GitHub'da henüz yayımlanmış sürüm yok.
    NoRelease,
    /// Ağ yok ya da cevap anlaşılmadı.
    Failed,
}

/// Saniyeler sürebilir; arayüzün dışında bir iş parçacığında çağrılmalı.
pub fn check() -> Answer {
    redirect_of_latest().map_or(Answer::Failed, |to| read(&to, env!("CARGO_PKG_VERSION")))
}

/// Beklenen adrese birebir uymayan her şey yok sayılır.
fn read(location: &str, mine: &str) -> Answer {
    if location == EMPTY {
        return Answer::NoRelease;
    }
    match (location.strip_prefix(TAG).and_then(version), version(mine)) {
        (Some(latest), Some(mine)) if latest > mine => Answer::Newer(latest),
        (Some(_), Some(_)) => Answer::Current,
        _ => Answer::Failed,
    }
}

/// Yalnızca `1.2.3` biçimi; başka hiçbir karakter kabul edilmez.
fn version(text: &str) -> Option<Version> {
    let part =
        |s: &str| s.bytes().all(|b| b.is_ascii_digit()).then(|| s.parse::<u32>().ok()).flatten();
    let parts: Option<Vec<u32>> = text.split('.').map(part).collect();
    parts?.try_into().ok()
}

/// İşi bitince kapanan WinHTTP tutamacı.
struct Net(*mut core::ffi::c_void);

impl Net {
    fn new(h: *mut core::ffi::c_void) -> Option<Self> {
        (!h.is_null()).then_some(Net(h))
    }
}

impl Drop for Net {
    fn drop(&mut self) {
        // GÜVENLİK: tutamaç boş değildir ve yalnızca burada, bir kez kapatılır.
        unsafe { WinHttpCloseHandle(self.0) };
    }
}

/// Yönlendirme izlenmez, yalnızca adresi okunur. Çerez, hesap ya da bu bilgisayara ait bir
/// bilgi gönderilmez. Sertifikayı Windows doğrular.
fn redirect_of_latest() -> Option<String> {
    let (agent, host) = (wide("RST-Voice-Changer"), wide(HOST));
    let (verb, path) = (wide("HEAD"), wide(LATEST));
    // GÜVENLİK: bütün metinler sıfırla biter ve çağrılardan uzun yaşar. Tutamaçlar `Net`
    // içinde, kullanan çağrılar bitene kadar açıktır. Tamponun boyu bayt olarak verilir.
    unsafe {
        let session = Net::new(WinHttpOpen(
            agent.as_ptr(),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            null(),
            null(),
            0,
        ))?;
        WinHttpSetTimeouts(session.0, TIMEOUT_MS, TIMEOUT_MS, TIMEOUT_MS, TIMEOUT_MS);
        let connection =
            Net::new(WinHttpConnect(session.0, host.as_ptr(), INTERNET_DEFAULT_HTTPS_PORT, 0))?;
        let request = Net::new(WinHttpOpenRequest(
            connection.0,
            verb.as_ptr(),
            path.as_ptr(),
            null(),
            null(),
            null(),
            WINHTTP_FLAG_SECURE,
        ))?;
        let off = WINHTTP_DISABLE_REDIRECTS | WINHTTP_DISABLE_COOKIES;
        let ok = WinHttpSetOption(
            request.0,
            WINHTTP_OPTION_DISABLE_FEATURE,
            &off as *const u32 as _,
            size_of::<u32>() as u32,
        ) != 0
            && WinHttpSendRequest(request.0, null(), 0, null(), 0, 0, 0) != 0
            && WinHttpReceiveResponse(request.0, null_mut()) != 0;
        // Daha uzun bir adres beklenen biçimde olamaz; sığmazsa çağrı başarısız olur.
        let mut buf = [0u16; 256];
        let mut bytes = size_of_val(&buf) as u32;
        let read = ok
            && WinHttpQueryHeaders(
                request.0,
                WINHTTP_QUERY_LOCATION,
                null(),
                buf.as_mut_ptr() as _,
                &mut bytes,
                null_mut(),
            ) != 0;
        read.then(|| String::from_utf16_lossy(&buf[..(bytes as usize / 2).min(buf.len())]))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_higher_version_is_news() {
        for (tail, mine, answer) in [
            ("0.1.10", "0.1.9", Answer::Newer([0, 1, 10])),
            ("1.0.0", "0.9.9", Answer::Newer([1, 0, 0])),
            ("0.1.2", "0.1.2", Answer::Current),
            ("0.1.1", "0.1.2", Answer::Current),
        ] {
            assert_eq!(read(&format!("{TAG}{tail}"), mine), answer);
        }
        assert_eq!(read(EMPTY, "0.1.0"), Answer::NoRelease);
    }

    #[test]
    fn anything_unexpected_is_ignored() {
        for tail in ["", "9.2", "9.2.3.4", "9.2.3-beta", "9.2.x", "+9.2.3", " 9.2.3", "9..3"] {
            assert_eq!(read(&format!("{TAG}{tail}"), "0.1.0"), Answer::Failed, "{tail}");
        }
        for url in [
            "",
            "https://github.com/login",
            "http://github.com/Osman-Yavuz/RST-Voice-Changer/releases/tag/v9.9.9",
            "https://github.com.ornek.com/Osman-Yavuz/RST-Voice-Changer/releases/tag/v9.9.9",
            "https://github.com/baskasi/RST-Voice-Changer/releases/tag/v9.9.9",
        ] {
            assert_eq!(read(url, "0.1.0"), Answer::Failed, "{url}");
        }
    }

    #[test]
    fn this_program_has_a_readable_version() {
        assert!(version(env!("CARGO_PKG_VERSION")).is_some());
    }

    /// Ağ ister, bu yüzden elle çalıştırılır: `cargo test github -- --ignored`
    #[test]
    #[ignore = "GitHub'a bağlanır"]
    fn github_answers_in_the_expected_form() {
        assert_ne!(check(), Answer::Failed);
    }
}

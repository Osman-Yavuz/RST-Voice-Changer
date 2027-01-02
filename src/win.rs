//! Windows çağrıları. `unsafe` yalnızca burada, ses çıkışları için `endpoint.rs`
//! ve ağ sorgusu için `update.rs` içindedir.
#![allow(unsafe_code)]

use crate::hotkey::Hotkey;
use crate::lang::Lang;
use std::ptr::{null, null_mut};
use std::sync::mpsc::sync_channel;
use std::thread::JoinHandle;
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Globalization::GetUserDefaultUILanguage;
use windows_sys::Win32::Graphics::Dwm::*;
use windows_sys::Win32::Media::Audio::{PlaySoundW, SND_MEMORY, SND_NODEFAULT};
use windows_sys::Win32::Security::*;
use windows_sys::Win32::System::LibraryLoader::*;
use windows_sys::Win32::System::Registry::*;
use windows_sys::Win32::System::Threading::*;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::UI::Shell::ShellExecuteW;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

pub const TITLE: &str = "RST Voice Changer";
const NAME: &str = "RST-Voice-Changer";
const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
/// Görev Yöneticisi'nin "Başlangıç uygulamaları" sayfası, kapattıklarını buraya yazar.
const APPROVED: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";

/// Sıfırla biten UTF-16 metin.
pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

/// Çağıran iş parçacığına Windows'un ses önceliğini verir. İşlemci doluyken ses çağrısı
/// bununla 6,3 ms yerine 0,7 ms saptı. İş parçacığı bitince Windows geri alır.
pub fn raise_audio_priority() -> bool {
    let mut task = 0;
    // GÜVENLİK: ad sıfırla biten sabit bir metindir, `task` çağrı boyunca geçerlidir.
    let handle = unsafe { AvSetMmThreadCharacteristicsW(windows_sys::w!("Pro Audio"), &mut task) };
    !handle.is_null()
}

/// Programın klasörü ve çalışma klasörü DLL aramasından çıkar: program "İndirilenler" gibi
/// herkesin yazabildiği bir yerden açılabilir.
pub fn harden_dll_search() -> bool {
    // GÜVENLİK: yalnızca sabit bir bayrak alır.
    unsafe { SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_SYSTEM32) != 0 }
}

/// Kullanıcı "Yönetici olarak çalıştır" dedi mi? O durumda ayar yazılmaz: normal yetkiyle
/// değiştirilebilen bir klasöre yönetici yetkisiyle yazmak, başka bir programın bizi
/// kandırıp korunan bir dosyayı ezdirmesine yol açabilir.
pub fn run_as_admin() -> bool {
    // GÜVENLİK: tutamaç açıldıysa kapatılır; çıktı alanı türün kendi boyundadır.
    unsafe {
        let mut token = null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
            return true;
        }
        let mut kind: TOKEN_ELEVATION_TYPE = 0;
        let size = size_of::<TOKEN_ELEVATION_TYPE>() as u32;
        let out = &mut kind as *mut _ as _;
        let ok = GetTokenInformation(token, TokenElevationType, out, size, &mut 0);
        CloseHandle(token);
        ok == 0 || kind == TokenElevationTypeFull
    }
}

/// Windows Türkçeyse Türkçe, değilse İngilizce.
pub fn language() -> Lang {
    // GÜVENLİK: girdisi ve hatası olmayan bir sorgudur. Alt on bit dilin kendisidir.
    let id = unsafe { GetUserDefaultUILanguage() } & 0x3FF;
    if id == 0x1F { Lang::Turkish } else { Lang::English }
}

pub fn message(text: &str) {
    let style = MB_OK | MB_ICONWARNING | MB_SETFOREGROUND;
    // GÜVENLİK: iki metin de sıfırla biter ve çağrı bitene kadar yaşar.
    unsafe { MessageBoxW(null_mut(), wide(text).as_ptr(), wide(TITLE).as_ptr(), style) };
}

/// Bir klasörü, sayfayı ya da Windows ayarını kullanıcının kendi programında açar.
pub fn open(target: &str) -> bool {
    let (verb, target) = (wide("open"), wide(target));
    // GÜVENLİK: metinler sıfırla biter; kalan alanlar boş bırakılabilir.
    let r = unsafe {
        ShellExecuteW(null_mut(), verb.as_ptr(), target.as_ptr(), null(), null(), SW_SHOWNORMAL)
    };
    r as isize > 32
}

/// Kendi penceremiz. Aynı adlı bir klasör penceresi bulunmasın diye süreç de eşleşmeli.
fn own_window() -> Option<HWND> {
    let title = wide(TITLE);
    let mut h = null_mut();
    loop {
        // GÜVENLİK: başlık sıfırla biter; kapanmış pencerede bu çağrılar hata döndürür.
        unsafe {
            h = FindWindowExW(null_mut(), h, null(), title.as_ptr());
            if h.is_null() {
                return None;
            }
            let mut pid = 0;
            GetWindowThreadProcessId(h, &mut pid);
            if pid == GetCurrentProcessId() {
                return Some(h);
            }
        }
    }
}

/// Kendi penceremizi öne getirir; pencere yoksa `false`.
pub fn show_window() -> bool {
    let Some(h) = own_window() else { return false };
    // GÜVENLİK: tutamaç yalnızca sistem çağrılarına verilir.
    unsafe {
        if IsIconic(h) != 0 {
            ShowWindow(h, SW_RESTORE);
        }
        SetForegroundWindow(h);
    }
    true
}

/// Başlık çubuğunu boyar. Windows 10 bunu bilmez ve `false` döner; çubuk eski hâliyle kalır.
pub fn paint_title(back: [u8; 3], ink: [u8; 3]) -> bool {
    let Some(h) = own_window() else { return false };
    [(DWMWA_CAPTION_COLOR, back), (DWMWA_BORDER_COLOR, back), (DWMWA_TEXT_COLOR, ink)]
        .into_iter()
        .all(|(what, [r, g, b])| {
            let color: COLORREF = u32::from_le_bytes([r, g, b, 0]);
            // GÜVENLİK: değerin boyu verilen boydur ve çağrı boyunca yaşar.
            let done = unsafe {
                DwmSetWindowAttribute(
                    h,
                    what as u32,
                    &color as *const _ as _,
                    size_of_val(&color) as u32,
                )
            };
            done == S_OK
        })
}

/// Pencere yokken ana iş parçacığını bekletir ve simgenin mesajlarını işler. `wake` ile ya da
/// süre dolunca döner.
pub fn wait(ms: u32) {
    // GÜVENLİK: `msg` çağrılar boyunca geçerlidir; sayaç bu iş parçacığınındır ve kapatılır.
    unsafe {
        let timer = SetTimer(null_mut(), 0, ms, None);
        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            let ours = msg.hwnd.is_null();
            if ours && (msg.message == WM_APP || msg.message == WM_TIMER && msg.wParam == timer) {
                break;
            }
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        KillTimer(null_mut(), timer);
    }
}

pub fn current_thread() -> u32 {
    // GÜVENLİK: girdisi yoktur.
    unsafe { GetCurrentThreadId() }
}

pub fn wake(thread: u32) {
    // GÜVENLİK: mesaj işaretçi taşımaz; iş parçacığı bitmişse çağrı hata döndürür.
    unsafe { PostThreadMessageW(thread, WM_APP, 0, 0) };
}

/// Program zaten çalışıyorsa `false`. Kilit program kapanana kadar tutulur.
pub fn claim_single_instance() -> bool {
    // GÜVENLİK: ad sıfırla biter.
    unsafe {
        let m = CreateMutexW(null(), 0, wide("RST-Voice-Changer-TekKopya").as_ptr());
        !m.is_null() && GetLastError() != ERROR_ALREADY_EXISTS
    }
}

/// Windows'a kayıtlı iki genel kısayol. Klavye dinlenmez: Windows yalnızca bu tuşlara basılınca
/// haber verir. Bırakılınca kayıtlar silinir ve tuşlar öteki programlara döner.
pub struct Hotkeys {
    worker: Option<JoinHandle<()>>,
    thread: u32,
    /// Başka bir programda olduğu için alınamayanlar.
    pub taken: [bool; 2],
}

impl Hotkeys {
    pub fn new(keys: [Option<Hotkey>; 2], pressed: impl Fn(usize) + Send + 'static) -> Hotkeys {
        let (tx, rx) = sync_channel(1);
        let worker = std::thread::spawn(move || {
            // GÜVENLİK: `msg` çağrılar boyunca geçerlidir. Kısayollar bu iş parçacığına
            // kaydedilir ve yalnızca burada silinir. PeekMessage, `drop` mesajı
            // gönderebilsin diye mesaj kuyruğunu kurar.
            unsafe {
                let mut msg: MSG = std::mem::zeroed();
                PeekMessageW(&mut msg, null_mut(), WM_USER, WM_USER, PM_NOREMOVE);
                let taken = [0, 1].map(|i| keys[i].is_some_and(|k| !grab(i as i32, k)));
                let _ = tx.send((GetCurrentThreadId(), taken));
                while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 && msg.message != WM_APP {
                    if msg.message == WM_HOTKEY && msg.wParam < 2 {
                        pressed(msg.wParam);
                    }
                }
                for i in 0..2 {
                    UnregisterHotKey(null_mut(), i);
                }
            }
        });
        let (thread, taken) = rx.recv().unwrap_or((0, [true; 2]));
        Hotkeys { worker: Some(worker), thread, taken }
    }
}

impl Drop for Hotkeys {
    fn drop(&mut self) {
        wake(self.thread);
        if let Some(w) = self.worker.take() {
            let _ = w.join();
        }
    }
}

/// Basılı tutmak tekrar saymaz.
fn grab(id: i32, k: Hotkey) -> bool {
    let on = |yes: bool, flag| if yes { flag } else { 0 };
    let with = MOD_NOREPEAT | on(k.ctrl, MOD_CONTROL) | on(k.alt, MOD_ALT) | on(k.shift, MOD_SHIFT);
    // GÜVENLİK: pencere yerine çağıran iş parçacığı verilir; işaretçi yoktur.
    unsafe { RegisterHotKey(null_mut(), id, with, k.code.into()) != 0 }
}

/// Bellekteki WAV sesini çalar ve bitmesini bekler. Çalamazsa `false`.
pub fn play(wav: &[u8]) -> bool {
    // GÜVENLİK: SND_ASYNC verilmediği için çağrı ses bitince döner, tampon o ana kadar yaşar.
    // WAV'ın başlığındaki boylar tamponla aynıdır; onu `signal.rs` kurar.
    unsafe { PlaySoundW(wav.as_ptr() as _, null_mut(), SND_MEMORY | SND_NODEFAULT) != 0 }
}

fn show_signal() -> HANDLE {
    // GÜVENLİK: ad sıfırla biter.
    unsafe { CreateEventW(null(), 0, 0, wide("RST-Voice-Changer-Goster").as_ptr()) }
}

/// Çalışan kopyadan penceresini göstermesini ister.
pub fn ask_running_copy_to_show() {
    // GÜVENLİK: işaret açılamadıysa SetEvent hata döndürür.
    unsafe {
        AllowSetForegroundWindow(ASFW_ANY);
        SetEvent(show_signal());
    }
}

pub fn on_show_request(f: impl Fn() + Send + 'static) {
    std::thread::spawn(move || {
        let signal = show_signal();
        // GÜVENLİK: işaret bu iş parçacığı boyunca açıktır; açılamadıysa bekleme hata döndürür.
        while unsafe { WaitForSingleObject(signal, INFINITE) } == WAIT_OBJECT_0 {
            f();
        }
    });
}

pub fn autostart() -> bool {
    registered(NAME) && !switched_off(NAME)
}

pub fn set_autostart(on: bool) -> bool {
    if !on {
        return !registered(NAME) || remove(RUN, NAME);
    }
    // Görev Yöneticisi'nde kapatılmışsa, kullanıcı şimdi kutuyu işaretleyerek geri açıyor.
    command().is_some_and(|c| register(NAME, &c)) && (!switched_off(NAME) || remove(APPROVED, NAME))
}

/// Program taşındıysa başlangıç kaydını yeni yere çevirir; açık mı kapalı mı, ona dokunmaz.
pub fn refresh_autostart() {
    if registered(NAME)
        && let Some(c) = command()
    {
        register(NAME, &c);
    }
}

fn command() -> Option<String> {
    Some(format!("\"{}\" --gizli", std::env::current_exe().ok()?.display()))
}

fn registered(name: &str) -> bool {
    let (key, name) = (wide(RUN), wide(name));
    // GÜVENLİK: yalnızca varlığı sorulur, çıktı alanı verilmez.
    unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            key.as_ptr(),
            name.as_ptr(),
            RRF_RT_REG_SZ,
            null_mut(),
            null_mut(),
            null_mut(),
        ) == ERROR_SUCCESS
    }
}

const RUN_ONCE: &str = r"Software\Microsoft\Windows\CurrentVersion\RunOnce";
/// Programı yalnızca ses çıkışını geri alıp kapanması için başlatır; ardından, kapanması
/// beklenecek sürecin numarası gelebilir.
pub const UNDO: &str = "--ses-cikisini-geri-al";

/// Elektrik kesilir ya da bilgisayar birden kapanırsa, Windows bir sonraki oturumda ses çıkışını
/// geri alacak komutu bir kez çalıştırır ve kaydı siler.
pub fn undo_at_next_login(on: bool) -> bool {
    if !on {
        return remove(RUN_ONCE, NAME);
    }
    let Ok(exe) = std::env::current_exe() else { return false };
    let command = format!("\"{}\" {UNDO}", exe.display());
    let data: Vec<u8> = wide(&command).iter().flat_map(|c| c.to_le_bytes()).collect();
    write(RUN_ONCE, NAME, REG_SZ, &data)
}

/// Bu program Görev Yöneticisi'nden kapatılırsa ses çıkışını geri alacak ikinci kopya. Yalnızca
/// bekler; program kapanınca o da kapanır.
pub fn start_undo_guard() -> bool {
    std::env::current_exe().is_ok_and(|exe| {
        let id = std::process::id().to_string();
        std::process::Command::new(exe).args([UNDO, &id]).spawn().is_ok()
    })
}

/// Süreç bitene kadar bekler; yoksa hemen döner.
pub fn wait_for_exit(process: u32) {
    // GÜVENLİK: tutamaç yalnızca beklemek için açılır ve kapatılır.
    unsafe {
        let handle = OpenProcess(PROCESS_SYNCHRONIZE, 0, process);
        if !handle.is_null() {
            WaitForSingleObject(handle, INFINITE);
            CloseHandle(handle);
        }
    }
}

/// İlk bayt tekse Görev Yöneticisi'nde kapatılmıştır.
fn switched_off(name: &str) -> bool {
    let (key, name) = (wide(APPROVED), wide(name));
    let mut data = [0u8; 64];
    let mut size = data.len() as u32;
    // GÜVENLİK: alanın boyu bayt olarak verilir; sığmayan değer hata döndürür.
    let found = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            key.as_ptr(),
            name.as_ptr(),
            RRF_RT_REG_BINARY,
            null_mut(),
            data.as_mut_ptr() as _,
            &mut size,
        ) == ERROR_SUCCESS
    };
    found && size > 0 && data[0] & 1 == 1
}

fn register(name: &str, command: &str) -> bool {
    write(
        RUN,
        name,
        REG_SZ,
        &wide(command).iter().flat_map(|c| c.to_le_bytes()).collect::<Vec<_>>(),
    )
}

fn write(key: &str, name: &str, kind: u32, data: &[u8]) -> bool {
    let (key, name) = (wide(key), wide(name));
    // GÜVENLİK: verinin boyu dilimin kendi boyudur.
    unsafe {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            key.as_ptr(),
            name.as_ptr(),
            kind,
            data.as_ptr() as _,
            data.len() as u32,
        ) == ERROR_SUCCESS
    }
}

fn remove(key: &str, name: &str) -> bool {
    let (key, name) = (wide(key), wide(name));
    // GÜVENLİK: iki metin de sıfırla biter.
    unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr()) == ERROR_SUCCESS }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_grants_the_audio_priority() {
        assert!(std::thread::spawn(raise_audio_priority).join().unwrap());
    }

    /// Gerçek kaydı kullanır ama programın adıyla değil; bitince iz kalmaz.
    #[test]
    fn the_startup_record_is_written_read_and_removed() {
        let name = format!("RST-Voice-Changer-deneme-{}", std::process::id());
        assert!(!registered(&name));
        assert!(register(&name, "\"C:\\yok.exe\" --gizli"));
        let seen = (registered(&name), switched_off(&name));
        write(APPROVED, &name, REG_BINARY, &[3, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        let after = switched_off(&name);
        let cleaned = (remove(APPROVED, &name), remove(RUN, &name));
        assert_eq!(seen, (true, false));
        assert!(after, "Görev Yöneticisi'nin kapattığı görülmedi");
        assert_eq!(cleaned, (true, true));
        assert!(!registered(&name));
    }

    /// Aynı kısayolu iki kez almak, başka programda olmasıyla aynıdır. Kimsenin kullanmadığı
    /// F23 ve F24 ile denenir.
    #[test]
    fn a_shortcut_is_held_once_works_and_is_given_back() {
        let key = |n: u16| Some(Hotkey { ctrl: true, alt: true, shift: true, code: 0x6F + n });
        let (tx, rx) = std::sync::mpsc::channel();
        let first = Hotkeys::new([key(23), None], move |i| tx.send(i).unwrap());
        assert_eq!(first.taken, [false, false]);
        assert_eq!(Hotkeys::new([key(23), key(24)], |_| ()).taken, [true, false]);
        // GÜVENLİK: mesaj işaretçi taşımaz; gerçek tuşa basmak öndeki programa da giderdi.
        unsafe { PostThreadMessageW(first.thread, WM_HOTKEY, 0, 0) };
        assert_eq!(rx.recv_timeout(std::time::Duration::from_secs(5)), Ok(0));
        drop(first);
        assert_eq!(Hotkeys::new([key(23), None], |_| ()).taken, [false, false]);
    }

    #[test]
    fn waiting_ends_by_time_or_by_a_call() {
        std::thread::spawn(|| {
            let start = std::time::Instant::now();
            wait(50);
            assert!(start.elapsed().as_millis() < 1000);
            wake(current_thread());
            wait(20_000);
            assert!(start.elapsed().as_millis() < 5000);
        })
        .join()
        .unwrap();
    }
}

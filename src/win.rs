//! Windows'a özgü çağrılar. Projede `unsafe` bulunan tek dosya.
#![allow(unsafe_code)]

/// Çağıran iş parçacığına Windows'un ses önceliğini verir. İşlemci doluyken ses çağrısı
/// bununla 6,3 ms yerine 0,7 ms saptı. İş parçacığı bitince Windows geri alır.
#[cfg(windows)]
pub fn raise_audio_priority() -> bool {
    use windows_sys::Win32::System::Threading::AvSetMmThreadCharacteristicsW;
    let mut task = 0;
    // GÜVENLİK: ad sıfırla biten sabit bir metindir, `task` çağrı boyunca geçerlidir.
    let handle = unsafe { AvSetMmThreadCharacteristicsW(windows_sys::w!("Pro Audio"), &mut task) };
    !handle.is_null()
}

#[cfg(not(windows))]
pub fn raise_audio_priority() -> bool {
    false
}

#[cfg(all(test, windows))]
mod tests {
    #[test]
    fn windows_grants_the_audio_priority() {
        assert!(std::thread::spawn(super::raise_audio_priority).join().unwrap());
    }
}

//! Genel kısayolun kuralları ve yazılışı: "Ctrl+Alt+F9". Windows'a `win.rs` kaydeder.
//!
//! Kaydedilen kısayolu öteki programlar artık göremez. Bu yüzden her programda işe yarayan
//! tuşlar (Ctrl+C, Alt+F4, AltGr ile yazılan @) kabul edilmez; elle yazılmış dosyada da.

use crate::lang::t;
use serde::{Deserialize, Serialize};
use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Hotkey {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    /// Windows'un sanal tuş kodu.
    pub code: u16,
}

const NAMED: [(&str, u16); 4] =
    [("Home", 0x24), ("End", 0x23), ("PageUp", 0x21), ("PageDown", 0x22)];
const F1: u16 = 0x70;
const F4: u16 = F1 + 3;
const F12: u16 = F1 + 11;
const F24: u16 = F1 + 23;

fn code(name: &str) -> Option<u16> {
    if let &[c] = name.as_bytes()
        && (c.is_ascii_uppercase() || c.is_ascii_digit())
    {
        return Some(c.into());
    }
    if let Some((_, code)) = NAMED.iter().find(|(n, _)| *n == name) {
        return Some(*code);
    }
    let n: u16 = name.strip_prefix('F')?.parse().ok()?;
    (1..=24).contains(&n).then(|| F1 + n - 1)
}

impl Hotkey {
    /// Tanınmayan tuşta `None`; tanınan ama alınamayacak tuşta nedeni.
    pub fn new(
        ctrl: bool,
        alt: bool,
        shift: bool,
        key: &str,
    ) -> Option<Result<Hotkey, &'static str>> {
        let code = code(key)?;
        let refusal = if (F1..=F24).contains(&code) {
            match code {
                F4 if alt => Some(t(
                    "Alt+F4 pencere kapatır, kısayol olamaz.",
                    "Alt+F4 closes windows, so it can't be a shortcut.",
                )),
                F12 if !(ctrl || alt || shift) => Some(t(
                    "F12 tek başına Windows'a ayrılmıştır.",
                    "F12 on its own is reserved by Windows.",
                )),
                _ => None,
            }
        } else if ctrl && alt {
            Some(t(
                "Ctrl+Alt, AltGr demektir; @ gibi işaretleri yazamazdın. F tuşu \
                 seç.",
                "Ctrl+Alt means AltGr, so you could not type signs like @. \
                 Choose an F key.",
            ))
        } else if !(shift && (ctrl || alt)) {
            Some(t(
                "Bu tuş başka programlarda da kullanılır. Ctrl+Shift ya da \
                 Alt+Shift ekle.",
                "Other programs use this key too. Add Ctrl+Shift or Alt+Shift.",
            ))
        } else {
            None
        };
        Some(refusal.map_or(Ok(Hotkey { ctrl, alt, shift, code }), Err))
    }

    pub const fn ctrl_alt_f(n: u16) -> Hotkey {
        Hotkey { ctrl: true, alt: true, shift: false, code: F1 + n - 1 }
    }
}

impl fmt::Display for Hotkey {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        for (on, name) in [(self.ctrl, "Ctrl+"), (self.alt, "Alt+"), (self.shift, "Shift+")] {
            f.write_str(if on { name } else { "" })?;
        }
        match self.code {
            c @ F1..=F24 => write!(f, "F{}", c - F1 + 1),
            c => match NAMED.iter().find(|(_, code)| *code == c) {
                Some((name, _)) => f.write_str(name),
                None => write!(f, "{}", c as u8 as char),
            },
        }
    }
}

impl From<Hotkey> for String {
    fn from(k: Hotkey) -> String {
        k.to_string()
    }
}

impl TryFrom<String> for Hotkey {
    type Error = String;

    fn try_from(text: String) -> Result<Hotkey, String> {
        let (mut ctrl, mut alt, mut shift, mut key) = (false, false, false, "");
        for part in text.split('+') {
            match part {
                "Ctrl" => ctrl = true,
                "Alt" => alt = true,
                "Shift" => shift = true,
                _ if key.is_empty() => key = part,
                _ => return Err(format!("kısayol anlaşılmadı: {text}")),
            }
        }
        Hotkey::new(ctrl, alt, shift, key)
            .ok_or_else(|| format!("kısayol anlaşılmadı: {text}"))?
            .map_err(str::to_owned)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(text: &str) -> Result<Hotkey, String> {
        text.to_owned().try_into()
    }

    #[test]
    fn a_shortcut_reads_back_as_written() {
        for text in ["Ctrl+Alt+F9", "F8", "Shift+F24", "Ctrl+Shift+M", "Alt+Shift+0", "Ctrl+F12"] {
            assert_eq!(read(text).unwrap().to_string(), text);
        }
        assert_eq!(read("Ctrl+Shift+PageUp").unwrap().code, 0x21);
        assert_eq!(read("Ctrl+Alt+F9"), Ok(Hotkey::ctrl_alt_f(9)));
    }

    #[test]
    fn keys_that_other_programs_need_are_refused() {
        for text in [
            "Ctrl+C",
            "A",
            "Shift+A",
            "Alt+F4",
            "Ctrl+Alt+Q",
            "Ctrl+Alt+Shift+Q",
            "F12",
            "Home",
            "",
            "Ctrl",
            "F0",
            "F25",
            "F9+F8",
            "ş",
            "Ctrl+Escape",
            "F+1",
        ] {
            assert!(read(text).is_err(), "{text}");
        }
    }
}

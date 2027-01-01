//! Arayüzün dili. İki dil kodda yan yana durur; birini yazıp ötekini unutmak derlenmez.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Lang {
    #[serde(rename = "tr")]
    Turkish,
    #[serde(rename = "en")]
    English,
}

pub fn set(lang: Lang) {
    now::set(lang == Lang::English);
}

pub fn get() -> Lang {
    if now::english() { Lang::English } else { Lang::Turkish }
}

pub fn t(turkish: &'static str, english: &'static str) -> &'static str {
    match get() {
        Lang::Turkish => turkish,
        Lang::English => english,
    }
}

/// İçine değer yazılan metinler için `t`.
macro_rules! say {
    ($turkish:literal, $english:literal $(,)?) => {
        match $crate::lang::get() {
            $crate::lang::Lang::Turkish => format!($turkish),
            $crate::lang::Lang::English => format!($english),
        }
    };
}
pub(crate) use say;

#[cfg(not(test))]
mod now {
    use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
    static ENGLISH: AtomicBool = AtomicBool::new(false);

    pub fn set(english: bool) {
        ENGLISH.store(english, Relaxed);
    }
    pub fn english() -> bool {
        ENGLISH.load(Relaxed)
    }
}

/// Testler yan yana çalışır, birinin dili ötekini bozmasın.
#[cfg(test)]
mod now {
    use std::cell::Cell;
    thread_local!(static ENGLISH: Cell<bool> = const { Cell::new(false) });

    pub fn set(english: bool) {
        ENGLISH.set(english);
    }
    pub fn english() -> bool {
        ENGLISH.get()
    }
}

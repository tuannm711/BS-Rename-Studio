//! The language of messages. One switch for the whole process: the app and the
//! command line set it, and every text is written next to its translation.

use std::sync::atomic::{AtomicBool, Ordering};

static EN: AtomicBool = AtomicBool::new(false);

pub fn set_english(en: bool) {
    EN.store(en, Ordering::Relaxed);
}

pub fn is_en() -> bool {
    EN.load(Ordering::Relaxed)
}

/// Pick the Vietnamese or English text.
pub fn tr<'a>(vi: &'a str, en: &'a str) -> &'a str {
    if is_en() {
        en
    } else {
        vi
    }
}

/// Same as [`tr`] for owned strings.
pub fn trs(vi: String, en: String) -> String {
    if is_en() {
        en
    } else {
        vi
    }
}

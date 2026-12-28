//! Options a game declares for its host's settings menu (fork addition).
//!
//! A libretro host lists them among its core options and writes each one's
//! current value here, at load and whenever the frontend says they changed.
//! The game reads them back with [`host_option`]. Other hosts never write a
//! value, so there [`host_option`] is always `None` and the game keeps its
//! own settings.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

/// One option of a game's: its key, the label and help the menu shows, the
/// default value and every value with its label.
#[derive(Debug, Clone, Copy)]
pub struct HostOption {
    pub key: &'static str,
    pub label: &'static str,
    pub info: &'static str,
    pub default: &'static str,
    pub values: &'static [(&'static str, &'static str)],
}

static VALUES: Mutex<BTreeMap<String, String>> = Mutex::new(BTreeMap::new());
static CHANGED: AtomicBool = AtomicBool::new(false);

/// The option's value as the host last gave it, if a host gives options.
pub fn host_option(key: &str) -> Option<String> {
    VALUES.lock().ok()?.get(key).cloned()
}

/// Whether any value changed since the game last asked; asking clears it.
pub fn take_host_options_changed() -> bool {
    CHANGED.swap(false, Ordering::AcqRel)
}

/// For hosts: sets the option's value, marking a change if it differs.
pub fn set_host_option(key: &str, value: &str) {
    let Ok(mut values) = VALUES.lock() else {
        return;
    };
    if values.get(key).map(String::as_str) != Some(value) {
        values.insert(key.to_owned(), value.to_owned());
        CHANGED.store(true, Ordering::Release);
    }
}

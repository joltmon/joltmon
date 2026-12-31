//! Shared feature flags for both controls and collectors. Never persist observations.
use std::cell::Cell;
use windows::core::w;

pub const POWER: u32 = 1;
pub const TEMPERATURE: u32 = 2;
pub const APPS: u32 = 4;
pub const FAHRENHEIT: u32 = 32;
pub const UTILITY: u32 = 64;
pub const NETWORK: u32 = 128;
// Bits 3, 4, 8 and 9 were used by retired features.
pub const CORE_BARS: u32 = 1 << 10;
pub const DISK_SPACE: u32 = 1 << 11;
pub const RECORDER: u32 = 1 << 12;
pub const ALERTS: u32 = 1 << 13;
pub const SENSORS: u32 = POWER | TEMPERATURE;
const DEFAULT: u32 = SENSORS | NETWORK;
const KNOWN: u32 = SENSORS
    | APPS
    | FAHRENHEIT
    | UTILITY
    | NETWORK
    | CORE_BARS
    | DISK_SPACE
    | RECORDER
    | ALERTS;

// Existing native readers stay on across upgrades. These bits only mute
// individual providers and never turn a disabled feature back on.
pub const BATTERY: u32 = 1;
pub const ENERGY: u32 = 2;
pub const GPU_TEMP: u32 = 4;
pub const ZONES: u32 = 8;
fn disabled() -> u32 {
    crate::overlay::read_dword(crate::identity::SETTINGS, w!("DisabledProviders")).unwrap_or(0)
}
pub fn provider(bit: u32) -> bool {
    MUTED.get() & bit == 0
}
pub fn toggle_provider(bit: u32) -> bool {
    let next = MUTED.get() ^ bit;
    crate::overlay::write_setting(crate::identity::SETTINGS, w!("DisabledProviders"), next);
    MUTED.set(disabled());
    MUTED.get() == next
}
thread_local! {
    static MUTED: Cell<u32> = Cell::new(disabled());
    static FLAGS: Cell<u32> = Cell::new(load());
}

fn normalize(flags: u32) -> u32 {
    let mut flags = flags & KNOWN;
    if flags & RECORDER == 0 {
        flags &= !ALERTS;
    }
    flags
}

pub fn load() -> u32 {
    let defaults = if crate::identity::DEV {
        SENSORS | CORE_BARS | UTILITY | DISK_SPACE
    } else {
        DEFAULT
    };
    normalize(crate::overlay::read_dword(crate::identity::SETTINGS, w!("Features")).unwrap_or(defaults))
}
pub fn flags() -> u32 {
    FLAGS.get()
}
pub fn enabled(mask: u32) -> bool {
    flags() & mask != 0
}
pub fn toggle(flag: u32) -> bool {
    let updated = normalize(flags() ^ flag);
    crate::overlay::write_setting(crate::identity::SETTINGS, w!("Features"), updated);
    if load() != updated {
        return false;
    }
    FLAGS.set(updated);
    true
}

#[cfg(test)]
pub(crate) fn network_for_layout() {
    FLAGS.set(flags() | NETWORK | DISK_SPACE);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn turning_off_recording_also_removes_alert_opt_in() {
        let both = DEFAULT | RECORDER | ALERTS;
        assert_eq!(normalize(both), both);
        assert_eq!(normalize(both ^ RECORDER), DEFAULT);
        assert_eq!(normalize(DEFAULT | ALERTS), DEFAULT);
    }

    #[test]
    fn default_collectors_exclude_app_ranking_and_disk() {
        assert_eq!(DEFAULT & (APPS | CORE_BARS | DISK_SPACE | RECORDER | ALERTS), 0);
        assert_eq!(SENSORS, POWER | TEMPERATURE);
        // Retired bits must never activate a different feature on upgrade.
        assert_eq!(KNOWN & (8 | 16 | 256 | 512), 0);
    }
}

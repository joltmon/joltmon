//! Debug executables use an independent profile. Unit tests exercise the
//! shipping shell on their own desktop with redirected HKCU and app data.
use windows::core::{w, PCWSTR};

pub const DEV: bool = cfg!(all(debug_assertions, not(test)));

pub const NAME: PCWSTR = if DEV { w!("joltmon Dev") } else { w!("joltmon") };
pub const DATA_DIR: &str = if DEV { "joltmonDev" } else { "joltmon" };
pub const MUTEX: PCWSTR = if DEV {
    w!("Local\\joltmon.Dev.SingleInstance")
} else {
    w!("Local\\joltmon.SingleInstance")
};
pub const SETTINGS: PCWSTR = if DEV {
    w!("Software\\joltmonDev")
} else {
    w!("Software\\joltmon")
};
pub const WIDGET: PCWSTR = if DEV {
    w!("Software\\joltmonDev\\Widget")
} else {
    w!("Software\\joltmon\\Widget")
};
pub const SETUPS: PCWSTR = if DEV {
    w!("Software\\joltmonDev\\MonitorSetups")
} else {
    w!("Software\\joltmon\\MonitorSetups")
};
pub const UPDATES: PCWSTR = if DEV {
    w!("Software\\joltmonDev\\Updates")
} else {
    w!("Software\\joltmon\\Updates")
};
pub const MUTES: PCWSTR = if DEV {
    w!("Software\\joltmonDev\\Updates\\MutedVersions")
} else {
    w!("Software\\joltmon\\Updates\\MutedVersions")
};

//! Retain the last complete file until its replacement is ready. A busy
//! file must not cause a blank startup snapshot to replace saved history.
use super::{decode_events, encode_events, Recorder, SpikeEvent, MAX_EVENTS};
use std::collections::VecDeque;
use std::fs;
use std::io::{self, ErrorKind, Read};
use std::path::Path;

fn remove(path: &Path) -> io::Result<()> {
    match fs::remove_file(path) {
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(()),
        result => result,
    }
}

fn delete(path: &Path) -> io::Result<()> {
    let marker = path.with_extension("delete");
    let result = remove(path).and(remove(&path.with_extension("tmp")));
    if result.is_err() {
        // An empty marker carries the opt-out across restarts. Never reload
        // the old file after the user has requested deletion.
        if !marker.is_file() {
            fs::write(marker, [])?;
        }
        return result;
    }
    remove(&marker)
}

fn read(path: &Path) -> io::Result<VecDeque<SpikeEvent>> {
    // A previous interrupted save may have left a partial replacement.
    remove(&path.with_extension("tmp"))?;
    let file = match fs::File::open(path) {
        Ok(file) => file,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(VecDeque::new()),
        Err(e) => return Err(e),
    };
    // With 20 events, 62 frames, 32 apps and 1024-byte names, even the
    // largest compatible file is below 48 MiB. Check before allocating.
    const MAX_BYTES: u64 = 48 * 1024 * 1024;
    if file.metadata()?.len() > MAX_BYTES {
        return Err(ErrorKind::InvalidData.into());
    }
    let mut bytes = Vec::new();
    file.take(MAX_BYTES).read_to_end(&mut bytes)?;
    decode_events(&bytes).ok_or_else(|| ErrorKind::InvalidData.into())
}

fn save(path: &Path, events: &VecDeque<SpikeEvent>) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let temp = path.with_extension("tmp");
    let result = fs::write(&temp, encode_events(events)).and_then(|()| fs::rename(&temp, path));
    if result.is_err() {
        let _ = remove(&temp);
    }
    result
}

impl Recorder {
    pub(crate) fn storage_notice(&self) -> Option<&'static str> {
        if self.delete_pending {
            Some(tr!(
                "Couldn’t delete spike recordings. Close any app using events.bin. joltmon will retry.",
                "Chưa xóa được sự kiện. Đóng ứng dụng đang dùng events.bin. joltmon sẽ thử lại."
            ))
        } else if self.was_enabled && (!self.loaded || self.save_pending) {
            Some(tr!(
                "Spike recordings are in memory only. Check access to events.bin and free disk space.",
                "Sự kiện chỉ được giữ trong bộ nhớ. Kiểm tra quyền truy cập events.bin và dung lượng đĩa."
            ))
        } else {
            None
        }
    }

    pub(super) fn persist(&mut self) {
        self.save_pending = true;
        self.flush_storage();
    }

    pub(super) fn flush_storage(&mut self) {
        let Some(path) = &self.storage else { return };
        if self.delete_pending {
            if delete(path).is_err() {
                return;
            }
            self.delete_pending = false;
            self.loaded = true;
        }
        if !self.loaded && (self.was_enabled || self.save_pending) {
            let Ok(saved) = read(path) else { return };
            // New events can arrive while Windows has the old file locked.
            // Keep the IDs already in use by active captures and the dashboard.
            let live_id = self.latest_id;
            self.latest_id = live_id.max(saved.iter().map(|e| e.id).max().unwrap_or(0));
            for mut event in saved {
                if self.events.len() >= MAX_EVENTS {
                    break;
                }
                if event.id <= live_id {
                    self.latest_id = self.latest_id.saturating_add(1);
                    event.id = self.latest_id;
                }
                self.events.push_back(event);
            }
            self.loaded = true;
        }
        if self.save_pending && save(path, &self.events).is_ok() {
            self.save_pending = false;
        }
    }
}

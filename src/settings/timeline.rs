use super::*;
mod detail;
use crate::history::{self, Query, DAY};
use windows::Win32::{
    Graphics::Gdi::ScreenToClient,
    System::Time::{FileTimeToSystemTime, SystemTimeToTzSpecificLocalTime},
};

const ON: usize = 700;
const KEEP: usize = 701;
pub(super) const DAYS: usize = 702;
const RETENTION: [u32; 4] = [1, 7, 15, 30];
const PAUSE: usize = 703;
pub(super) const CLEAR: usize = 704;
const METRIC: usize = 705;
const RANGE: usize = 706;
const PREV: usize = 707;
const NEXT: usize = 708;
const LIVE: usize = 709;
pub(super) const GRAPH: usize = 710;
const CUSTOM_LABEL: usize = 711;
const LENGTH: usize = 712;
const AGO_LABEL: usize = 713;
const AGO: usize = 714;
const APPLY: usize = 715;
const APP_HISTORY: usize = 716;
const EVENTS: usize = 717;
pub(super) const DETAIL: usize = 718;
pub(super) const IDS: std::ops::RangeInclusive<usize> = ON..=DETAIL;
const SPANS: [i64; 6] = [900, 3600, 21600, DAY, 7 * DAY, 30 * DAY];
thread_local! {
    static OFFSET:Cell<i64>=const{Cell::new(0)};
    static UPDATED:Cell<i64>=const{Cell::new(0)};
    static CUSTOM:Cell<i64>=const{Cell::new(3600)};
    static EVENT:Cell<Option<(u64,u64)>>=const{Cell::new(None)};
}
fn names() -> [&'static str; history::COUNT] {
    [
        "CPU",
        "GPU",
        "RAM",
        "VRAM",
        tr!("CPU temperature", "Nhiệt CPU"),
        tr!("GPU temperature", "Nhiệt GPU"),
        tr!("CPU clock", "Xung CPU"),
        tr!("Commit", "Bộ nhớ ảo"),
        tr!("Download", "Tải xuống"),
        tr!("Upload", "Tải lên"),
        tr!("Disk activity", "Hoạt động đĩa"),
        tr!("Disk latency", "Độ trễ đĩa"),
        tr!("Disk read", "Đọc đĩa"),
        tr!("Disk write", "Ghi đĩa"),
        tr!("Battery", "Pin"),
        tr!("Discharge", "Xả pin"),
        tr!("Power", "Công suất"),
        tr!("Time charging", "Thời gian sạc"),
        tr!("Processes", "Tiến trình"),
    ]
}
fn unit(metric: usize) -> &'static str {
    match metric {
        4 | 5 if enabled(FAHRENHEIT) => "°F",
        4 | 5 => "°C",
        6 => " MHz",
        7 => " MiB",
        8 | 9 | 12 | 13 => " MiB/s",
        11 => " ms",
        15 | 16 => " W",
        18 => "",
        _ => "%",
    }
}
pub(super) unsafe fn create() -> Result<()> {
    for id in (ON..=CLEAR)
        .chain([APP_HISTORY, EVENTS])
        .chain(METRIC..=APPLY)
        .chain([DETAIL])
    {
        let (class, style) = match id {
            KEEP | CUSTOM_LABEL | AGO_LABEL => (w!("STATIC"), WINDOW_STYLE(0)),
            LENGTH | AGO => (
                w!("EDIT"),
                WS_TABSTOP | WS_BORDER | WINDOW_STYLE(ES_NUMBER as u32),
            ),
            GRAPH => (w!("STATIC"), WINDOW_STYLE(0x0d | 0x100)),
            DETAIL => (w!("STATIC"), WINDOW_STYLE(0x0d)),
            DAYS | METRIC | RANGE | EVENTS => (
                w!("COMBOBOX"),
                WS_TABSTOP | WS_VSCROLL | WINDOW_STYLE(CBS_DROPDOWNLIST as u32),
            ),
            ON | APP_HISTORY => (w!("BUTTON"), WS_TABSTOP | WINDOW_STYLE(BS_CHECKBOX as u32)),
            _ => (w!("BUTTON"), WS_TABSTOP),
        };
        add(id, class, "", style)?;
        if matches!(id, LENGTH | AGO) {
            send(id, EM_SETLIMITTEXT, 5, 0);
        }
    }
    Ok(())
}
unsafe fn index(id: usize) -> usize {
    send(id, CB_GETCURSEL, 0, 0).max(0) as usize
}
fn day_label(days: u32) -> String {
    let unit = if days == 1 {
        tr!("day", "ngày")
    } else {
        tr!("days", "ngày")
    };
    format!("{days} {unit}")
}
unsafe fn select_days(days: u32) {
    // Older profiles can have a value between presets. Show it as a cue
    // without silently changing the expiry date or adding a fifth choice.
    let selected = RETENTION.iter().position(|&n| n == days);
    let cue = selected.map_or_else(|| day_label(days), |_| String::new());
    send(
        DAYS,
        CB_SETCUEBANNER,
        0,
        HSTRING::from(cue).as_ptr() as isize,
    );
    send(DAYS, CB_SETCURSEL, selected.unwrap_or(usize::MAX), 0);
}
pub(super) fn saved_days_label() -> String {
    day_label(history::days())
}
pub(super) unsafe fn show_page(active: bool) {
    EVENT.set(None);
    for id in IDS {
        show(id, active);
    }
    if !active {
        history::with(|s| s.release_view());
        return;
    }
    label(ON, tr!("Save history", "Lưu lịch sử"));
    label(
        APP_HISTORY,
        tr!("Save app names and usage", "Lưu tên và mức dùng ứng dụng"),
    );
    label(DETAIL, tr!("App activity", "Hoạt động ứng dụng"));
    label(KEEP, tr!("Keep for", "Giữ trong"));
    label(CLEAR, tr!("Clear history", "Xóa lịch sử"));
    label(PREV, tr!("‹ Older", "‹ Trước"));
    label(NEXT, tr!("Newer ›", "Sau ›"));
    label(LIVE, tr!("Latest", "Mới nhất"));
    label(
        GRAPH,
        tr!("Average and peak readings", "Trung bình và đỉnh"),
    );
    label(CUSTOM_LABEL, tr!("Duration (min)", "Độ dài (phút)"));
    label(AGO_LABEL, tr!("End (minutes ago)", "Kết thúc (phút trước)"));
    label(APPLY, tr!("Apply", "Áp dụng"));
    label(LENGTH, &(CUSTOM.get() / 60).to_string());
    label(AGO, "0");
    for id in [DAYS, METRIC, RANGE] {
        let old = index(id);
        send(id, CB_RESETCONTENT, 0, 0);
        let push = |s: &str| {
            send(id, CB_ADDSTRING, 0, HSTRING::from(s).as_ptr() as isize);
        };
        match id {
            DAYS => {
                for n in RETENTION {
                    push(&day_label(n));
                }
            }
            METRIC => {
                for s in names() {
                    push(s)
                }
            }
            _ => {
                for s in [
                    "15 min",
                    "1 h",
                    "6 h",
                    "24 h",
                    "7 d",
                    "30 d",
                    tr!("Custom", "Tùy chọn"),
                ] {
                    push(s)
                }
            }
        }
        send(id, CB_SETCURSEL, old, 0);
    }
    OFFSET.set(0);
    refresh(true);
}
pub(super) fn minimum_height(width: i32) -> i32 {
    if detail::visible() && width < scale(888) {
        795
    } else {
        584
    }
}
pub(super) unsafe fn layout(width: i32, height: i32) {
    let place = |id, x, y, w, h| viewport::place(id, scale(24) + x, scale(y), w, scale(h));
    place(ON, 0, 144, scale(172), 32);
    place(KEEP, scale(176), 150, scale(74), 24);
    place(DAYS, scale(250), 146, scale(108), 140);
    place(PAUSE, width - scale(256), 144, scale(118), 32);
    place(CLEAR, width - scale(128), 144, scale(128), 32);
    place(APP_HISTORY, 0, 183, scale(308), 32);
    place(EVENTS, width - scale(310), 185, scale(310), 290);
    place(METRIC, 0, 235, width - scale(414), 290);
    place(RANGE, width - scale(404), 235, scale(108), 240);
    for (i, id) in (PREV..=LIVE).enumerate() {
        place(id, width - scale(286 - 98 * i as i32), 232, scale(90), 32);
    }
    let custom = index(RANGE) == SPANS.len();
    for id in CUSTOM_LABEL..=APPLY {
        show(id, page() == HISTORY && custom);
    }
    place(CUSTOM_LABEL, 0, 281, scale(118), 24);
    place(LENGTH, scale(122), 278, scale(90), 26);
    place(AGO_LABEL, scale(228), 281, scale(164), 24);
    place(AGO, scale(396), 278, scale(90), 26);
    place(APPLY, width - scale(110), 275, scale(110), 32);
    let y = if custom { 319 } else { 279 };
    let detail = detail::visible();
    let side = width >= scale(840);
    let h = height - scale(y + 58);
    let w = if detail && side {
        width - scale(292)
    } else {
        width
    };
    let gh = if detail && !side { h - scale(218) } else { h };
    viewport::place(GRAPH, scale(24), scale(y), w, gh);
    show(DETAIL, page() == HISTORY && detail);
    if detail && side {
        viewport::place(DETAIL, scale(36) + w, scale(y), scale(280), h);
    } else if detail {
        viewport::place(DETAIL, scale(24), scale(y + 12) + gh, width, scale(206));
    }
}
unsafe fn span() -> i64 {
    SPANS
        .get(index(RANGE))
        .copied()
        .unwrap_or_else(|| CUSTOM.get())
}
unsafe fn confirm(text: &str) -> bool {
    MessageBoxW(
        Some(WINDOW.get()),
        &HSTRING::from(text),
        &settings_title(),
        MB_YESNO | MB_ICONWARNING | MB_DEFBUTTON2,
    ) == IDYES
}
pub(super) fn combo(id: usize) -> bool {
    matches!(id, DAYS | RANGE | METRIC | EVENTS)
}
pub(super) unsafe fn command(id: usize, code: u32) {
    if combo(id) {
        if code != CBN_SELCHANGE {
            return;
        }
    } else if code != BN_CLICKED {
        return;
    }
    let mut cfg = history::with(|s| s.config);
    let mut clear = false;
    match id {
        EVENTS => {
            detail::choose();
            return;
        }
        GRAPH => {
            detail::pick_marker();
            return;
        }
        APP_HISTORY => {
            let message = if cfg.apps {
                tr!("Stop saving app activity and delete all app names and usage from History? Separate spike recordings are kept.","Dừng lưu và xóa tên cùng mức dùng ứng dụng trong Lịch sử? Các sự kiện riêng vẫn được giữ.")
            } else {
                tr!("Save up to five busy executable names per minute and their CPU, GPU, memory and I/O peaks on this PC? History is unencrypted and uses your selected retention period.","Lưu tối đa năm tên ứng dụng mỗi phút cùng mức CPU, GPU, bộ nhớ và I/O cao nhất trên máy? Dữ liệu không mã hóa và dùng thời hạn đã chọn.")
            };
            if !cfg.on || !confirm(message) {
                return;
            }
            cfg.apps = !cfg.apps;
        }
        ON => {
            if cfg.on
                && !confirm(tr!(
                    "Turn off and delete system and app history? To keep your data, use Pause instead.",
                    "Tắt và xóa lịch sử hệ thống và ứng dụng? Chọn Tạm dừng để giữ dữ liệu."
                ))
            {
                return;
            }
            clear = cfg.on;
            cfg.on = !cfg.on;
            if !cfg.on {
                cfg.apps = false;
            }
            cfg.paused = false;
        }
        CLEAR => {
            if !confirm(tr!(
                "Delete all saved system and app readings? Spike recorder events are separate.",
                "Xóa mọi chỉ số hệ thống và ứng dụng đã lưu? Sự kiện tăng đột biến được lưu riêng."
            )) {
                return;
            }
            clear = true;
        }
        PAUSE => cfg.paused = !cfg.paused,
        DAYS => {
            let Some(&days) = RETENTION.get(send(DAYS, CB_GETCURSEL, 0, 0) as usize) else {
                return;
            };
            if days < cfg.days
                && !confirm(tr!(
                    "Delete system and app history and spike events older than this limit?",
                    "Xóa lịch sử hệ thống, ứng dụng và sự kiện tăng đột biến cũ hơn giới hạn này?"
                ))
            {
                select_days(cfg.days);
                return;
            }
            cfg.days = days;
        }
        APPLY => {
            let minutes = |id| {
                let mut buf = [0; 8];
                let n = GetWindowTextW(control(id), &mut buf);
                String::from_utf16_lossy(&buf[..n as usize])
                    .parse::<i64>()
                    .unwrap_or(-1)
            };
            let (length, ago) = (minutes(LENGTH), minutes(AGO));
            if length <= 0 || ago < 0 || (length + ago) * 60 > i64::from(cfg.days) * DAY {
                label(
                    STATUS,
                    tr!(
                        "Enter a positive duration within the retention period.",
                        "Nhập khoảng thời gian dương trong thời hạn lưu."
                    ),
                );
                return;
            }
            CUSTOM.set(length * 60);
            OFFSET.set(ago * 60);
            refresh(true);
            return;
        }
        RANGE | METRIC | PREV | NEXT | LIVE => {
            EVENT.set(None);
            let span = span();
            OFFSET.set(match id {
                PREV => OFFSET.get() + span,
                NEXT => OFFSET.get() - span,
                METRIC => OFFSET.get(),
                _ => 0,
            });
            super::layout();
            refresh(true);
            return;
        }
        _ => return,
    }
    if !history::with(|s| s.configure(cfg, clear)) {
        let _ = MessageBoxW(
            Some(WINDOW.get()),
            &HSTRING::from(tr!(
                "Could not apply history settings.",
                "Không thể áp dụng cài đặt lịch sử."
            )),
            &settings_title(),
            MB_ICONERROR,
        );
    } else if id == DAYS {
        crate::MONITOR.with_borrow_mut(|m| {
            if let Some(m) = m {
                m.recorder.expire(history::now() as u64, cfg.days)
            }
        });
    }
    OFFSET.set(0);
    EVENT.set(None);
    super::layout();
    refresh(true);
}
pub(super) unsafe fn refresh(force: bool) {
    detail::refresh(force);
    let span = span();
    let metric = index(METRIC);
    let (cfg, clearing, failed, dropped, info) = history::with(|s| {
        let limit = i64::from(s.config.days) * DAY;
        OFFSET.set(OFFSET.get().clamp(0, (limit - span).max(0)));
        let now = history::now();
        let retry = if s.failed { 30 } else { 1 };
        if force || (now - UPDATED.get()).abs() >= if s.report.is_none() { retry } else { 30 } {
            s.request(Query {
                metric,
                span,
                offset: OFFSET.get(),
            });
            UPDATED.set(now);
        }
        (
            s.config,
            s.clearing,
            s.failed,
            s.dropped,
            s.report.as_ref().map(|r| (r.bytes, r.oldest)),
        )
    });
    if force || send(ON, BM_GETCHECK, 0, 0) != cfg.on as isize {
        send(ON, BM_SETCHECK, cfg.on as usize, 0);
        send(APP_HISTORY, BM_SETCHECK, cfg.apps as usize, 0);
        select_days(cfg.days);
        label(
            PAUSE,
            if cfg.paused {
                tr!("Resume", "Tiếp tục")
            } else {
                tr!("Pause", "Tạm dừng")
            },
        );
        label(AGO, &(OFFSET.get() / 60).to_string());
    }
    for id in (ON..=LIVE).chain(CUSTOM_LABEL..=APP_HISTORY) {
        let active = !clearing
            && (id == ON
                || cfg.on
                    && match id {
                        PREV => OFFSET.get() + span < i64::from(cfg.days) * DAY,
                        NEXT => OFFSET.get() > 0,
                        LIVE => OFFSET.get() > 0 || EVENT.get().is_some(),
                        _ => true,
                    });
        let _ = EnableWindow(control(id), active);
    }
    let mut status = if failed {
        tr!(
            "History storage error · retrying",
            "Lỗi lưu lịch sử · đang thử lại"
        )
    } else if clearing {
        tr!("Clearing…", "Đang xóa…")
    } else if !cfg.on {
        tr!(
            "Off · No system readings are saved.",
            "Đã tắt · Không lưu chỉ số hệ thống."
        )
    } else if cfg.paused {
        tr!("Paused", "Đã tạm dừng")
    } else {
        tr!("Recording", "Đang ghi")
    }
    .to_string();
    if let Some((bytes, oldest)) = info {
        status += &format!("   ·   {:.2} MiB", bytes as f64 / 1048576.);
        if let Some(t) = oldest {
            status += &format!("   ·   {} {}", tr!("Oldest", "Cũ nhất"), local(t));
        }
    }
    if dropped > 0 {
        status += &format!(
            "   ·   {dropped} {}",
            tr!("intervals dropped", "khoảng bị mất")
        );
    }
    label(STATUS, &status);
    let _ = InvalidateRect(Some(control(GRAPH)), None, false);
    if detail::visible() {
        let _ = InvalidateRect(Some(control(DETAIL)), None, false);
    }
}
fn local(t: i64) -> String {
    let ticks = ((t + 11644473600) * 10000000) as u64;
    let ft = FILETIME {
        dwLowDateTime: ticks as u32,
        dwHighDateTime: (ticks >> 32) as u32,
    };
    let mut utc = SYSTEMTIME::default();
    let mut s = SYSTEMTIME::default();
    unsafe {
        if FileTimeToSystemTime(&ft, &mut utc).is_err()
            || SystemTimeToTzSpecificLocalTime(None, &utc, &mut s).is_err()
        {
            return "—".into();
        }
    }
    format!(
        "{:02}-{:02}  {:02}:{:02}:{:02}",
        s.wMonth, s.wDay, s.wHour, s.wMinute, s.wSecond
    )
}
pub(super) unsafe fn draw(item: &DRAWITEMSTRUCT) {
    if item.CtlID as usize == DETAIL {
        detail::draw(item);
        return;
    }
    detail::reset_markers();
    let p = appearance::palette();
    let c = Canvas::new(item.rcItem.right, item.rcItem.bottom);
    c.fill(0, 0, c.w, c.h, p.bg);
    c.rounded(item.rcItem, scale(10), p.panel);
    let font = Font::new(scale(14), 400);
    let bold = Font::new(scale(16), 600);
    c.font(&font);
    let compact = c.w < scale(630);
    let mut cursor = POINT::default();
    let _ = GetCursorPos(&mut cursor);
    let _ = ScreenToClient(item.hwndItem, &mut cursor);
    history::with(|s| {
        let Some(r) = s.report.as_ref().filter(|r| !r.points.is_empty()) else {
            let text = if !s.config.on {
                tr!(
                    "Turn on Save history to start a local timeline.",
                    "Bật Lưu lịch sử để xem biểu đồ."
                )
            } else if s.failed {
                tr!("Storage unavailable", "Không thể lưu dữ liệu")
            } else {
                tr!(
                    "No readings in this range. New readings are saved once a minute.",
                    "Không có chỉ số trong khoảng này. Lưu chỉ số mỗi phút."
                )
            };
            c.text(
                (c.w - c.measure(text).0) / 2,
                c.h / 2 - scale(10),
                text,
                p.dim,
            );
            return;
        };
        let right = c.w - scale(20);
        let top = scale(if compact { 76 } else { 57 });
        let bottom = c.h - scale(40);
        let span = (r.end - r.start).max(1);
        let units = unit(r.query.metric);
        let display = |v: f64| if units == "°F" { v * 1.8 + 32. } else { v };
        let peak = display(
            r.points
                .iter()
                .map(|a| a.peak)
                .fold(f64::NEG_INFINITY, f64::max),
        );
        let max = if units == "%" { 100. } else { peak.max(0.01) };
        let tick = |v: f64| {
            if max >= 100. || v == 0. {
                format!("{v:.0}")
            } else {
                format!("{v:.2}")
            }
        };
        let left = scale(28) + c.measure(&tick(max)).0;
        let x = |at: i64| left + ((at - r.start) * i64::from(right - left) / span) as i32;
        let y = |v: f64| bottom - ((bottom - top) as f64 * (v / max).clamp(0., 1.)) as i32;
        for i in 0..=4 {
            c.text_right(
                left - scale(8),
                top + (bottom - top) * i / 4 - scale(9),
                &tick(max * (4 - i) as f64 / 4.),
                p.dim,
            );
            c.fill(
                left,
                top + (bottom - top) * i / 4,
                right - left,
                1,
                p.divider,
            );
        }
        let mut total = 0.;
        let mut ms = 0;
        let mut hover = None;
        let mut prev = None;
        let archive_cutoff = history::now() - DAY;
        let tint = crate::gdi::blend(p.accent, p.panel, 0.32);
        let thick = scale(2);
        for a in &r.points {
            let px = x(a.at).min(right - thick);
            let py = y(display(a.avg));
            total += a.avg * a.ms as f64;
            ms += a.ms;
            let step = if a.at < archive_cutoff {
                r.step.max(60)
            } else {
                r.step
            };
            let width = (x(a.at + step).min(right) - px).max(1);
            if (top..=bottom).contains(&cursor.y) && (px..px + width).contains(&cursor.x) {
                hover = Some(a);
            }
            if let Some((session, end)) = prev {
                if session != a.session || a.at > end {
                    c.fill(px - 1, top, 1, bottom - top, p.dim);
                }
            }
            prev = Some((a.last_session, a.at + step * 2));
            c.fill(px, py, width, bottom - py, tint);
            c.fill(px, py, width, thick, p.accent);
            c.fill(px, y(display(a.peak)), width, thick, p.warn);
        }
        crate::with_monitor(|m| {
            for e in m.recorder.events() {
                let at = e.started as i64;
                if (r.start..=r.end).contains(&at) {
                    detail::marker(x(at), e);
                    c.fill(
                        x(at),
                        top - scale(5),
                        scale(2),
                        bottom - top + scale(5),
                        p.hot,
                    );
                }
            }
        });
        let (title, avg, high) = if let Some(a) = hover {
            c.fill(x(a.at), top, 1, bottom - top, p.text);
            (local(a.at), display(a.avg), display(a.peak))
        } else {
            (
                names()[r.query.metric].into(),
                display(total / ms as f64),
                peak,
            )
        };
        c.font(&bold);
        c.text(scale(20), scale(17), &title, p.text);
        c.font(&font);
        let value = |v: f64| {
            if units == " MiB/s" && v < 1. {
                format!("{:.1} KiB/s", v * 1024.)
            } else {
                format!("{v:.2}{units}")
            }
        };
        let high = format!("{}  {}", tr!("Peak", "Đỉnh"), value(high));
        let legend_y = scale(if compact { 44 } else { 18 });
        c.text_right(right, legend_y, &high, p.warn);
        c.text_right(
            right - c.measure(&high).0 - scale(20),
            legend_y,
            &format!("{}  {}", tr!("Average", "Trung bình"), value(avg)),
            p.accent,
        );
        c.text(left, bottom + scale(10), &local(r.start), p.dim);
        c.text_right(right, bottom + scale(10), &local(r.end), p.dim);
        if matches!(r.query.metric, 8 | 9 | 12 | 13) {
            let text = format!("≈ {:.1} MiB", total / 1000.);
            c.text(
                (c.w - c.measure(&text).0) / 2,
                bottom + scale(10),
                &text,
                p.dim,
            );
        }
    });
    c.release_font();
    c.blit(item.hDC);
}

#[cfg(test)]
pub(super) unsafe fn exercise() {
    use windows::Win32::Graphics::Gdi::*;
    assert!(std::env::var_os("joltmon_ISOLATED_CHILD").is_some());
    let capture = |name: &str| {
        let Some(dest) = std::env::var_os("JOLTMON_CAPTURE") else {
            return;
        };
        let mut rect = RECT::default();
        GetClientRect(WINDOW.get(), &mut rect).unwrap();
        let mut layer = crate::gdi::Layer::new(rect.right, rect.bottom).unwrap();
        let dc = layer.canvas().test_dc();
        SendMessageW(
            WINDOW.get(),
            WM_ERASEBKGND,
            Some(WPARAM(dc.0 as usize)),
            None,
        );
        let mut outer = RECT::default();
        GetWindowRect(WINDOW.get(), &mut outer).unwrap();
        let mut origin = POINT::default();
        let _ = ClientToScreen(WINDOW.get(), &mut origin);
        let _ = SetViewportOrgEx(dc, outer.left - origin.x, outer.top - origin.y, None);
        SendMessageW(
            WINDOW.get(),
            WM_PRINT,
            Some(WPARAM(dc.0 as usize)),
            Some(LPARAM((PRF_CLIENT | PRF_CHILDREN) as isize)),
        );
        let mut bytes = Vec::new();
        for p in layer.pixels().unwrap() {
            bytes.extend_from_slice(&p.to_le_bytes());
        }
        let file = std::path::PathBuf::from(dest)
            .join(format!("{name}-{}-{}.bgra", rect.right, rect.bottom));
        std::fs::write(file, bytes).unwrap();
    };
    capture("general");
    show_history();
    assert_eq!(page(), HISTORY);
    assert_eq!(send(DAYS, CB_GETCOUNT, 0, 0), 4);
    assert_eq!(index(DAYS), 3);
    for (slot, days) in [1, 7, 15, 30].into_iter().enumerate() {
        select_days(days);
        assert_eq!(index(DAYS), slot);
    }
    select_days(14);
    assert_eq!(send(DAYS, CB_GETCURSEL, 0, 0), -1);
    select_days(30);
    assert!(!history::recording());
    send(ON, BM_CLICK, 0, 0);
    assert!(history::recording());
    send(METRIC, CB_SETCURSEL, 2, 0);
    command(METRIC, CBN_SELCHANGE);
    crate::with_monitor(|m| history::tick(m, [None; 2])).unwrap();
    send(PAUSE, BM_CLICK, 0, 0);
    assert!(!history::recording());
    let until = Instant::now() + std::time::Duration::from_secs(5);
    loop {
        history::with(|s| s.poll());
        refresh(true);
        if history::with(|s| {
            s.report
                .as_ref()
                .is_some_and(|r| r.oldest.is_some() && !r.points.is_empty())
        }) {
            break;
        }
        assert!(Instant::now() < until);
        std::thread::yield_now();
    }
    let _ = UpdateWindow(WINDOW.get());
    let at = history::now();
    history::with(|s| {
        assert!(!s.config.apps);
        assert!(s.configure(
            history::Config {
                apps: true,
                ..s.config
            },
            false
        ));
        s.seed_example(at);
    });
    send(METRIC, CB_SETCURSEL, 0, 0);
    command(METRIC, CBN_SELCHANGE);
    let until = Instant::now() + std::time::Duration::from_secs(10);
    while !history::with(|s| {
        s.poll();
        s.report.as_ref().is_some_and(|r| r.ranking.len() == 3)
    }) {
        assert!(Instant::now() < until);
        std::thread::yield_now();
    }
    crate::MONITOR.with_borrow_mut(|m| {
        m.as_mut()
            .unwrap()
            .recorder
            .fixture_event((at - 450) as u64)
    });
    refresh(true);
    assert!(IsWindowVisible(control(DETAIL)).as_bool());
    capture("history");
    send(EVENTS, CB_SETCURSEL, 1, 0);
    command(EVENTS, CBN_SELCHANGE);
    assert_eq!(EVENT.get(), Some((901, (at - 450) as u64)));
    assert_eq!(index(METRIC), 0);
    capture("spike");
    crate::MONITOR.with_borrow_mut(|m| m.as_mut().unwrap().recorder.clear_events());
    history::with(|s| {
        assert!(s.configure(
            history::Config {
                apps: false,
                ..s.config
            },
            false
        ))
    });
    refresh(true);
    assert!(EVENT.get().is_none());
    assert!(!IsWindowVisible(control(DETAIL)).as_bool());
    send(PAUSE, BM_CLICK, 0, 0);
    assert!(history::recording());
    send(RANGE, CB_SETCURSEL, 6, 0);
    command(RANGE, CBN_SELCHANGE);
    assert!(IsWindowVisible(control(LENGTH)).as_bool());
    label(LENGTH, "120");
    send(APPLY, BM_CLICK, 0, 0);
    assert_eq!(span(), 7200);
    history::with(|s| {
        assert!(s.configure(
            history::Config {
                on: false,
                apps: false,
                paused: false,
                days: 30
            },
            true
        ))
    });
    history::shutdown();
    assert!(
        !std::path::PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap())
            .join(crate::identity::DATA_DIR)
            .join("history.db")
            .exists()
    );
    navigate(0);
}

//! Responsive dashboard with one or two columns and a persistent action bar.
//! Closes on focus loss or Esc.

mod disk;
mod sensors;
#[cfg(test)]
pub(crate) use sensors::{exercise_actions, exercise_sensors, measure_sensors};
use std::cell::Cell;

use windows::core::{w, Result, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::DWMWCP_ROUND;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::SystemInformation::GetTickCount64;
use windows::Win32::UI::WindowsAndMessaging::*;

use crate::gdi::{blend, px, round_corners, Canvas, Font};
use crate::metrics::{Monitor, Ring, ENGINE_LABELS};
use crate::{identity::DEV, with_monitor, POPUP};

const CLASS: PCWSTR = w!("joltmon.Popup");

use crate::overlay::{self, skin::Palette};

const COL_W: f32 = 300.0;
const GUTTER: f32 = 32.0;
const PAD: f32 = 16.0;

// This window lives for the whole session, even when hidden or between displays.
pub(crate) const TIMER_TICK: usize = 1;
pub(crate) const WM_REPOSITION: u32 = WM_APP + 7;

thread_local! {
    static SIZE_CACHE: Cell<Option<(LayoutKey, f32, i32)>> = const { Cell::new(None) };
    static BACK_BUFFER: Cell<Option<Canvas>> = const { Cell::new(None) };
    static OFFSET: Cell<i32> = const { Cell::new(0) };
    static MAX_SCROLL: Cell<i32> = const { Cell::new(0) };
    static SCROLL_DRAG: Cell<bool> = const { Cell::new(false) };
    static DRAW_SCALE: Cell<f32> = const { Cell::new(1.0) };
    static ANCHOR: Cell<HWND> = Cell::new(HWND::default());
    static HIDDEN_AT: Cell<u64> = const { Cell::new(0) };
}

pub unsafe fn create(hinst: HINSTANCE) -> Result<HWND> {
    let wc = WNDCLASSEXW {
        cbSize: size_of::<WNDCLASSEXW>() as u32,
        lpfnWndProc: Some(wndproc),
        hInstance: hinst,
        hCursor: LoadCursorW(None, IDC_ARROW)?,
        lpszClassName: CLASS,
        ..Default::default()
    };
    RegisterClassExW(&wc);
    let hwnd = CreateWindowExW(
        if DEV {
            WS_EX_APPWINDOW
        } else {
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW
        },
        CLASS,
        crate::identity::NAME,
        if DEV {
            WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX
        } else {
            WS_POPUP
        },
        0,
        0,
        10,
        10,
        None,
        None,
        Some(hinst),
        None,
    )?;
    round_corners(hwnd, DWMWCP_ROUND);
    if SetTimer(Some(hwnd), TIMER_TICK, 1000, None) == 0 {
        let error = windows::core::Error::from_thread();
        let _ = DestroyWindow(hwnd);
        return Err(error);
    }
    Ok(hwnd)
}

pub fn detach(bar: HWND) {
    if ANCHOR.get() == bar {
        close();
        ANCHOR.set(HWND::default());
    }
}

pub fn toggle(bar: HWND) {
    overlay::welcome::dismiss();
    let p = POPUP.get();
    unsafe {
        if ANCHOR.get() == bar {
            if IsWindowVisible(p).as_bool() {
                hide(p);
                return;
            }
            // A click can first deactivate the panel. Debounce only the same bar.
            if GetTickCount64().saturating_sub(HIDDEN_AT.get()) < 250 {
                return;
            }
        }
        open_bar(p, bar);
    }
}

/// Open the dashboard from a notification without closing it when already open.
pub(crate) fn present_for(bar: HWND) {
    let p = POPUP.get();
    unsafe {
        if IsWindowVisible(p).as_bool() {
            return;
        }
    }
    overlay::welcome::dismiss();
    unsafe { open_bar(p, bar) };
}

unsafe fn open_bar(p: HWND, bar: HWND) {
    OFFSET.set(0);
    sensors::reset();
    ANCHOR.set(bar);
    place(p);
    let _ = InvalidateRect(Some(p), None, false);
    let _ = ShowWindow(p, SW_SHOW);
    let _ = SetForegroundWindow(p);
}

/// Close if open (the menu hangs off this window, so it must not stay on top of it).
pub fn close() {
    if DEV {
        return;
    }
    let p = POPUP.get();
    unsafe {
        if IsWindowVisible(p).as_bool() {
            hide(p);
        }
    }
}

/// Called every second: refresh if open.
pub fn refresh() {
    let p = POPUP.get();
    unsafe {
        if IsWindowVisible(p).as_bool() && !IsIconic(p).as_bool() {
            place(p);
            let _ = InvalidateRect(Some(p), None, false);
        }
    }
}

unsafe fn hide(p: HWND) {
    BACK_BUFFER.set(None);
    disk::clear();
    SCROLL_DRAG.set(false);
    sensors::reset();
    let _ = ShowWindow(p, SW_HIDE);
    HIDDEN_AT.set(GetTickCount64());
}

fn scale() -> f32 {
    unsafe { overlay::anchor_dpi(ANCHOR.get()) as f32 / 96.0 }
}

fn width(s: f32) -> i32 {
    px(2.0 * PAD + 2.0 * COL_W + GUTTER, s)
}

fn responsive_width(available: i32, s: f32) -> i32 {
    if available >= width(s) {
        width(s)
    } else {
        available.min(px(428., s))
    }
}

fn scroll(delta: i32) {
    OFFSET.set(
        OFFSET
            .get()
            .saturating_add(delta)
            .clamp(0, MAX_SCROLL.get()),
    );
    unsafe {
        let _ = InvalidateRect(Some(POPUP.get()), None, false);
    }
}

fn scroll_geometry(height: i32, s: f32) -> (i32, i32, i32) {
    let top = px(6., s);
    let bottom = (height - px(56., s) - px(6., s)).max(top + 1);
    let track = (bottom - top).max(1);
    let thumb = ((track as f32 * track as f32 / (track + MAX_SCROLL.get()) as f32) as i32)
        .max(px(22., s))
        .min(track);
    let travel = (track - thumb).max(1);
    let y =
        top + (travel as f32 * OFFSET.get() as f32 / MAX_SCROLL.get().max(1) as f32).round() as i32;
    (y, thumb, travel)
}

unsafe fn drag(hwnd: HWND, lp: LPARAM, start: bool) -> bool {
    if MAX_SCROLL.get() == 0 || sensors::expanded() {
        return false;
    }
    let mut rect = RECT::default();
    let _ = GetClientRect(hwnd, &mut rect);
    let s = DRAW_SCALE.get();
    let y = (lp.0 >> 16) as i16 as i32;
    if start {
        if (lp.0 as i16 as i32) < rect.right - px(13., s)
            || y < px(6., s)
            || y >= rect.bottom - px(56., s)
        {
            return false;
        }
        SCROLL_DRAG.set(true);
        windows::Win32::UI::Input::KeyboardAndMouse::SetCapture(hwnd);
    }
    let (_, thumb, travel) = scroll_geometry(rect.bottom, s);
    let next =
        ((y - px(6., s) - thumb / 2) as f32 * MAX_SCROLL.get() as f32 / travel as f32) as i32;
    scroll(next.saturating_sub(OFFSET.get()));
    true
}

/// Keep the dashboard inside the work area, beside a vertical taskbar or above/below a horizontal one.
// A one-pixel measurement pass is only needed when a section changes height.
// The cache holds counts and dimensions, never names, samples or click targets.
#[derive(Clone, Copy, PartialEq)]
struct LayoutKey {
    width: i32,
    available_height: i32,
    scale: f32,
    flags: u32,
    details: bool,
    cores: usize,
    gpus: usize,
    engine_sections: usize,
    sensor_rows: usize,
    engine_rows: usize,
    battery: bool,
    battery_activity: bool,
    recorder: bool,
    events: usize,
    selected_event: Option<(u64, usize)>,
    thermal_rows: usize,
    temperature_report: bool,
}

impl LayoutKey {
    fn new(m: &Monitor, width: i32, available_height: i32, scale: f32) -> Self {
        use crate::features::{self, enabled, BATTERY, POWER, TEMPERATURE};
        let details = sensors::expanded();
        let engine_rows = m
            .snap
            .gpus
            .iter()
            .map(|gpu| {
                if details {
                    gpu.engines.len().div_ceil(3)
                } else {
                    0
                }
            })
            .sum();
        Self {
            width,
            available_height,
            scale,
            flags: features::flags(),
            details,
            cores: m.snap.cores.len(),
            gpus: m.snap.gpus.len(),
            engine_sections: m.snap.gpus.iter().filter(|g| !g.engines.is_empty()).count(),
            engine_rows,
            sensor_rows: if details {
                sensors::row_count(&m.sensors)
            } else {
                0
            },
            battery: !details
                && enabled(POWER)
                && features::provider(BATTERY)
                && m.sensors.battery_text() != "—",
            battery_activity: !details
                && features::enabled(features::RECORDER)
                && enabled(POWER)
                && features::provider(BATTERY)
                && m.sensors.battery_info().is_some(),
            recorder: !details && features::enabled(features::RECORDER),
            events: m.recorder.events().len(),
            selected_event: sensors::selected_event().and_then(|id| {
                m.recorder
                    .events()
                    .iter()
                    .take(3)
                    .find(|e| e.id == id)
                    .map(|e| (id, e.contributors(3).len()))
            }),
            temperature_report: !details && m.sensors.temperature_report_available(),
            thermal_rows: if !details && enabled(TEMPERATURE) {
                m.sensors.dashboard_temperatures(&m.cpu_name).len()
            } else {
                0
            },
        }
    }

    fn size(self, measure: impl Fn(f32) -> i32) -> (f32, i32) {
        if let Some((key, scale, h)) = SIZE_CACHE.get() {
            if key == self {
                return (scale, h);
            }
        }
        let mut scale = self.scale;
        let mut h = measure(scale);
        if self.details && h > self.available_height {
            scale *= self.available_height as f32 / h as f32 * 0.97;
            h = measure(scale);
        }
        SIZE_CACHE.set(Some((self, scale, h)));
        (scale, h)
    }
}

unsafe fn place(p: HWND) {
    if crate::features::enabled(crate::features::DISK_SPACE) && !sensors::expanded() {
        disk::refresh(GetTickCount64());
    }
    if DEV {
        return place_preview(p);
    }
    let a = overlay::anchor_screen_rect(ANCHOR.get());
    let mut mi = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    let _ = GetMonitorInfoW(MonitorFromRect(&a, MONITOR_DEFAULTTONEAREST), &mut mi);
    let work = mi.rcWork;
    let s = scale();
    let gap = px(8.0, s);
    let available_w = (work.right - work.left - 2 * gap).max(1);
    let side = overlay::side_anchor(ANCHOR.get());
    let below = side.is_none() && a.bottom - mi.rcMonitor.top < mi.rcMonitor.bottom - a.top;
    let top = if below {
        work.top.max(a.bottom)
    } else {
        work.top
    };
    let bottom = if side.is_some() || below {
        work.bottom
    } else {
        a.top.min(work.bottom)
    };
    let available_h = (bottom - top - 2 * gap).max(1);
    let (w, h) = dashboard_size(available_w, available_h, s);
    let mon = mi.rcMonitor;
    let x = if let Some(tray) = side {
        if tray.left - mon.left < mon.right - tray.right {
            tray.right + gap
        } else {
            tray.left - w - gap
        }
    } else if a.left - mon.left < mon.right - a.right {
        a.left
    } else {
        a.right - w
    };
    let x = x.min(work.right - w - gap).max(work.left + gap);
    let y = if side.is_some() {
        (a.bottom - h).min(work.bottom - h - gap)
    } else if below {
        top + gap
    } else {
        bottom - h - gap
    };
    let y = y.max(work.top + gap);
    let mut current = RECT::default();
    let desired = RECT {
        left: x,
        top: y,
        right: x + w,
        bottom: y + h,
    };
    if !IsWindowVisible(p).as_bool()
        || GetWindowRect(p, &mut current).is_err()
        || current != desired
    {
        let _ = SetWindowPos(p, Some(HWND_TOPMOST), x, y, w, h, SWP_NOACTIVATE);
    }
}

fn dashboard_size(available_w: i32, available_h: i32, s: f32) -> (i32, i32) {
    // Keep text at system size. Flow into a single column before scaling down.
    let w = responsive_width(available_w, s);
    let s = s.min(w as f32 / (COL_W + 2. * PAD));
    let (s, mut h) = with_monitor(|m| {
        LayoutKey::new(m, w, available_h, s)
            .size(|scale| draw_with_limit(&Canvas::new(w, 1), scale, m, available_h))
    })
    .unwrap_or((s, px(200., s)));
    MAX_SCROLL.set((h - available_h).max(0));
    OFFSET.set(OFFSET.get().min(MAX_SCROLL.get()));
    h = h.min(available_h);
    DRAW_SCALE.set(s);
    (w, h)
}

/// Give the same dashboard a normal movable frame without reserving taskbar space.
unsafe fn place_preview(p: HWND) {
    use windows::Win32::UI::HiDpi::{AdjustWindowRectExForDpi, GetDpiForWindow};
    let mut mi = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    if !GetMonitorInfoW(MonitorFromWindow(p, MONITOR_DEFAULTTONEAREST), &mut mi).as_bool() {
        return;
    }
    let work = mi.rcWork;
    let dpi = GetDpiForWindow(p);
    let s = dpi as f32 / 96.;
    let mut frame = RECT::default();
    let _ = AdjustWindowRectExForDpi(
        &mut frame,
        WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX,
        false,
        WS_EX_APPWINDOW,
        dpi,
    );
    let border = frame.right - frame.left;
    let chrome = frame.bottom - frame.top;
    let gap = px(16., s);
    let (w, h) = dashboard_size(
        (work.right - work.left - border - gap).max(1),
        (work.bottom - work.top - chrome - gap).max(1),
        s,
    );
    let (w, h) = (w + border, h + chrome);
    let mut r = RECT::default();
    let _ = GetWindowRect(p, &mut r);
    let (x, y) = if IsWindowVisible(p).as_bool() {
        (
            r.left.max(work.left).min(work.right - w),
            r.top.max(work.top).min(work.bottom - h),
        )
    } else {
        (
            (work.left + work.right - w) / 2,
            (work.top + work.bottom - h) / 2,
        )
    };
    if (r.left, r.top, r.right - r.left, r.bottom - r.top) != (x, y, w, h) {
        let _ = SetWindowPos(p, None, x, y, w, h, SWP_NOACTIVATE | SWP_NOZORDER);
    }
}

unsafe fn paint(hwnd: HWND) {
    let mut ps = PAINTSTRUCT::default();
    let hdc = BeginPaint(hwnd, &mut ps);
    let mut rc = RECT::default();
    let _ = GetClientRect(hwnd, &mut rc);
    let c = BACK_BUFFER
        .take()
        .filter(|c| c.w == rc.right && c.h == rc.bottom)
        .unwrap_or_else(|| Canvas::new(rc.right, rc.bottom));
    with_monitor(|m| draw(&c, DRAW_SCALE.get(), m));
    c.blit(hdc);
    if IsWindowVisible(hwnd).as_bool() {
        BACK_BUFFER.set(Some(c));
    }
    let _ = EndPaint(hwnd, &ps);
}

/// Draw all content and return the height needed. Call with a 1px-tall canvas to measure.
fn draw(c: &Canvas, s: f32, m: &Monitor) -> i32 {
    draw_with_limit(c, s, m, if c.h == 1 { i32::MAX } else { c.h })
}

fn draw_with_limit(c: &Canvas, s: f32, m: &Monitor, available_height: i32) -> i32 {
    let profile = overlay::profile(ANCHOR.get());
    let colors = Palette::surface(profile);
    let snap = &m.snap;
    c.fill(0, 0, c.w, c.h, colors.bg);
    let pad = px(PAD, s);
    let narrow = c.w < width(s);
    let col_w = if narrow { c.w - 2 * pad } else { px(COL_W, s) };
    let thermal_limit = snap.cpu_limited
        && m.sensors.temperature_samples(&m.cpu_name)[0].is_some_and(|cpu| {
            crate::sensors::heat_level(cpu.celsius, cpu.rated, profile.limits[5]) >= 1
        });
    let mut d = Doc::new(c, s, pad, col_w, colors);

    if sensors::expanded() {
        return sensors::details(&mut d, m, pad, available_height);
    }
    let offset = if c.h > 1 { OFFSET.get() } else { 0 };
    let origin = pad - offset;
    d.y = origin;
    sensors::begin_dashboard(&d);
    // Left column
    let cpu = if snap.utility {
        tr!("CPU · Utility", "CPU · Hiệu năng")
    } else {
        "CPU"
    };
    let cpu_top = d.y;
    d.load_header(
        Section::Cpu,
        cpu,
        snap.cpu,
        snap.cpu_pending,
        profile.limits[0],
    );
    let ghz = if snap.cpu_mhz > 0.0 {
        format!("{:.2} GHz", snap.cpu_mhz / 1000.0)
    } else {
        String::new()
    };
    let cpu_name = m
        .cpu_name
        .split_once(" w/ Radeon")
        .map_or(m.cpu_name.as_str(), |v| v.0);
    d.line(cpu_name, &ghz);
    let perf = match (snap.cpu_perf, snap.cpu_limited) {
        (Some(p), true) => format!(
            "{} · {p:.0}% {}",
            if thermal_limit {
                tr!("Thermal or power limit", "Giới hạn nhiệt hoặc nguồn")
            } else {
                tr!("Below nominal under load", "Dưới mức danh định khi tải")
            },
            tr!("of nominal", "so với danh định")
        ),
        (Some(p), false) => format!("{p:.0}% {}", tr!("of nominal", "so với danh định")),
        _ => "—".into(),
    };
    d.line(tr!("Performance", "Hiệu năng"), &perf);
    d.spark(&m.cpu_hist, colors.accent, None);
    if !snap.cores.is_empty() {
        d.cores(&snap.cores);
    }
    sensors::investigate(&d, d.x, cpu_top, d.w, d.y - cpu_top, 2);
    for (i, g) in snap.gpus.iter().enumerate() {
        d.divider();
        let title = if snap.gpus.len() > 1 {
            format!("GPU {i}")
        } else {
            "GPU".into()
        };
        let gpu_top = d.y;
        d.load_header(
            Section::Gpu,
            &title,
            g.util,
            snap.gpu_pending,
            profile.limits[1],
        );
        d.line(&g.name, "");
        let vram = g.vram_pct();
        let (usage, level) = status(vram, false, profile.limits[2]);
        let label = if level.is_some() {
            format!("VRAM · {usage}")
        } else {
            "VRAM".into()
        };
        d.line(&label, &capacity(g.vram_used, Some(g.vram_total)));
        let color = match level {
            Some(level) if level > 0 => colors.load_color(level),
            _ => colors.gpu,
        };
        d.thin_bar(vram, color);
        d.line(
            tr!("Shared memory", "Bộ nhớ dùng chung"),
            &size_text(g.shared_used),
        );
        if !narrow {
            d.spark(
                &m.gpu_hist[i],
                colors.gpu,
                Some((&m.vram_hist[i], colors.vram)),
            );
        }
        sensors::investigate(&d, d.x, gpu_top, d.w, d.y - gpu_top, 6);
    }
    let ram_top = d.y;
    d.divider();
    d.load_header(
        Section::Ram,
        "RAM",
        snap.ram_pct(),
        false,
        profile.limits[3],
    );
    d.line(
        tr!("In use", "Đang dùng"),
        &capacity(snap.ram.map(|v| v.0), snap.ram.map(|v| v.1)),
    );
    if narrow {
        d.thin_bar(snap.ram_pct(), colors.ram);
    } else {
        d.line(
            tr!("Available", "Còn trống"),
            &size_text(snap.ram.map(|(used, total)| total - used)),
        );
        d.spark(&m.ram_hist, colors.ram, None);
    }
    sensors::investigate(&d, d.x, ram_top, d.w, d.y - ram_top, 3);
    if crate::features::enabled(crate::features::DISK_SPACE) {
        d.divider();
        disk::draw(&mut d);
    }
    let left_h = d.y;
    if !narrow {
        d.x = pad + col_w + px(GUTTER, s);
        d.y = origin;
    } else {
        d.divider();
    }
    let sensors = crate::features::enabled(crate::features::SENSORS);
    d.section(Section::Symbol("\u{e770}"), tr!("System", "Hệ thống"), 0);
    d.line(
        tr!("Processes", "Tiến trình"),
        &snap
            .processes
            .map_or_else(|| "—".into(), |n| thousands(n as u64)),
    );
    d.line(tr!("Uptime", "Thời gian chạy"), &uptime(snap.uptime_s));
    if let Some((used, limit)) = snap.commit {
        let percent = if limit > 0 {
            used as f64 / limit as f64 * 100.0
        } else {
            0.0
        };
        d.line(
            tr!("Commit charge", "Bộ nhớ ảo"),
            &format!(
                "{:.1} / {:.1} GiB ({percent:.0}%)",
                used as f64 / 1073741824.0,
                limit as f64 / 1073741824.0
            ),
        );
    } else {
        d.line(tr!("Commit charge", "Bộ nhớ ảo"), "—");
    }
    let disk = &snap.disk;
    if disk.active.is_some() || disk.queue.is_some() || disk.latency_ms.is_some() {
        let mut parts = Vec::new();
        if let Some(v) = disk.active {
            parts.push(format!("{v:.0}%"));
        }
        if let Some(v) = disk.queue {
            parts.push(format!("{} {v:.1}", tr!("queue", "hàng đợi")));
        }
        if let Some(v) = disk.latency_ms {
            parts.push(format!("{v:.1} ms"));
        }
        d.line(tr!("Disk activity", "Hoạt động đĩa"), &parts.join(" · "));
    } else {
        d.line(tr!("Disk activity", "Hoạt động đĩa"), "—");
    }
    if sensors {
        sensors::summary(&mut d, m, profile.limits[5]);
    }
    if crate::features::enabled(crate::features::NETWORK) {
        d.divider();
        let network = tr!("Network", "Mạng");
        d.c.font(&d.title);
        let space = d.w - d.c.measure(network).0 - d.p(40.);
        d.c.font(&d.body);
        let w = d.c.measure(m.network.name()).0.min(space);
        d.c.text_fit(
            d.x + d.w - w,
            d.y + d.p(5.),
            w,
            d.p(20.),
            m.network.name(),
            colors.dim,
        );
        d.section(Section::Symbol("\u{e701}"), network, w);
        d.line(tr!("↑ Upload", "↑ Tải lên"), &m.network.rate(true));
        d.line(tr!("↓ Download", "↓ Tải xuống"), &m.network.rate(false));
    }
    sensors::recorder_summary(&mut d, m);
    if sensors::has_details(m) {
        d.divider();
    }
    let more_y = d.y;
    if sensors::has_details(m) {
        d.y += d.p(30.);
    }
    // Only the text column needs space for the pinned actions.
    let actions_h = d.p(56.);
    let height = left_h.max(d.y + actions_h) + offset + d.p(12.);
    if c.h > 1 {
        let footer = c.h - actions_h;
        if !narrow {
            c.fill(
                pad + col_w + d.p(GUTTER / 2.),
                pad,
                d.p(1.).max(1),
                c.h - 2 * pad,
                colors.divider,
            );
        }
        sensors::dashboard(&mut d, footer, more_y, m);
        sensors::flush_investigate();
        if MAX_SCROLL.get() > 0 {
            let (y, h, _) = scroll_geometry(c.h, s);
            c.fill(c.w - d.p(7.), y, d.p(4.), h, colors.dim);
        }
    }
    height
}

/// Line-by-line drawing cursor within a column.
enum Section {
    Cpu,
    Gpu,
    Ram,
    Temperature,
    Symbol(&'static str),
}

const ROW_HEIGHT: f32 = 21.;

struct Doc<'a> {
    c: &'a Canvas,
    colors: Palette,
    s: f32,
    x: i32,
    y: i32,
    w: i32,
    title: Font,
    icons: Font,
    big: Font,
    body: Font,
}

impl<'a> Doc<'a> {
    fn new(c: &'a Canvas, s: f32, pad: i32, w: i32, colors: Palette) -> Self {
        Self {
            c,
            colors,
            s,
            x: pad,
            y: pad,
            w,
            title: Font::new(px(15.0, s), 600),
            icons: Font::with_face(px(17., s), 400, "Segoe MDL2 Assets"),
            big: Font::new(px(20.0, s), 700),
            body: Font::new(px(13.5, s), 400),
        }
    }

    fn p(&self, v: f32) -> i32 {
        px(v, self.s)
    }

    fn load_header(
        &mut self,
        icon: Section,
        label: &str,
        value: Option<f32>,
        pending: bool,
        limits: overlay::displays::Limits,
    ) {
        let (text, level) = status(value, pending, limits);
        let color = match level {
            None => self.colors.dim,
            Some(level) => self.colors.load_color(level),
        };
        self.header(icon, label, &text, color);
    }

    fn header(&mut self, icon: Section, label: &str, value: &str, color: COLORREF) {
        self.c.font(&self.big);
        let w = self.c.measure(value).0;
        self.c.text_right(self.x + self.w, self.y, value, color);
        self.section(icon, label, w);
    }

    fn section(&mut self, icon: Section, label: &str, reserved: i32) {
        let tint = match icon {
            Section::Gpu => self.colors.gpu,
            Section::Ram => self.colors.ram,
            _ => self.colors.accent,
        };
        let x = self.x;
        let y = self.y + self.p(4.);
        let block = |l, t, r, b, color| {
            self.c.fill(
                x + self.p(l),
                y + self.p(t),
                self.p(r) - self.p(l),
                self.p(b) - self.p(t),
                color,
            );
        };
        match icon {
            Section::Cpu => {
                for n in [4., 8., 12.] {
                    block(n, 0., n + 2., 18., tint);
                    block(0., n, 18., n + 2., tint);
                }
                block(2., 2., 16., 16., tint);
                block(4., 4., 14., 14., self.colors.bg);
            }
            Section::Ram => {
                block(0., 3., 19., 15., tint);
                block(1., 4., 18., 13., self.colors.bg);
                for n in [3., 8., 13.] {
                    block(n, 6., n + 3., 11., tint);
                }
                block(9., 13., 10., 15., self.colors.bg);
            }
            Section::Temperature => {
                block(7., 1., 12., 14., tint);
                block(8., 2., 11., 10., self.colors.bg);
                let circle = |inset, color| {
                    self.c.rounded(
                        RECT {
                            left: x + self.p(5.) + inset,
                            top: y + self.p(9.) + inset,
                            right: x + self.p(14.) - inset,
                            bottom: y + self.p(18.) - inset,
                        },
                        self.p(5.),
                        color,
                    );
                };
                circle(0, tint);
                circle(self.p(2.), self.colors.bg);
                block(9., 6., 10., 15., tint);
            }
            Section::Gpu => self.symbol("\u{e7f4}", tint),
            Section::Symbol(glyph) => self.symbol(glyph, tint),
        }
        self.c.font(&self.title);
        let indent = self.p(26.);
        self.c.text_fit(
            x + indent,
            y,
            self.w - reserved - indent - self.p(6.),
            self.p(22.),
            label,
            self.colors.text,
        );
        self.y += self.p(30.);
    }

    fn symbol(&self, glyph: &str, color: COLORREF) {
        self.c.font(&self.icons);
        self.c.text(self.x, self.y + self.p(5.), glyph, color);
    }

    /// Dim label on the left, bright value on the right.
    fn line(&mut self, left: &str, right: &str) {
        self.c.font(&self.body);
        let gap = self.p(8.);
        let rw = self.c.measure(right).0.min(self.w - self.p(76.));
        let lw = if right.is_empty() {
            self.w
        } else {
            self.w - rw - gap
        };
        let h = self.p(ROW_HEIGHT);
        self.c
            .text_fit(self.x, self.y, lw, h, left, self.colors.dim);
        if !right.is_empty() {
            self.c
                .text_fit(self.x + self.w - rw, self.y, rw, h, right, self.colors.text);
        }
        self.y += h;
    }

    fn thin_bar(&mut self, v: Option<f32>, color: COLORREF) {
        if let Some(v) = v {
            self.c.bar(
                (self.x, self.y + self.p(2.0), self.w, self.p(6.0)),
                v,
                color,
                self.colors.track,
            );
        }
        self.y += self.p(14.0);
    }

    fn spark(&mut self, data: &Ring, color: COLORREF, second: Option<(&Ring, COLORREF)>) {
        let (y, h) = (self.y + self.p(6.0), self.p(36.0));
        let surface = if self.colors.contrast {
            self.colors.bg
        } else {
            blend(color, self.colors.bg, 0.035)
        };
        self.c.fill(self.x, y, self.w, h, surface);
        let thick = self.p(1.5);
        let bounds = (self.x, y, self.w, h);
        self.c.spark(
            bounds,
            data,
            color,
            Some(blend(color, surface, 0.17)),
            thick,
        );
        if let Some((d2, c2)) = second {
            self.c.spark(bounds, d2, c2, None, thick);
        }
        self.y = y + h + self.p(8.0);
    }

    /// One vertical bar per CPU thread, wrapping to more rows when there are many.
    fn cores(&mut self, cores: &[f32]) {
        let n = cores.len();
        if n == 0 {
            return;
        }
        let gap = self.p(2.0).max(1);
        let per_row = (((self.w + gap) / (self.p(6.0) + gap)).max(1) as usize).min(n);
        let rows = n.div_ceil(per_row);
        let bw = (self.w - gap * (per_row as i32 - 1)) / per_row as i32;
        let bh = if rows == 1 {
            self.p(28.0)
        } else {
            self.p(18.0)
        };
        for (i, &v) in cores.iter().enumerate() {
            let bx = self.x + (i % per_row) as i32 * (bw + gap);
            let by = self.y + (i / per_row) as i32 * (bh + gap);
            self.c.fill(bx, by, bw, bh, self.colors.track);
            let fh = (bh as f32 * v / 100.0).round() as i32;
            self.c.fill(bx, by + bh - fh, bw, fh, self.colors.accent);
        }
        self.y += rows as i32 * (bh + gap) + self.p(2.0);
    }

    fn divider(&mut self) {
        self.y += self.p(7.0);
        self.c.fill(
            self.x,
            self.y,
            self.w,
            self.p(1.0).max(1),
            self.colors.divider,
        );
        self.y += self.p(9.0);
    }
}

impl Drop for Doc<'_> {
    // Deselect Doc's fonts before they are deleted (DeleteObject fails on a selected font)
    fn drop(&mut self) {
        self.c.release_font();
    }
}

fn missing(pending: bool) -> &'static str {
    if pending {
        "…"
    } else {
        "—"
    }
}

fn status(
    value: Option<f32>,
    pending: bool,
    limits: overlay::displays::Limits,
) -> (String, Option<u8>) {
    let Some(value) = value else {
        return (missing(pending).into(), None);
    };
    let level = limits.level(value as f64);
    (load_status(value, level), Some(level))
}

fn size_text(bytes: Option<u64>) -> String {
    bytes.map_or_else(|| "—".into(), |n| format!("{} GiB", gb(n)))
}

fn capacity(used: Option<u64>, total: Option<u64>) -> String {
    match total {
        Some(total) if total > 0 => format!(
            "{} / {} GiB",
            used.map_or_else(|| "—".into(), gb),
            gb(total)
        ),
        _ => size_text(used),
    }
}

fn load_status(v: f32, level: u8) -> String {
    let label = if level == 2 {
        tr!("High", "Cao")
    } else if level == 1 {
        tr!("Elevated", "Tăng")
    } else {
        return pct(v);
    };
    format!("{label} · {}", pct(v))
}

fn pct(v: f32) -> String {
    format!("{v:.0}%")
}

fn gb(bytes: u64) -> String {
    format!("{:.1}", bytes as f64 / (1u64 << 30) as f64)
}

fn thousands(n: u64) -> String {
    let s = n.to_string();
    let sep = tr!(',', '.');
    let mut out = String::new();
    for (i, ch) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(sep);
        }
        out.push(ch);
    }
    out
}

fn uptime(secs: u64) -> String {
    let (d, h, m, s) = (secs / 86400, secs / 3600 % 24, secs / 60 % 60, secs % 60);
    if d > 0 {
        let days = tr!(if d == 1 { "day" } else { "days" }, "ngày");
        format!("{d} {days} {h:02}:{m:02}:{s:02}")
    } else {
        format!("{h:02}:{m:02}:{s:02}")
    }
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    crate::icon::handle(hwnd, msg, wp);
    match msg {
        WM_TIMER if wp.0 == TIMER_TICK => crate::tick(),
        m if overlay::taskbar_created(m) => {
            // Explorer forgot the tray icon too. Restore it once per session,
            // independently of how many taskbars are being recreated.
            overlay::alerts::shutdown();
            overlay::alerts::tick();
        }
        WM_REPOSITION => {
            if let Some(reorder_only) = crate::REPOSITION.take() {
                overlay::reposition(reorder_only);
            }
        }
        // Alt+F4 closes the panel, but its window must keep the session timer.
        WM_CLOSE if DEV => overlay::quit(),
        WM_CLOSE => hide(hwnd),
        WM_DISPLAYCHANGE | WM_DEVICECHANGE | WM_POWERBROADCAST => {
            let resume = msg == WM_POWERBROADCAST
                && matches!(wp.0 as u32, PBT_APMRESUMEAUTOMATIC | PBT_APMRESUMESUSPEND);
            if resume || msg == WM_DISPLAYCHANGE {
                BACK_BUFFER.set(None);
                SIZE_CACHE.set(None);
            }
            if resume {
                disk::clear();
            }
            crate::MONITOR.with(|m| {
                if let Ok(mut m) = m.try_borrow_mut() {
                    if let Some(m) = m.as_mut() {
                        if resume {
                            m.resume();
                        } else if msg != WM_POWERBROADCAST {
                            m.devices_changed();
                        }
                    }
                }
            });
            overlay::reload_displays();
            return DefWindowProcW(hwnd, msg, wp, lp);
        }
        overlay::alerts::CALLBACK => {
            overlay::alerts::callback(lp);
        }
        WM_HOTKEY => overlay::keyboard_menu(),
        WM_SYSCOLORCHANGE | WM_THEMECHANGED | WM_SETTINGCHANGE | WM_DWMCOLORIZATIONCOLORCHANGED => {
            overlay::skin::invalidate();
            overlay::redraw();
            refresh();
        }
        WM_PAINT => paint(hwnd),
        WM_ERASEBKGND => return LRESULT(1),
        WM_ACTIVATE if !DEV && (wp.0 & 0xffff) as u32 == WA_INACTIVE => hide(hwnd),
        WM_KEYDOWN if sensors::keyboard(wp, lp) => (),
        WM_KEYDOWN if !DEV && wp.0 == 27 => hide(hwnd),
        WM_LBUTTONDOWN if drag(hwnd, lp, true) => (),
        WM_MOUSEMOVE if SCROLL_DRAG.get() => {
            drag(hwnd, lp, false);
        }
        WM_LBUTTONUP if SCROLL_DRAG.replace(false) => {
            let _ = windows::Win32::UI::Input::KeyboardAndMouse::ReleaseCapture();
        }
        WM_CAPTURECHANGED => SCROLL_DRAG.set(false),
        WM_LBUTTONDOWN => sensors::press(lp),
        WM_LBUTTONUP => sensors::click(lp),
        WM_MOUSEMOVE if sensors::interactive(lp) => {
            if let Ok(cursor) = LoadCursorW(None, IDC_HAND) {
                SetCursor(Some(cursor));
            }
        }
        WM_MOUSEWHEEL if sensors::expanded() => sensors::wheel(wp),
        WM_MOUSEWHEEL => scroll(-((wp.0 >> 16) as i16 as i32) * px(54., DRAW_SCALE.get()) / 120),
        WM_KEYDOWN if !sensors::expanded() => match wp.0 {
            38 => scroll(-px(36., DRAW_SCALE.get())),
            40 => scroll(px(36., DRAW_SCALE.get())),
            33 => scroll(-px(200., DRAW_SCALE.get())),
            34 => scroll(px(200., DRAW_SCALE.get())),
            36 => scroll(i32::MIN),
            35 => scroll(i32::MAX),
            _ => return DefWindowProcW(hwnd, msg, wp, lp),
        },
        _ => return DefWindowProcW(hwnd, msg, wp, lp),
    }
    LRESULT(0)
}

/// Only called on the isolated test desktop with a fresh profile.
#[cfg(test)]
pub(crate) fn preview_monitor() -> Monitor {
    let mut m = Monitor::new();
    m.cpu_name = "Desktop processor".into();
    m.snap.cpu = Some(18.);
    m.snap.cpu_mhz = 3700.;
    m.snap.cpu_perf = Some(95.);
    m.snap.gpus = vec![crate::metrics::GpuStat {
        name: "Discrete graphics".into(),
        util: Some(11.),
        vram_used: Some(2 << 30),
        vram_total: 8 << 30,
        shared_used: Some(1 << 29),
        ..Default::default()
    }];
    m.snap.main_gpu = Some(0);
    m.snap.ram = Some((14 << 30, 24 << 30));
    m.snap.processes = Some(125);
    m.snap.uptime_s = 13223;
    m.snap.commit = Some((21 << 30, 42 << 30));
    m.snap.disk.active = Some(1.4);
    m.gpu_hist = vec![Ring::new()];
    m.vram_hist = vec![Ring::new()];
    for i in 0..60 {
        let wave = (i as f32 / 3.).sin() * 4.;
        let spike = (7. - (i as f32 - 37.).abs()).max(0.);
        m.cpu_hist
            .push_back(18. + wave + spike * 6. + (i % 5) as f32);
        m.ram_hist.push_back(52. + i as f32 / 10. + spike * 2.);
        m.gpu_hist[0].push_back(11. + wave + spike * 4.);
        m.vram_hist[0].push_back(25. + spike);
    }
    m.network.fixture();
    m.sensors.fixture();
    m
}

#[cfg(test)]
pub(crate) fn capture_dashboard() {
    let Some(dest) = std::env::var_os("JOLTMON_CAPTURE") else {
        return;
    };
    let m = preview_monitor();
    for (w, s) in [(664, 1.), (415, 1.25), (830, 1.25), (996, 1.5)] {
        let h = draw(&Canvas::new(w, 1), s, &m);
        let mut layer = crate::gdi::Layer::new(w, h).unwrap();
        assert_eq!(draw(layer.canvas(), s, &m), h);
        let mut bytes = Vec::new();
        for p in layer.pixels().unwrap() {
            bytes.extend_from_slice(&p.to_le_bytes());
        }
        let path = std::path::PathBuf::from(&dest).join(format!("dashboard-{w}-{h}.bgra"));
        std::fs::write(path, bytes).unwrap();
    }
}

#[cfg(test)]
mod reliability_tests {
    use super::*;
    use crate::overlay::displays::Limits;

    #[test]
    fn popup_height_is_reused_until_the_content_or_work_area_changes() {
        let mut m = Monitor::new();
        let key = LayoutKey::new(&m, 660, 600, 1.0);
        assert_eq!(key.size(|_| 420), (1., 420));
        m.snap.cpu = Some(32.);
        let repeat = LayoutKey::new(&m, 660, 600, 1.0);
        assert_eq!(repeat.size(|_| panic!("unexpected measurement")), (1., 420));
        m.snap.cores.push(80.);
        assert_eq!(LayoutKey::new(&m, 660, 600, 1.0).size(|_| 450), (1., 450));
        let narrow = LayoutKey::new(&m, 360, 500, 1.25);
        assert_eq!(narrow.size(|_| 725), (1.25, 725));
        let details = LayoutKey {
            details: true,
            ..narrow
        };
        let (scale, h) = details.size(|s| (600. * s).round() as i32);
        assert!(scale < 1.25 && h <= 500);
        assert_eq!(
            details.size(|_| panic!("repeated sensor measure")),
            (scale, h)
        );
    }

    #[test]
    fn unavailable_pending_and_idle_are_distinct() {
        let limits = Limits::default();
        assert_eq!(status(None, false, limits), ("—".into(), None));
        assert_eq!(status(None, true, limits), ("…".into(), None));
        assert_eq!(status(Some(0.), false, limits), ("0%".into(), Some(0)));
        assert_eq!(status(Some(95.), false, limits), ("95%".into(), Some(0)));
        assert_eq!(
            status(
                Some(40.),
                false,
                Limits {
                    warning: 20,
                    critical: 35
                }
            )
            .1,
            Some(2)
        );
        assert_eq!(capacity(None, None), "—");
        assert_eq!(capacity(None, Some(1 << 30)), "— / 1.0 GiB");
        assert_eq!(size_text(Some(0)), "0.0 GiB");
    }
}

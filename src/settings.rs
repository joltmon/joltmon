//! Dashboard-themed Settings with Win32 interaction and accessibility.
pub(crate) mod about;
mod appearance;
mod preferences;
mod table;
mod timeline;
mod viewport;
use crate::i18n;
use crate::{
    apps::{Access, Snapshot, Worker},
    features::*,
    gdi::{rgb, Canvas, Font},
};
use preferences::{DISPLAYS, SOURCES};
use std::{
    cell::{Cell, RefCell},
    sync::mpsc::TryRecvError,
    time::Instant,
};
use table::{columns, Row, View};
use windows::{
    core::{w, Result, HSTRING, PCWSTR, PWSTR},
    Win32::{
        Foundation::*,
        Graphics::Gdi::{GetSysColorBrush, InvalidateRect, COLOR_BTNFACE},
        System::LibraryLoader::GetModuleHandleW,
        UI::{
            Controls::*,
            HiDpi::GetDpiForWindow,
            Input::KeyboardAndMouse::{EnableWindow, SetFocus},
            WindowsAndMessaging::*,
        },
    },
};

const NAV: usize = 100;
const CHECK: usize = 200;
const NOTE: usize = 300;
const TITLE: usize = 400;
const INFO: usize = 401;
const SEARCH: usize = 402;
const LIST: usize = 403;
const STATUS: usize = 404;
const CLEAR_SEARCH: usize = 405;
const SEARCH_LABEL: usize = 406;
const ABOUT: u32 = 103;
const HISTORY: u32 = 104;
const PAGES: [u32; 6] = [0, DISPLAYS, SOURCES, APPS, HISTORY, ABOUT];
fn tabs() -> [&'static str; 6] {
    [
        tr!("&General", "&Chung"),
        tr!("&Taskbar", "&Thanh tác vụ"),
        tr!("&Sensors", "Cảm &biến"),
        tr!("&Apps", "Ứ&ng dụng"),
        tr!("&History", "&Lịch sử"),
        tr!("A&bout", "Th&ông tin"),
    ]
}
const OPTIONS: [u32; 10] = [
    POWER,
    TEMPERATURE,
    FAHRENHEIT,
    UTILITY,
    APPS,
    NETWORK,
    CORE_BARS,
    DISK_SPACE,
    RECORDER,
    ALERTS,
];

#[derive(Default)]
struct Session {
    section: u32,
    language: Option<i18n::Lang>,
    worker: Option<Worker>,
    paused: bool,
    data: Snapshot,
    rows: Vec<Row>,
    view: Option<View>,
    storage_notice: Option<&'static str>,
}
thread_local! {
    static WINDOW:Cell<HWND>=Cell::new(HWND::default());
    static SESSION:RefCell<Session>=RefCell::new(Session::default());
    static FONTS:RefCell<Vec<Font>>=const{RefCell::new(Vec::new())};
    static PENDING_APPS:Cell<Option<usize>>=const{Cell::new(None)};
}

pub fn dialog(msg: &MSG) -> bool {
    let h = WINDOW.get();
    if h.is_invalid() {
        return false;
    }
    unsafe {
        if msg.hwnd != h && !IsChild(h, msg.hwnd).as_bool() {
            return false;
        }
        if page() == DISPLAYS && preferences::save_on_enter(msg) {
            return true;
        }
        if viewport::navigation(msg) {
            return true;
        }
        use windows::Win32::UI::Input::KeyboardAndMouse::GetFocus;
        let before = matches!(msg.message, WM_KEYDOWN | WM_SYSCHAR).then(|| GetFocus());
        let handled = IsDialogMessageW(h, msg).as_bool();
        if before.is_some_and(|old| old != GetFocus()) {
            viewport::reveal_focus();
        }
        handled
    }
}
unsafe fn control(id: usize) -> HWND {
    GetDlgItem(Some(WINDOW.get()), id as i32).unwrap_or_default()
}
unsafe fn send(id: usize, msg: u32, a: usize, b: isize) -> isize {
    SendMessageW(control(id), msg, Some(WPARAM(a)), Some(LPARAM(b))).0
}
unsafe fn label(id: usize, s: &str) {
    let _ = SetWindowTextW(control(id), &HSTRING::from(s));
}
unsafe fn show(id: usize, on: bool) {
    let _ = ShowWindow(control(id), if on { SW_SHOW } else { SW_HIDE });
}
fn page() -> u32 {
    SESSION.with_borrow(|s| s.section)
}
fn scale(i: i32) -> i32 {
    unsafe { (i * GetDpiForWindow(WINDOW.get()).max(96) as i32 + 48) / 96 }
}

fn options() -> [(&'static str, &'static str); 10] {
    [
        (
            tr!("Power", "Công suất"),
            tr!(
                "Show battery status and power use in watts",
                "Pin và công suất đo được theo watt"
            ),
        ),
        (
            tr!("Temperature", "Nhiệt độ"),
            tr!(
                "Show supported CPU and GPU temperatures",
                "Hiện nhiệt độ CPU và GPU khi được hỗ trợ"
            ),
        ),
        (
            tr!("Use Fahrenheit", "Dùng độ F"),
            tr!(
                "Show °F instead of °C on all displays",
                "Hiển thị °F thay cho °C trên mọi màn hình"
            ),
        ),
        (
            tr!("Processor utility", "Hiệu năng CPU"),
            tr!(
                "Use speed-adjusted CPU usage instead of busy time",
                "Điều chỉnh theo tốc độ CPU thay vì thời gian bận"
            ),
        ),
        (
            tr!("App ranking", "Xếp hạng ứng dụng"),
            tr!(
                "Show the Apps tab and sample usage while it’s open",
                "So sánh tài nguyên khi mở thẻ Ứng dụng"
            ),
        ),
        (
            tr!("Network speeds", "Tốc độ mạng"),
            tr!(
                "Show download and upload speeds",
                "Hiển thị tốc độ tải xuống và tải lên trên thanh tác vụ"
            ),
        ),
        (
            tr!("CPU core bars", "Thanh từng lõi CPU"),
            tr!(
                "Show one bar per logical processor on the dashboard",
                "Hiển thị hoạt động từng bộ xử lý logic trên bảng điều khiển"
            ),
        ),
        (
            tr!("Disk space (C:)", "Dung lượng ổ C:"),
            tr!(
                "Show used and free space on the dashboard",
                "Hiện dung lượng đã dùng và trống trên bảng điều khiển"
            ),
        ),
        (
            tr!("Spike recorder", "Ghi nhận đợt tăng vọt"),
            tr!(
                "Save top apps locally for 30 seconds before and after spikes",
                "Lưu ứng dụng trên máy 30 giây trước và sau đợt tăng vọt"
            ),
        ),
        (
            tr!("Threshold alerts", "Cảnh báo ngưỡng"),
            tr!(
                "Alert on sustained high usage. Requires Spike recorder.",
                "Báo khi vượt ngưỡng lâu. Cần bật ghi đợt tăng vọt."
            ),
        ),
    ]
}
unsafe fn add(id: usize, class: PCWSTR, s: &str, style: WINDOW_STYLE) -> Result<HWND> {
    let h = CreateWindowExW(
        WINDOW_EX_STYLE(0),
        class,
        &HSTRING::from(s),
        WS_CHILD | style,
        0,
        0,
        0,
        0,
        Some(WINDOW.get()),
        Some(HMENU(id as *mut _)),
        None,
        None,
    )?;
    appearance::attach(h, class, id);
    Ok(h)
}
unsafe fn init() -> Result<()> {
    for (i, text) in tabs().iter().enumerate() {
        add(
            NAV + i,
            w!("BUTTON"),
            text,
            WS_VISIBLE | WS_TABSTOP | WINDOW_STYLE((BS_PUSHLIKE | BS_CHECKBOX) as u32),
        )?;
    }
    add(TITLE, w!("STATIC"), "", WS_VISIBLE)?;
    add(
        INFO,
        w!("STATIC"),
        "",
        WS_VISIBLE | WINDOW_STYLE(0x80 /* SS_NOPREFIX */),
    )?;
    // Win32 follows creation order when tabbing through visible controls.
    let add_option = |i: usize| -> Result<()> {
        let (name, note) = options()[i];
        add(
            CHECK + i,
            w!("BUTTON"),
            name,
            WS_TABSTOP | WINDOW_STYLE(BS_AUTOCHECKBOX as u32),
        )?;
        add(NOTE + i, w!("STATIC"), note, WINDOW_STYLE(0))?;
        Ok(())
    };
    for i in [0, 1, 7, 4, 5, 8, 9] {
        add_option(i)?;
    }
    preferences::create()?;
    // Advanced options follow the expander. Units follow the source selectors.
    for i in [3, 6, 2] {
        add_option(i)?;
    }
    add(SEARCH_LABEL, w!("STATIC"), "", WINDOW_STYLE(0x200))?; // SS_CENTERIMAGE
    add(
        SEARCH,
        w!("EDIT"),
        "",
        WS_TABSTOP | WS_BORDER | WINDOW_STYLE(ES_AUTOHSCROLL as u32),
    )?;
    send(SEARCH, EM_SETLIMITTEXT, 255, 0);
    add(CLEAR_SEARCH, w!("BUTTON"), "", WS_TABSTOP)?;
    add(
        LIST,
        WC_LISTVIEWW,
        "",
        WS_TABSTOP
            | WS_BORDER
            | WINDOW_STYLE(LVS_REPORT | LVS_OWNERDATA | LVS_SINGLESEL | LVS_SHOWSELALWAYS),
    )?;
    send(
        LIST,
        LVM_SETEXTENDEDLISTVIEWSTYLE,
        0,
        (LVS_EX_FULLROWSELECT | LVS_EX_DOUBLEBUFFER) as isize,
    );
    add(
        STATUS,
        w!("STATIC"),
        "",
        WS_VISIBLE | WINDOW_STYLE(0x80 /* SS_NOPREFIX */),
    )?;
    about::create()?;
    timeline::create()?;
    appearance::apply();
    fonts();
    localize();
    navigate(0);
    Ok(())
}

fn settings_title() -> HSTRING {
    HSTRING::from(if crate::identity::DEV {
        tr!("joltmon Dev  ·  Settings", "joltmon Dev  ·  Cài đặt")
    } else {
        tr!("joltmon  ·  Settings", "joltmon  ·  Cài đặt")
    })
}

unsafe fn localize() {
    SESSION.with_borrow_mut(|s| s.language = Some(i18n::lang()));
    let _ = SetWindowTextW(WINDOW.get(), &settings_title());
    for (i, name) in tabs().iter().enumerate() {
        label(NAV + i, name);
    }
    for (i, (name, note)) in options().iter().enumerate() {
        label(CHECK + i, name);
        label(NOTE + i, note);
    }
    label(SEARCH_LABEL, tr!("Search apps", "Tìm ứng dụng"));
    label(CLEAR_SEARCH, tr!("Clear search", "Xóa tìm kiếm"));
    preferences::localize();
}
unsafe fn fonts() {
    let fonts = vec![
        Font::new(scale(15), 400),
        Font::new(scale(23), 600),
        Font::new(scale(15), 600),
        Font::new(scale(17), 600),
        Font::new(scale(14), 400),
    ];
    for id in (NAV..NAV + PAGES.len())
        .chain(CHECK..CHECK + OPTIONS.len())
        .chain(NOTE..NOTE + OPTIONS.len())
        .chain(TITLE..=SEARCH_LABEL)
        .chain(preferences::controls())
        .chain(about::CONTROLS)
        .chain(timeline::IDS)
    {
        let index = if id == TITLE {
            1
        } else if about::heading(id) {
            3
        } else if id == STATUS || about::muted(id) || (NOTE..NOTE + OPTIONS.len()).contains(&id) {
            4
        } else if id < NOTE || id == preferences::START || preferences::heading(id) {
            2
        } else {
            0
        };
        send(id, WM_SETFONT, fonts[index].0 .0 as usize, 1);
    }
    FONTS.replace(fonts);
}
fn description_x() -> i32 {
    scale(tr!(246, 282))
}

unsafe fn layout() {
    viewport::layout(position_controls);
}

unsafe fn position_controls(r: RECT) {
    let width = r.right - scale(48);
    let place = |id, x, y, w, h| {
        viewport::place(id, x, y, w, h);
    };
    let visible_tabs = PAGES.len() - usize::from(!enabled(APPS));
    let brand = appearance::brand_width(r.right);
    let step = (width - brand + scale(8)) / visible_tabs as i32;
    for (slot, i) in (0..PAGES.len())
        .filter(|&i| PAGES[i] != APPS || enabled(APPS))
        .enumerate()
    {
        place(
            NAV + i,
            scale(24) + brand + slot as i32 * step,
            scale(13),
            step - scale(8),
            scale(40),
        );
    }
    place(TITLE, scale(24), scale(78), width, scale(32));
    place(
        INFO,
        scale(24),
        scale(111),
        width,
        scale(if page() == SOURCES { 38 } else { 24 }),
    );
    let step = match page() {
        0 => preferences::general_step(r.bottom),
        DISPLAYS if r.bottom >= scale(582) => 33,
        _ => 30,
    };
    for (i, row) in [
        (0, 0),
        (1, 1),
        (7, 2),
        (4, 3),
        (5, 4),
        (8, 5),
        (9, 6),
        (3, 10),
        (6, 11),
    ] {
        let y = scale(preferences::general_y(row, step));
        place(
            CHECK + i,
            scale(24),
            y,
            description_x() - scale(38),
            scale(29),
        );
        place(
            NOTE + i,
            description_x(),
            y + scale(6),
            width + scale(24) - description_x(),
            scale(22),
        );
    }
    preferences::layout(width, step, r.bottom);
    timeline::layout(width, r.bottom);
    place(SEARCH_LABEL, scale(24), scale(148), scale(110), scale(31));
    place(
        SEARCH,
        scale(140),
        scale(150),
        width - scale(264),
        scale(27),
    );
    place(
        CLEAR_SEARCH,
        scale(24) + width - scale(136),
        scale(148),
        scale(136),
        scale(31),
    );
    place(LIST, scale(24), scale(192), width, r.bottom - scale(274));
    if page() == APPS {
        fit_app_column(width);
    }
    let footer = scale(if page() == APPS {
        68
    } else if step == 30 && matches!(page(), 0 | DISPLAYS) {
        42
    } else {
        48
    });
    if page() == ABOUT {
        about::layout(width, r.bottom);
    } else {
        place(STATUS, scale(24), r.bottom - footer, width, footer);
    }
    let _ = InvalidateRect(Some(WINDOW.get()), None, true);
}

unsafe fn setup() {
    for (i, flag) in OPTIONS.into_iter().enumerate() {
        send(CHECK + i, BM_SETCHECK, enabled(flag) as usize, 0);
    }
    let _ = EnableWindow(control(CHECK + 2), enabled(TEMPERATURE));
    let _ = EnableWindow(control(CHECK + 9), enabled(RECORDER));
    for (i, flag) in PAGES.into_iter().enumerate() {
        show(NAV + i, flag != APPS || enabled(APPS));
        let _ = EnableWindow(control(NAV + i), flag != APPS || enabled(APPS));
        send(NAV + i, BM_SETCHECK, (page() == flag) as usize, 0);
        let _ = InvalidateRect(Some(control(NAV + i)), None, false);
    }
}
unsafe fn fit_app_column(width: i32) {
    let other: i32 = (1..columns().len())
        .map(|i| send(LIST, LVM_GETCOLUMNWIDTH, i, 0) as i32)
        .sum();
    let name = (width - other - scale(21)).max(scale(columns()[0].1));
    send(LIST, LVM_SETCOLUMNWIDTH, 0, name as isize);
}

unsafe fn headers() {
    while send(LIST, LVM_DELETECOLUMN, 0, 0) != 0 {}
    if page() != APPS {
        return;
    }
    let (sort, descending) = SESSION.with_borrow(|s| {
        s.view
            .as_ref()
            .map_or((0, false), |v| (v.sort, v.descending))
    });
    for (i, (name, width, right)) in columns().into_iter().enumerate() {
        let title = if i == sort {
            format!("{name} {}", if descending { "↓" } else { "↑" })
        } else {
            name.into()
        };
        let mut wide: Vec<_> = title.encode_utf16().chain([0]).collect();
        let column = LVCOLUMNW {
            mask: LVCF_TEXT | LVCF_WIDTH | LVCF_FMT,
            cx: scale(width)
                .max(send(LIST, LVM_GETSTRINGWIDTHW, 0, wide.as_ptr() as isize) as i32 + scale(20)),
            pszText: PWSTR(wide.as_mut_ptr()),
            fmt: if right { LVCFMT_RIGHT } else { LVCFMT_LEFT },
            ..Default::default()
        };
        send(LIST, LVM_INSERTCOLUMNW, i, &column as *const _ as isize);
    }
    let mut r = RECT::default();
    let _ = GetWindowRect(control(LIST), &mut r);
    fit_app_column(r.right - r.left);
}

unsafe fn navigate(next: u32) {
    preferences::finish_opacity();
    if next == APPS && !enabled(next) {
        return;
    }
    let title = match next {
        HISTORY => tr!("Monitoring history", "Lịch sử giám sát"),
        APPS => tr!("App ranking", "Xếp hạng ứng dụng"),
        DISPLAYS => tr!("Taskbar", "Tùy chỉnh màn hình"),
        SOURCES => tr!("Hardware sensors", "Cảm biến phần cứng"),
        _ => tr!("General settings", "Cài đặt chung"),
    };
    let help = match next {
        HISTORY => tr!(
            "History stays on this PC. Manage spike recording in General.",
            "Lịch sử lưu trên máy này. Quản lý ghi đợt tăng vọt trong mục Chung."
        ),
        APPS => tr!(
            "Select a column to sort. Count shows how many processes share an app name.",
            "Chọn một cột để xếp hạng. Số lượng cho biết số phiên bản có cùng tên."
        ),
        DISPLAYS => tr!(
            "Choose the readings and appearance for all taskbars.",
            "Dùng chung bố cục và chỉ số trên mọi màn hình."
        ),
        SOURCES => tr!(
            "Choose a source for each reading. A pinned source stays selected if it goes offline.",
            "Chọn chỉ số dùng trên mọi thanh tác vụ. Nguồn đã ghim vẫn được chọn khi mất dữ liệu."
        ),
        _ => tr!(
            "Choose what to monitor on all displays. Customize the widget in Taskbar.",
            "Áp dụng cho mọi màn hình. Tùy chỉnh tiện ích trong Thanh tác vụ."
        ),
    };
    if next != page() {
        viewport::top();
    }
    let active = next == APPS;
    send(LIST, LVM_SETITEMCOUNT, 0, 0);
    SESSION.with_borrow_mut(|s| {
        s.section = next;
        s.rows.clear();
        s.view = active.then(View::new);
        if !active || s.paused {
            s.data = Snapshot::default();
            s.worker = None;
        } else if s.worker.is_none() {
            s.worker = Worker::start();
        }
    });
    setup();
    label(TITLE, title);
    label(INFO, help);
    preferences::show_page(next);
    show(SEARCH, active);
    show(SEARCH_LABEL, active);
    show(CLEAR_SEARCH, active);
    let _ = EnableWindow(control(CLEAR_SEARCH), false);
    show(LIST, active);
    label(STATUS, "");
    preferences::sync();
    about::show_page(next == ABOUT);
    timeline::show_page(next == HISTORY);
    label(SEARCH, "");
    headers();
    layout();
    if active {
        render();
    } else if next == 0 {
        recorder_status(true);
    }
}

unsafe fn recorder_status(force: bool) {
    let Some(note) = crate::with_monitor(|m| m.recorder.storage_notice()) else {
        return;
    };
    let previous = SESSION.with_borrow_mut(|s| std::mem::replace(&mut s.storage_notice, note));
    if force || previous != note {
        label(
            STATUS,
            note.unwrap_or(tr!(
                "Changes are saved automatically on this PC.",
                "Thay đổi được lưu tự động trên máy này."
            )),
        );
    }
}

unsafe fn selected() -> Option<String> {
    let i = send(LIST, LVM_GETNEXTITEM, usize::MAX, LVNI_SELECTED as isize);
    SESSION.with_borrow(|s| s.rows.get(i as usize).map(|r| r.id.clone()))
}
unsafe fn render() {
    let old = selected();
    let (count,selection,status)=SESSION.with_borrow_mut(|s|{
        let Some(v)=&s.view else{return (0,None,String::new());};
        s.rows=v.rows(&s.data);
        let selection=old.and_then(|id|s.rows.iter().position(|r|r.id==id));
        let text = if s.data.error == Some(Access::Denied) {
            tr!("Windows denied access to app data.", "Windows đã từ chối truy cập dữ liệu ứng dụng.")
        } else if s.data.error.is_some() || s.worker.is_none() {
            tr!("Windows data unavailable", "Không có dữ liệu Windows")
        } else if s.data.sampled.is_none() {
            tr!("Sampling…", "Đang lấy mẫu…")
        } else if s.rows.is_empty() && !v.search.is_empty() {
            tr!("No matching apps. Clear the search to see all apps.",
                "Không có ứng dụng phù hợp. Xóa tìm kiếm để xem tất cả.")
        } else {
            tr!("I/O includes non-disk transfers. — means pending or unavailable. Partial totals omit missing counters.",
                "I/O gồm cả dữ liệu ngoài đĩa. — là chờ hoặc không có dữ liệu. Tổng một phần bỏ số liệu thiếu.")
        };
        let mut status=format!("{}   ·   {text}",s.rows.len());
            if let [Some(read),Some(write)]=s.data.disk{
                status+=&format!("\n{}   ↓ {:.2} MiB/s     ↑ {:.2} MiB/s",tr!("Physical disk · system","Đĩa vật lý · hệ thống"),read/1048576.,write/1048576.);
            }
            if let Some((used, limit)) = crate::with_monitor(|m| m.snap.commit).flatten() {
                if limit > 0 {
                    status += &format!("     ·     {} {:.0}%", tr!("Commit", "Bộ nhớ ảo"), used as f64 / limit as f64 * 100.0);
                }
            }
        (s.rows.len(),selection,status)
    });
    let mut item = LVITEMW {
        stateMask: LIST_VIEW_ITEM_STATE_FLAGS(LVIS_SELECTED.0 | LVIS_FOCUSED.0),
        ..Default::default()
    };
    send(
        LIST,
        LVM_SETITEMSTATE,
        usize::MAX,
        &item as *const _ as isize,
    );
    send(LIST, LVM_SETITEMCOUNT, count, LVSICF_NOSCROLL as isize);
    if let Some(i) = selection {
        item.state = item.stateMask;
        send(LIST, LVM_SETITEMSTATE, i, &item as *const _ as isize);
    }
    let _ = InvalidateRect(Some(control(LIST)), None, false);
    label(STATUS, &status);
}

pub fn preferences_changed() {
    if WINDOW.get().is_invalid() {
        return;
    }
    unsafe {
        if SESSION.with_borrow(|s| s.language != Some(i18n::lang())) {
            localize();
            navigate(page());
        } else {
            appearance::apply();
            setup();
            preferences::show_page(page());
            preferences::sync();
            layout();
        }
    }
}
// Keep the user's query and sort order, but discard the previous sampling
// interval. Restoring the window must never average over the minimized time.
unsafe fn pause_sampling(paused: bool) {
    let changed = SESSION.with_borrow_mut(|s| {
        if s.paused == paused {
            return false;
        }
        s.paused = paused;
        if s.section == APPS {
            s.worker = if paused { None } else { Worker::start() };
            s.data = Snapshot::default();
            s.rows.clear();
        }
        true
    });
    if !changed {
        return;
    }
    if page() == APPS {
        if paused {
            send(LIST, LVM_SETITEMCOUNT, 0, 0);
        } else {
            render();
        }
    } else if !paused {
        refresh();
    }
}

pub(crate) fn update_available() -> bool {
    about::notify()
}

pub(crate) unsafe fn show_update_if_available() {
    if !WINDOW.get().is_invalid() && update_available() {
        navigate(ABOUT);
        let _ = SetFocus(Some(control(NAV + 5)));
    }
}

pub fn refresh() {
    // The monitor tick continues while Settings is closed or minimized.
    unsafe { about::poll() };
    if WINDOW.get().is_invalid() || SESSION.with_borrow(|s| s.paused) {
        return;
    }
    if page() == ABOUT {
        return;
    }
    if page() == HISTORY {
        unsafe {
            timeline::refresh(false);
        }
        return;
    }
    if page() != APPS {
        unsafe {
            preferences::refresh();
            if page() == 0 {
                recorder_status(false);
            }
        }

        return;
    }
    let changed = SESSION.with_borrow_mut(|s| {
        if s.worker.is_none() {
            // A transient thread-creation failure must retry without requiring
            // the user to leave and reopen the Apps tab.
            s.worker = Worker::start();
            return false;
        }
        let worker = s.worker.as_ref().unwrap();
        let incoming = worker.output.try_recv();
        let now = Instant::now();
        let interrupted = s.data.sampled.is_some() && !s.data.fresh_at(now);
        match incoming {
            Ok(data) if !interrupted && data.fresh_at(now) => s.data = data,
            Err(TryRecvError::Empty) if !interrupted => return false,
            _ => {
                // A blocked sender can still hold another pre-pause snapshot.
                // Drop the whole queue and start with new CPU, I/O and PDH baselines.
                s.worker = Worker::start();
                s.data = Snapshot::default();
            }
        }
        true
    });
    if changed {
        unsafe { render() };
    }
}

unsafe fn command(h: HWND, id: usize, code: u32) {
    if id == IDCANCEL.0 as usize {
        let _ = DestroyWindow(h);
        return;
    }
    if (NAV..NAV + PAGES.len()).contains(&id) && code == BN_CLICKED {
        let tab = PAGES[id - NAV];
        if page() != tab {
            navigate(tab);
        } else {
            viewport::top();
            layout();
        }
    } else if page() == HISTORY && timeline::IDS.contains(&id) {
        timeline::command(id, code);
    } else if page() == ABOUT && code == BN_CLICKED && about::CONTROLS.contains(&id) {
        about::click(id);
    } else if (CHECK..CHECK + OPTIONS.len()).contains(&id) && code == BN_CLICKED {
        let flag = OPTIONS[id - CHECK];
        let ok = toggle(flag);
        apply_features();
        if flag == RECORDER {
            recorder_status(true);
        }
        if !ok {
            label(
                STATUS,
                tr!(
                    "Windows could not save the change.",
                    "Windows không thể lưu thay đổi."
                ),
            );
        }
    } else if preferences::controls().contains(&id) {
        preferences::command(id, code);
    } else if page() == APPS && id == CLEAR_SEARCH && code == BN_CLICKED {
        let _ = SetFocus(Some(control(SEARCH)));
        label(SEARCH, "");
    } else if page() == APPS && id == SEARCH && code == EN_CHANGE {
        let mut buf = [0u16; 256];
        let n = GetWindowTextW(control(SEARCH), &mut buf) as usize;
        let _ = EnableWindow(control(CLEAR_SEARCH), n != 0);
        SESSION.with_borrow_mut(|s| {
            if let Some(v) = &mut s.view {
                v.search = String::from_utf16_lossy(&buf[..n]).trim().to_lowercase();
            }
        });
        render();
    }
}

pub(crate) unsafe fn apply_features() {
    crate::MONITOR.with_borrow_mut(|m| {
        if let Some(m) = m {
            m.apply_preferences();
        }
    });
    let _ = crate::overlay::sync();
    crate::popup::refresh();
    preferences_changed();
}
unsafe fn notify(l: LPARAM) {
    let hdr = &*(l.0 as *const NMHDR);
    if hdr.idFrom != LIST {
        return;
    }
    match hdr.code {
        LVN_GETDISPINFOW => {
            let item = &mut (*(l.0 as *mut NMLVDISPINFOW)).item;
            if item.mask.contains(LVIF_TEXT) && !item.pszText.is_null() && item.cchTextMax > 0 {
                let cap = item.cchTextMax as usize;
                SESSION.with_borrow(|s| {
                    let cell = s
                        .rows
                        .get(item.iItem as usize)
                        .and_then(|r| r.cells.get(item.iSubItem as usize));
                    let mut n = 0;
                    if let Some(cell) = cell {
                        for c in cell.encode_utf16().take(cap - 1) {
                            *item.pszText.0.add(n) = c;
                            n += 1;
                        }
                    }
                    *item.pszText.0.add(n) = 0;
                });
            }
        }
        LVN_COLUMNCLICK => {
            let i = (*(l.0 as *const NMLISTVIEW)).iSubItem as usize;
            SESSION.with_borrow_mut(|s| {
                if let Some(v) = &mut s.view {
                    if let Some(col) = columns().get(i) {
                        v.descending = if v.sort == i { !v.descending } else { col.2 };
                        v.sort = i;
                    }
                }
            });
            headers();
            render();
        }
        _ => (),
    }
}

// Keep keyboard and screen-reader semantics on custom drawn controls.
unsafe fn draw_control(item: &NMCUSTOMDRAW) -> LRESULT {
    let id = item.hdr.idFrom;
    if item.dwDrawStage != CDDS_PREPAINT
        || (id != preferences::OPACITY && !appearance::button(item.hdr.hwndFrom))
        || crate::overlay::skin::system_contrast()
    {
        return LRESULT(0);
    }
    // The trackbar may send an empty rc for CDDS_PREPAINT, especially
    // during WM_PRINTCLIENT. Use its actual bounds for the back buffer.
    let mut bounds = RECT::default();
    if GetClientRect(item.hdr.hwndFrom, &mut bounds).is_err() {
        return LRESULT(0);
    }
    let c = Canvas::new(bounds.right, bounds.bottom);
    let palette = appearance::palette();
    let bg = palette.bg;
    c.fill(0, 0, c.w, c.h, bg);
    let ink_active = palette.accent;
    let focused = windows::Win32::UI::Input::KeyboardAndMouse::GetFocus() == item.hdr.hwndFrom
        && SendMessageW(item.hdr.hwndFrom, WM_QUERYUISTATE, None, None).0 & UISF_HIDEFOCUS as isize
            == 0;
    if id == preferences::OPACITY {
        let mut thumb = RECT::default();
        send(id, TBM_GETTHUMBRECT, 0, &mut thumb as *mut RECT as isize);
        let x = (thumb.left + thumb.right) / 2;
        let y = c.h / 2;
        let r = scale(2);
        let radius = scale(9);
        let active =
            windows::Win32::UI::Input::KeyboardAndMouse::IsWindowEnabled(item.hdr.hwndFrom)
                .as_bool();
        let ink = if active {
            ink_active
        } else {
            rgb(133, 133, 133)
        };
        let track = |right| RECT {
            left: scale(6),
            top: y - r,
            right,
            bottom: y + r,
        };
        c.rounded(track(c.w - scale(6)), r, palette.track);
        c.rounded(track(x), r, ink);
        let circle = |r| RECT {
            left: x - r,
            top: y - r,
            right: x + r,
            bottom: y + r,
        };
        let r = radius.min(x).min(c.w - x).max(1);
        c.rounded(circle(r), r, ink);
        let inner = (r - scale(if focused { 4 } else { 2 })).max(1);
        c.rounded(circle(inner), inner, rgb(255, 255, 255));
    } else if !(NAV..NAV + PAGES.len()).contains(&id) {
        appearance::paint_button(&c, item, focused);
    } else {
        let selected = PAGES[id - NAV] == page();
        let hot = item.uItemState.contains(CDIS_HOT);
        let rect = |gap| RECT {
            left: gap,
            top: gap,
            right: c.w - gap,
            bottom: c.h - gap,
        };
        c.rounded(rect(0), scale(5), if focused { ink_active } else { bg });
        let fill = if selected {
            crate::gdi::blend(ink_active, bg, 0.10)
        } else if hot {
            palette.panel
        } else {
            bg
        };
        c.rounded(rect(if focused { scale(2) } else { 1 }), scale(4), fill);
        if selected {
            c.fill(
                scale(4),
                c.h - scale(3),
                c.w - 2 * scale(4),
                scale(3),
                ink_active,
            );
        }
        let font = Font::new(scale(15), if selected { 600 } else { 400 });
        c.font(&font);
        let raw = tabs()[id - NAV];
        let w = c.caption_width(raw);
        let glyph = [
            "\u{e713}", "\u{e7f4}", "\u{e9d9}", "\u{e71d}", "\u{e81c}", "\u{e946}",
        ][id - NAV];
        let icon = Font::with_face(scale(15), 400, "Segoe MDL2 Assets");
        let ink = if selected { ink_active } else { palette.text };
        let mut x = (c.w - w) / 2;
        if x > scale(17) {
            x += scale(12);
            c.font(&icon);
            c.text(x - scale(24), (c.h - c.measure(glyph).1) / 2, glyph, ink);
            c.font(&font);
        }
        let x = x.max(0);
        c.caption(x, c.w - x, raw, ink, appearance::cues(item.hdr.hwndFrom));
        c.release_font();
    }
    c.blit(item.hdc);
    LRESULT(CDRF_SKIPDEFAULT as isize)
}

unsafe extern "system" fn proc(h: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    crate::icon::handle(h, msg, w);
    match msg {
        WM_ERASEBKGND | WM_CTLCOLORSTATIC | WM_CTLCOLOREDIT | WM_CTLCOLORLISTBOX
        | WM_CTLCOLORBTN
            if !crate::overlay::skin::system_contrast() =>
        {
            return appearance::background(h, msg, w, l);
        }
        WM_DRAWITEM if matches!(w.0, timeline::GRAPH | timeline::DETAIL) && l.0 != 0 => {
            timeline::draw(&*(l.0 as *const DRAWITEMSTRUCT));
            return LRESULT(1);
        }
        WM_DRAWITEM if about::drawn(w.0) && l.0 != 0 => {
            about::draw(&*(l.0 as *const DRAWITEMSTRUCT));
            return LRESULT(1);
        }
        WM_DRAWITEM if w.0 == preferences::PREVIEW && l.0 != 0 => {
            preferences::draw(&*(l.0 as *const DRAWITEMSTRUCT));
            return LRESULT(1);
        }
        WM_NOTIFYFORMAT => return LRESULT(NFR_UNICODE as isize),
        WM_GETMINMAXINFO if l.0 != 0 => {
            let info = &mut *(l.0 as *mut MINMAXINFO);
            info.ptMinTrackSize = viewport::minimum(h);
        }
        WM_SIZE if h == WINDOW.get() => {
            let minimized = w.0 == SIZE_MINIMIZED as usize;
            pause_sampling(minimized);
            if !minimized {
                layout();
            }
        }
        WM_DPICHANGED if h == WINDOW.get() && l.0 != 0 => {
            viewport::fit(h, *(l.0 as *const RECT));
            fonts();
            headers();
            layout();
        }
        WM_DISPLAYCHANGE | WM_SETTINGCHANGE if h == WINDOW.get() => {
            viewport::keep_visible(h);
            crate::overlay::skin::invalidate();
            appearance::apply();
            preferences::refresh();
            layout();
        }
        WM_VSCROLL | WM_HSCROLL if l.0 == 0 && h == WINDOW.get() => {
            viewport::scroll_bar(msg, w);
        }
        WM_MOUSEWHEEL | WM_MOUSEHWHEEL if h == WINDOW.get() => {
            viewport::wheel(msg, w);
        }
        WM_HSCROLL if l.0 != 0 && l.0 == control(preferences::OPACITY).0 as isize => {
            preferences::opacity(w.0 as u16 as u32 == TB_THUMBTRACK)
        }
        WM_COMMAND => command(h, w.0 & 65535, (w.0 >> 16) as u32),
        WM_NOTIFY if l.0 != 0 && (*(l.0 as *const NMHDR)).code == NM_CUSTOMDRAW => {
            return draw_control(&*(l.0 as *const NMCUSTOMDRAW))
        }
        WM_NOTIFY if l.0 != 0 => notify(l),
        WM_DESTROY => preferences::finish_opacity(),
        WM_NCDESTROY => {
            crate::history::with(|s| s.release_view());
            preferences::clear();
            viewport::top();
            SESSION.replace(Session::default());
            WINDOW.set(HWND::default());
            FONTS.replace(Vec::new());
            return DefWindowProcW(h, msg, w, l);
        }
        _ => return DefWindowProcW(h, msg, w, l),
    }
    LRESULT(0)
}
pub unsafe fn show_history() {
    if !WINDOW.get().is_invalid() {
        navigate(HISTORY);
        let _ = SetFocus(Some(control(NAV + 4)));
    }
}
pub unsafe fn open_for(display: u64) {
    preferences::select(display);
    open(display);
    if !WINDOW.get().is_invalid() {
        preferences::sync();
    }
}
pub unsafe fn open_apps_for(display: u64, sort: usize) {
    preferences::select(display);
    PENDING_APPS.set(Some(sort));
    open(display);
    let Some(sort) = PENDING_APPS.take() else {
        return;
    };
    if WINDOW.get().is_invalid() {
        return;
    }
    if !enabled(APPS) && !toggle(APPS) {
        label(
            STATUS,
            tr!(
                "Windows could not save the change.",
                "Windows không thể lưu thay đổi."
            ),
        );
        return;
    }
    navigate(APPS);
    SESSION.with_borrow_mut(|s| {
        if let Some(view) = &mut s.view {
            view.sort = sort;
            view.descending = true;
        }
    });
    headers();
    render();
    layout();
}
unsafe fn open(display: u64) {
    if !WINDOW.get().is_invalid() {
        if IsIconic(WINDOW.get()).as_bool() {
            let _ = ShowWindow(WINDOW.get(), SW_RESTORE);
        }
        viewport::keep_visible(WINDOW.get());
        let _ = SetForegroundWindow(WINDOW.get());
        return;
    }
    let Ok(instance) = GetModuleHandleW(None) else {
        return;
    };
    let _ = InitCommonControlsEx(&INITCOMMONCONTROLSEX {
        dwSize: size_of::<INITCOMMONCONTROLSEX>() as u32,
        dwICC: ICC_LISTVIEW_CLASSES | ICC_BAR_CLASSES,
    });
    let class = w!("joltmon.Settings");
    let _ = RegisterClassW(&WNDCLASSW {
        lpfnWndProc: Some(proc),
        hInstance: instance.into(),
        lpszClassName: class,
        hbrBackground: GetSysColorBrush(COLOR_BTNFACE),
        hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
        ..Default::default()
    });
    let bounds = viewport::initial(display);
    let Ok(h) = CreateWindowExW(
        WS_EX_CONTROLPARENT,
        class,
        &settings_title(),
        WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN,
        bounds.left,
        bounds.top,
        bounds.right - bounds.left,
        bounds.bottom - bounds.top,
        None,
        None,
        Some(instance.into()),
        None,
    ) else {
        return;
    };
    WINDOW.set(h);
    if init().is_err() {
        let _ = DestroyWindow(h);
        return;
    }
    let _ = ShowWindow(h, SW_SHOW);
    // A hidden startup request can override the first ShowWindow on a
    // top-level frame. Settings is always opened by an explicit user action.
    if !IsWindowVisible(h).as_bool() {
        let _ = ShowWindow(h, SW_RESTORE);
    }
    let _ = SetForegroundWindow(h);
    let _ = SetFocus(Some(control(CHECK)));
}

#[cfg(test)]
unsafe fn capture(name: &str) {
    use windows::Win32::Graphics::Gdi::*;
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
    let file =
        std::path::PathBuf::from(dest).join(format!("{name}-{}-{}.bgra", rect.right, rect.bottom));
    std::fs::write(file, bytes).unwrap();
}

#[cfg(test)]
pub unsafe fn exercise(menu_change: impl Fn()) {
    assert!(!WINDOW.get().is_invalid());
    assert!(IsWindowVisible(WINDOW.get()).as_bool());
    crate::icon::verify(WINDOW.get());
    preferences::tests::exercise(menu_change);
    assert_eq!(flags(), SENSORS);
    for (i, flag) in PAGES.into_iter().enumerate() {
        assert_eq!(IsWindowVisible(control(NAV + i)).as_bool(), flag != APPS);
    }
    assert!(!IsWindowVisible(control(LIST)).as_bool());
    let click = |id| {
        send(id, BM_CLICK, 0, 0);
    };
    assert_eq!(page(), 0);
    timeline::exercise();
    click(NAV + 5);
    assert_eq!(page(), ABOUT);
    about::exercise();
    click(NAV);
    assert!(IsWindowVisible(control(TITLE)).as_bool());
    assert!(!IsWindowVisible(control(CHECK + 3)).as_bool());
    click(preferences::ADVANCED);
    assert!(IsWindowVisible(control(CHECK + 3)).as_bool());
    assert!(IsWindowVisible(control(CHECK + 6)).as_bool());
    for (i, flag) in OPTIONS.into_iter().enumerate() {
        if flag == FAHRENHEIT {
            click(NAV + 2);
        }
        let saved = flags();
        if flag == ALERTS {
            use windows::Win32::UI::Input::KeyboardAndMouse::IsWindowEnabled;
            let recorder = CHECK + OPTIONS.iter().position(|&f| f == RECORDER).unwrap();
            let alerts = CHECK + i;
            assert!(!IsWindowEnabled(control(alerts)).as_bool());
            // BM_CLICK can reach a disabled control on a private desktop.
            click(alerts);
            assert_eq!(load(), saved);
            click(recorder);
            assert!(IsWindowEnabled(control(alerts)).as_bool());
            click(alerts);
            assert_eq!(load(), saved | RECORDER | ALERTS);
            click(alerts);
            assert_eq!(load(), saved | RECORDER);
            click(alerts);
            click(recorder);
            assert_eq!(load(), saved);
            assert!(!IsWindowEnabled(control(alerts)).as_bool());
            continue;
        }
        click(CHECK + i);
        assert_eq!(load(), saved ^ flag);
        if flag == CORE_BARS {
            assert_eq!(crate::with_monitor(|m| m.core_bars_active()), Some(true));
        }
        if flag == UTILITY {
            assert_eq!(crate::with_monitor(|m| m.snap.utility), Some(true));
            assert_eq!(crate::with_monitor(|m| m.cpu_hist.len()), Some(0));
        }
        if flag != APPS {
            click(CHECK + i);
        }
        if flag == FAHRENHEIT {
            click(NAV);
        }
    }
    assert_eq!(crate::with_monitor(|m| m.core_bars_active()), Some(false));
    assert!(IsWindowVisible(control(NAV + 3)).as_bool());
    assert_eq!(crate::with_monitor(|m| m.snap.utility), Some(false));
    click(NAV + 3);
    assert_eq!(page(), APPS);
    assert!(IsWindowVisible(control(LIST)).as_bool());
    assert!(IsWindowVisible(control(SEARCH)).as_bool());
    assert!(!IsWindowVisible(control(CHECK)).as_bool());
    let start = std::time::Instant::now();
    while SESSION.with_borrow(|s| s.data.sampled.is_none()) && start.elapsed().as_secs() < 12 {
        std::thread::sleep(std::time::Duration::from_millis(50));
        refresh();
    }
    assert!(send(LIST, LVM_GETITEMCOUNT, 0, 0) > 0);
    let first = SESSION.with_borrow(|s| s.data.sampled);
    while SESSION.with_borrow(|s| s.data.sampled == first) && start.elapsed().as_secs() < 15 {
        std::thread::sleep(std::time::Duration::from_millis(50));
        refresh();
    }
    assert!(SESSION.with_borrow(|s| s.data.apps.iter().any(|p| p.usage.cpu.is_some())));
    let item = LVITEMW {
        state: LVIS_SELECTED,
        stateMask: LVIS_SELECTED,
        ..Default::default()
    };
    send(LIST, LVM_SETITEMSTATE, 0, &item as *const _ as isize);
    assert!(selected().is_some());
    assert!(control(NAV + PAGES.len()).is_invalid());
    label(SEARCH, "no_such_image_joltmon_test");
    click(NAV + 3);
    assert!(SESSION.with_borrow(|s| s.view.as_ref().is_some_and(|v| !v.search.is_empty())));
    assert_eq!(send(LIST, LVM_GETITEMCOUNT, 0, 0), 0);
    assert!(
        windows::Win32::UI::Input::KeyboardAndMouse::IsWindowEnabled(control(CLEAR_SEARCH))
            .as_bool()
    );
    click(CLEAR_SEARCH);
    assert!(send(LIST, LVM_GETITEMCOUNT, 0, 0) > 0);
    if std::env::var_os("JOLTMON_CAPTURE").is_some() {
        SESSION.with_borrow_mut(|s| {
            s.data.apps = ["Editor.exe", "Browser.exe", "CanvasLab.exe", "Studio.exe"]
                .into_iter()
                .enumerate()
                .map(|(i, name)| {
                    let mut app = crate::apps::App {
                        name: name.into(),
                        count: i + 1,
                        access: Access::Complete,
                        ..Default::default()
                    };
                    app.usage.cpu = Some([3.2, 4.5, 7.4, 1.6][i]);
                    app.usage.memory = Some(((i + 1) * 347 * 1048576) as f64);
                    app.usage.read = Some((i * 3584) as f64);
                    app.usage.write = Some(1024.);
                    app
                })
                .collect();
        });
        render();
        capture("apps");
    }
    label(SEARCH, "no_such_image_joltmon_test");
    let _ = ShowWindow(WINDOW.get(), SW_MINIMIZE);
    refresh();
    assert!(SESSION.with_borrow(|s| s.paused
        && s.worker.is_none()
        && s.data.apps.is_empty()
        && s.rows.is_empty()));
    assert_eq!(send(LIST, LVM_GETITEMCOUNT, 0, 0), 0);
    let _ = ShowWindow(WINDOW.get(), SW_RESTORE);
    assert!(SESSION.with_borrow(|s| !s.paused && s.worker.is_some() && s.data.sampled.is_none()));
    let restored = std::time::Instant::now();
    while SESSION.with_borrow(|s| s.data.sampled.is_none()) && restored.elapsed().as_secs() < 12 {
        std::thread::sleep(std::time::Duration::from_millis(50));
        refresh();
    }
    assert!(SESSION.with_borrow(
        |s| !s.data.apps.is_empty() && s.data.apps.iter().all(|p| p.usage.cpu.is_none())
    ));
    assert_eq!(send(LIST, LVM_GETITEMCOUNT, 0, 0), 0); // search survived
    label(SEARCH, "");
    assert!(send(LIST, LVM_GETITEMCOUNT, 0, 0) > 0);
    // Simulate the UI waking up to a full queue with an expired sample.
    let (tx, rx) = std::sync::mpsc::sync_channel(1);
    SESSION.with_borrow_mut(|s| {
        s.worker.as_mut().unwrap().output = rx;
        let mut old = std::mem::take(&mut s.data);
        old.sampled = Some(Instant::now() - std::time::Duration::from_secs(30));
        old.apps[0].usage.cpu = Some(98.);
        tx.send(old).unwrap();
    });
    refresh();
    assert_eq!(send(LIST, LVM_GETITEMCOUNT, 0, 0), 0);
    assert!(SESSION.with_borrow(|s| s.data.sampled.is_none() && s.worker.is_some()));
    assert!(matches!(
        tx.try_send(Snapshot::default()),
        Err(std::sync::mpsc::TrySendError::Disconnected(_))
    ));
    let restarted = Instant::now();
    while SESSION.with_borrow(|s| s.data.sampled.is_none()) && restarted.elapsed().as_secs() < 12 {
        std::thread::sleep(std::time::Duration::from_millis(50));
        refresh();
    }
    assert!(SESSION.with_borrow(|s| {
        !s.data.apps.is_empty()
            && s.data.apps.iter().all(|app| {
                app.usage.cpu.is_none() && app.usage.read.is_none() && app.usage.write.is_none()
            })
    }));
    click(NAV);
    assert!(
        SESSION.with_borrow(|s| s.worker.is_none() && s.data.apps.is_empty() && s.rows.is_empty())
    );
    DestroyWindow(WINDOW.get()).unwrap();
    open(0);
    assert_eq!(load(), SENSORS | APPS);
    assert_eq!(send(CHECK + 4, BM_GETCHECK, 0, 0), 1);
    click(NAV + 3);
    let sample = SESSION
        .with_borrow(|s| {
            s.worker
                .as_ref()
                .unwrap()
                .output
                .recv_timeout(std::time::Duration::from_secs(10))
        })
        .unwrap();
    assert!(!sample.apps.is_empty());
    click(NAV);
    click(CHECK + 4);
    assert_eq!(load(), SENSORS);
    DestroyWindow(WINDOW.get()).unwrap();
    assert!(WINDOW.get().is_invalid());
}

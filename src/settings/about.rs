//! Settings → About. Opening the page is entirely local.
mod auth;
pub(crate) mod install;
mod policy;
mod updates;
use super::*;
use crate::gdi::Canvas;
use policy::{now, Policy};
use std::sync::mpsc::{channel, Receiver, TryRecvError};
use updates::Report;

pub(super) const HERO: usize = 600;
const DETAIL: usize = 601;
const MESSAGE: usize = 602;
const QUERY: usize = 603;
const RELEASES: usize = 604;
const LINE1: usize = 605;
const COMMUNITY: usize = 606;
const FEEDBACK: usize = 607;
const BUG: usize = 608;
const ISSUES: usize = 609;
const LINE2: usize = 610;
const PREFERENCES: usize = 611;
const ICON: usize = 612;
const STAR: usize = 613;
const LINE3: usize = 614;
const AUTHOR: usize = 615;
const WEBSITE: usize = 616;
const PROFILE: usize = 617;
const WELCOME: usize = 618;
const DAILY: usize = 619;
const BETA: usize = 620;
const SKIP: usize = 621;
const LATER: usize = 622;
const INSTALL: usize = 623;
pub(super) const CONTROLS: std::ops::RangeInclusive<usize> = HERO..=INSTALL;

#[derive(Default)]
struct State {
    policy: Policy,
    transfer: Option<Receiver<Option<install::Handoff>>>,
    failed_update: bool,
    pending: Option<Receiver<Report>>,
    notified: bool,
    result: Option<Report>,
}
thread_local! {
    static STATE: RefCell<State> = RefCell::new(State {policy: Policy::load(), ..State::default()});
}

pub(super) unsafe fn create() -> Result<()> {
    // The primary action comes first in the tab order, followed by the
    // release links, preferences, support and author links.
    for id in [
        HERO,
        ICON,
        MESSAGE,
        DETAIL,
        INSTALL,
        QUERY,
        RELEASES,
        LATER,
        SKIP,
        PREFERENCES,
        DAILY,
        LINE1,
        BETA,
        LINE2,
        COMMUNITY,
        FEEDBACK,
        BUG,
        ISSUES,
        STAR,
        WELCOME,
        LINE3,
        AUTHOR,
        WEBSITE,
        PROFILE,
    ] {
        let (class, style) = match id {
            HERO | ICON | LINE1 | LINE2 | LINE3 => (w!("STATIC"), WINDOW_STYLE(0x0d)), // SS_OWNERDRAW
            DAILY | BETA => (w!("BUTTON"), WS_TABSTOP | WINDOW_STYLE(BS_CHECKBOX as u32)),
            QUERY | RELEASES | SKIP | LATER | INSTALL | FEEDBACK | BUG | ISSUES | STAR
            | WEBSITE | PROFILE | WELCOME => (w!("BUTTON"), WS_TABSTOP),
            MESSAGE => (w!("STATIC"), WINDOW_STYLE(0x4080)), // SS_ENDELLIPSIS | SS_NOPREFIX
            _ => (w!("STATIC"), WINDOW_STYLE(0x80)),         // SS_NOPREFIX
        };
        add(id, class, "", style)?;
    }
    Ok(())
}

pub(super) fn heading(id: usize) -> bool {
    matches!(id, MESSAGE | COMMUNITY | PREFERENCES)
}

pub(super) fn on_banner(id: usize) -> bool {
    matches!(
        id,
        MESSAGE | DETAIL | INSTALL | QUERY | RELEASES | SKIP | LATER
    )
}

pub(super) fn muted(id: usize) -> bool {
    matches!(id, AUTHOR | DETAIL)
}

pub(super) fn switch(id: usize) -> bool {
    matches!(id, DAILY | BETA)
}

pub(super) unsafe fn primary(id: usize) -> bool {
    id == INSTALL || (id == QUERY && !IsWindowVisible(control(INSTALL)).as_bool())
}

pub(super) fn link(id: usize) -> bool {
    matches!(
        id,
        QUERY | RELEASES | SKIP | LATER | STAR | WEBSITE | PROFILE | WELCOME
    )
}

pub(super) fn glyph(id: usize) -> Option<&'static str> {
    Some(match id {
        FEEDBACK => "\u{e8bd}",
        BUG => "\u{e7ba}",
        ISSUES => "\u{e71d}",
        STAR => "\u{e734}",
        WELCOME => "\u{ea80}",
        RELEASES | WEBSITE | PROFILE => "\u{e8a7}",
        _ => return None,
    })
}

pub(super) fn drawn(id: usize) -> bool {
    matches!(id, HERO | ICON | LINE1 | LINE2 | LINE3)
}

pub(super) unsafe fn draw(item: &DRAWITEMSTRUCT) {
    let c = Canvas::new(item.rcItem.right, item.rcItem.bottom);
    let p = appearance::palette();
    match item.CtlID as usize {
        HERO => {
            c.fill(0, 0, c.w, c.h, p.bg);
            let title = Font::new(scale(23), 600);
            let version = Font::new(scale(14), 400);
            c.font(&title);
            c.text(
                0,
                scale(4),
                tr!("About joltmon", "Giới thiệu joltmon"),
                p.text,
            );
            c.font(&version);
            c.text_right(
                c.w,
                scale(12),
                concat!(
                    "v",
                    env!("CARGO_PKG_VERSION"),
                    "   ·   Windows x64   ·   MIT"
                ),
                p.dim,
            );
            c.release_font();
        }
        ICON => {
            c.fill(0, 0, c.w, c.h, banner_color());
            let icon = Font::with_face(scale(25), 400, "Segoe MDL2 Assets");
            c.font(&icon);
            let (w, h) = c.measure("\u{e895}");
            c.text((c.w - w) / 2, (c.h - h) / 2, "\u{e895}", p.accent);
            c.release_font();
        }
        _ => c.fill(0, 0, c.w, c.h, p.divider),
    }
    c.blit(item.hDC);
}

pub(super) fn notify() -> bool {
    STATE.with_borrow(|s| s.policy.available.is_some() && s.policy.notify(now()))
}

const BANNER_TOP: i32 = 124;
const BANNER_HEIGHT: i32 = 119;

pub(super) fn banner_color() -> COLORREF {
    let p = appearance::palette();
    if p.contrast {
        p.bg
    } else {
        crate::gdi::blend(p.accent, p.bg, 0.07)
    }
}

pub(super) unsafe fn background(dc: windows::Win32::Graphics::Gdi::HDC) {
    let mut bounds = RECT::default();
    if GetClientRect(control(HERO), &mut bounds).is_err() || bounds.right == 0 {
        return;
    }
    let p = appearance::palette();
    let c = Canvas::new(bounds.right, scale(BANNER_HEIGHT));
    c.fill(0, 0, c.w, c.h, p.bg);
    let rect = |i| RECT {
        left: i,
        top: i,
        right: c.w - i,
        bottom: c.h - i,
    };
    let edge = if p.contrast {
        p.divider
    } else {
        crate::gdi::blend(p.accent, p.bg, 0.24)
    };
    c.rounded(rect(0), scale(10), edge);
    c.rounded(rect(1), scale(10), banner_color());
    let offset = viewport::offset();
    c.blit_at(dc, scale(24) - offset.x, scale(BANNER_TOP) - offset.y);
}

pub(super) const MIN_HEIGHT: i32 = 566;

pub(super) unsafe fn layout(width: i32, height: i32) {
    let left = scale(24);
    let place = |id, x, y, w, h| {
        viewport::place(id, left + x, scale(y), w, scale(h));
    };
    place(HERO, 0, 74, width, 44);
    let action = scale(226);
    let right = width - action - scale(18);
    let text = scale(62);
    place(ICON, scale(14), BANNER_TOP + 12, scale(38), 48);
    place(MESSAGE, text, BANNER_TOP + 12, right - text - scale(8), 25);
    place(DETAIL, text, BANNER_TOP + 39, right - text - scale(8), 40);
    place(INSTALL, right, BANNER_TOP + 18, action, 40);
    // The check button becomes a secondary action once we have an offer.
    let offer = IsWindowVisible(control(INSTALL)).as_bool();
    let links = BANNER_TOP + 80;
    let gap = ((width - scale(632)) / 3).clamp(0, scale(18));
    if offer {
        place(QUERY, scale(12), links, scale(140), 30);
        place(RELEASES, scale(152) + gap, links, scale(155), 30);
    } else {
        place(QUERY, right, BANNER_TOP + 18, action, 40);
        place(RELEASES, scale(12), links, scale(162), 30);
    }
    place(LATER, scale(307) + 2 * gap, links, scale(156), 30);
    place(SKIP, scale(463) + 3 * gap, links, scale(158), 30);

    let extra = ((height - scale(MIN_HEIGHT)) * 10 / scale(50)).clamp(0, 12);
    let preferences = BANNER_TOP + BANNER_HEIGHT + 13 + extra;
    place(PREFERENCES, 0, preferences, width, 24);
    place(DAILY, 0, preferences + 26, width, 35);
    place(LINE1, 0, preferences + 63, width, 1);
    place(BETA, 0, preferences + 66, width, 35);
    let help = preferences + 120 + extra;
    place(LINE2, 0, help - 12, width, 1);
    place(COMMUNITY, 0, help, width, 24);
    let step = (width + scale(12)) / 3;
    for (i, id) in [FEEDBACK, BUG, ISSUES].into_iter().enumerate() {
        place(id, i as i32 * step, help + 31, step - scale(12), 37);
    }
    place(STAR, 0, help + 76, scale(172), 32);
    place(WELCOME, scale(186), help + 76, scale(205), 32);
    let footer = height - scale(if width >= scale(800) { 54 } else { 77 });
    viewport::place(LINE3, left, footer, width, 1);
    viewport::place(AUTHOR, left, footer + scale(13), scale(151), scale(24));
    viewport::place(
        WEBSITE,
        left + scale(155),
        footer + scale(7),
        scale(151),
        scale(32),
    );
    viewport::place(
        PROFILE,
        left + scale(320),
        footer + scale(7),
        scale(153),
        scale(32),
    );
    let status_x = if width >= scale(800) {
        width - scale(298)
    } else {
        0
    };
    let status_y = if status_x > 0 { 13 } else { 38 };
    viewport::place(
        STATUS,
        left + status_x,
        footer + scale(status_y),
        width - status_x,
        scale(36),
    );
}

pub(super) unsafe fn show_page(active: bool) {
    show(TITLE, !active);
    show(INFO, !active);
    for id in CONTROLS {
        show(id, active);
    }
    if !active {
        return;
    }
    label(
        HERO,
        concat!("joltmon v", env!("CARGO_PKG_VERSION"), " · MIT"),
    );
    label(PREFERENCES, tr!("Update preferences", "Tùy chọn cập nhật"));
    label(
        DAILY,
        tr!("Check for updates daily", "Kiểm tra cập nhật hằng ngày"),
    );
    label(BETA, tr!("Include beta releases", "Bao gồm các bản beta"));
    label(LATER, tr!("Remind me tomorrow", "Nhắc lại ngày mai"));
    label(COMMUNITY, tr!("Help and feedback", "Trợ giúp và góp ý"));
    label(FEEDBACK, tr!("Send &feedback", "Gửi gó&p ý"));
    label(BUG, tr!("&Report an issue", "Báo &lỗi"));
    label(ISSUES, tr!("Browse &issues", "&Xem các vấn đề"));
    label(
        AUTHOR,
        &format!("{} {}", tr!("By", "Tác giả"), env!("CARGO_PKG_AUTHORS")),
    );
    label(WEBSITE, "azadshaikh.com");
    label(PROFILE, tr!("GitHub profile", "Hồ sơ GitHub"));
    label(WELCOME, tr!("Show &welcome tip", "Xem lại hướng dẫn"));
    label(STAR, tr!("Star &on GitHub", "Gắn &sao trên GitHub"));
    label(
        STATUS,
        tr!(
            "Update checks send no sensor readings.",
            "Không gửi chỉ số khi kiểm tra cập nhật."
        ),
    );
    render();
}

#[derive(Clone, Copy, PartialEq)]
enum UpdateAction {
    Restart,
    Installer,
    Portable,
}

impl UpdateAction {
    fn current() -> Self {
        if install::supported() {
            Self::Restart
        } else if install::running_installation() {
            Self::Installer
        } else {
            Self::Portable
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Restart => tr!("Update and restart", "Cập nhật và khởi động lại"),
            Self::Installer => tr!("Download installer", "Tải trình cài đặt"),
            Self::Portable => tr!("Download portable ZIP", "Tải bản ZIP di động"),
        }
    }

    fn download_url(self, tag: &str) -> Option<String> {
        updates::version(tag)?;
        let file = match self {
            Self::Installer => "joltmon.exe",
            Self::Portable => "joltmon-portable.zip",
            Self::Restart => return None,
        };
        Some(format!("{}/download/{tag}/{file}", url(RELEASES)?))
    }
}

unsafe fn render() {
    render_for(UpdateAction::current());
}

unsafe fn render_for(action: UpdateAction) {
    STATE.with_borrow(|s| {
        let installing = s.transfer.is_some();
        let pending = s.pending.is_some() || installing;
        for id in [INSTALL, SKIP, LATER, QUERY, BETA] {
            let _ = EnableWindow(control(id), !pending);
        }
        let p = &s.policy;
        send(DAILY, BM_SETCHECK, p.daily as usize, 0);
        send(BETA, BM_SETCHECK, p.beta as usize, 0);
        let available = p.available.as_deref();
        let notify = p.notify(now());
        show(INSTALL, available.is_some());
        show(SKIP, available.is_some());
        show(LATER, notify);
        label(
            SKIP,
            if notify {
                tr!("Skip this version", "Bỏ qua phiên bản này")
            } else {
                tr!("Restore notification", "Bật lại thông báo")
            },
        );
        label(QUERY, tr!("Check for &updates", "&Kiểm tra cập nhật"));
        label(
            INSTALL,
            if installing {
                tr!("Updating…", "Đang cập nhật…")
            } else {
                action.label()
            },
        );
        label(RELEASES, tr!("Release notes", "Ghi chú phát hành"));
        let (title, detail) = if installing {
            (
                tr!("Updating joltmon", "Đang cập nhật joltmon"),
                tr!(
                    "Verifying the download before restarting.",
                    "Đang xác minh trước khi khởi động lại."
                ),
            )
        } else if s.failed_update {
            (
                tr!("Update stopped", "Đã dừng cập nhật"),
                tr!(
                    "Try again or check the release files on GitHub.",
                    "Thử lại hoặc xem bản phát hành trên GitHub."
                ),
            )
        } else if pending {
            (
                tr!("Checking for updates…", "Đang kiểm tra cập nhật…"),
                tr!(
                    "Looking for a new version on GitHub.",
                    "Đang tìm phiên bản mới trên GitHub."
                ),
            )
        } else if matches!(s.result, Some(Report::Failed | Report::Inaccessible)) {
            (
                tr!("Couldn’t check for updates", "Không thể kiểm tra cập nhật"),
                tr!(
                    "Check your connection and try again.",
                    "Kiểm tra kết nối rồi thử lại."
                ),
            )
        } else if available.is_some() {
            let detail = if p.skipped() {
                tr!("You skipped this version.", "Bạn đã bỏ qua phiên bản này.")
            } else if !notify {
                tr!(
                    "Reminder set for this version.",
                    "Đã đặt lời nhắc cho phiên bản này."
                )
            } else {
                match action {
                    UpdateAction::Restart => tr!(
                        "Ready to install. joltmon will restart automatically.",
                        "Sẵn sàng cài đặt. joltmon sẽ tự khởi động lại."
                    ),
                    UpdateAction::Installer => tr!(
                        "Run the installer to update this build manually.",
                        "Chạy trình cài đặt để cập nhật thủ công."
                    ),
                    UpdateAction::Portable if crate::autostart::installed() => tr!(
                        "To update and restart, exit this copy and open joltmon from Start.",
                        "Để tự cập nhật, hãy thoát bản này rồi mở joltmon từ menu Start."
                    ),
                    UpdateAction::Portable => tr!(
                        "Exit joltmon before replacing the files with the contents of the ZIP.",
                        "Thoát joltmon trước khi thay tệp bằng nội dung bản ZIP."
                    ),
                }
            };
            (tr!("Update available", "Có bản cập nhật"), detail)
        } else {
            match s.result {
                Some(Report::Current) => (
                    tr!("You’re up to date", "Bạn đang dùng bản mới nhất"),
                    tr!(
                        "The latest version is installed.",
                        "Đã cài phiên bản mới nhất."
                    ),
                ),
                Some(Report::Empty) => (
                    tr!("No releases found", "Chưa có bản phát hành"),
                    tr!("Check again later.", "Vui lòng kiểm tra lại sau."),
                ),
                _ => (
                    tr!("Software updates", "Cập nhật phần mềm"),
                    tr!(
                        "Check GitHub for a newer version of joltmon.",
                        "Tìm phiên bản joltmon mới trên GitHub."
                    ),
                ),
            }
        };
        if let Some(tag) = available.filter(|_| !pending) {
            label(MESSAGE, &format!("{title}  ·  {tag}"));
        } else {
            label(MESSAGE, title);
        }
        label(DETAIL, detail);
    });
}

impl State {
    fn download(&mut self) {
        if self.transfer.is_some() || self.pending.is_some() || !install::supported() {
            return;
        }
        let Some(tag) = self.policy.available.clone() else {
            return;
        };
        let (tx, rx) = channel();
        self.transfer = Some(rx);
        self.failed_update = false;
        let _ = std::thread::Builder::new().spawn(move || {
            let _ = tx.send(install::prepare(&tag));
        });
    }

    fn start(&mut self, time: u32) {
        if self.pending.is_some() || self.transfer.is_some() {
            return;
        }
        let (tx, rx) = channel();
        self.pending = Some(rx);
        self.failed_update = false;
        self.policy.started(time);
        let beta = self.policy.beta;
        // If thread creation fails poll handles the disconnected channel.
        let _ = std::thread::Builder::new().spawn(move || {
            let _ = tx.send(updates::check(beta));
        });
    }

    fn tick(&mut self) -> bool {
        if self.pending.is_none() && !self.policy.daily && self.policy.available.is_none() {
            return false;
        }
        let time = now();
        let mut changed = false;
        if let Some(rx) = &self.pending {
            let result = match rx.try_recv() {
                Ok(report) => report,
                Err(TryRecvError::Disconnected) => Report::Failed,
                Err(TryRecvError::Empty) => return false,
            };
            self.pending = None;
            self.policy.received(&result);
            self.result = Some(result);
            changed = true;
        } else if self.policy.due(time) {
            self.start(time);
            changed = true;
        }
        let notify = self.policy.notify(time);
        changed |= notify != self.notified;
        self.notified = notify;
        changed
    }
}

pub(super) unsafe fn poll() {
    let mut restart = false;
    let changed = STATE.with_borrow_mut(|s| {
        let Some(rx) = &s.transfer else {
            return s.tick();
        };
        match rx.try_recv() {
            Err(TryRecvError::Empty) => return false,
            Ok(Some(handoff)) => restart = handoff.commit(),
            _ => {}
        }
        s.transfer = None;
        s.failed_update = !restart;
        true
    });
    if restart {
        crate::overlay::quit();
        return;
    }
    if changed && !WINDOW.get().is_invalid() && page() == ABOUT {
        render();
        super::layout();
    }
}

fn release_url() -> String {
    STATE.with_borrow(|s| {
        let base = url(RELEASES).unwrap();
        match &s.policy.available {
            Some(tag) if updates::version(tag).is_some() => format!("{base}/tag/{tag}"),
            _ => base.to_owned(),
        }
    })
}

// Only open fixed project and author URLs. No logs, hardware information or settings in the forms.
const TEMPERATURE_REPORT: &str = concat!(
    env!("CARGO_PKG_REPOSITORY"),
    "/issues/new?template=temperature.yml"
);

#[cfg(not(test))]
fn open_link(owner: HWND, target: &str) -> bool {
    let result = unsafe {
        windows::Win32::UI::Shell::ShellExecuteW(
            Some(owner),
            w!("open"),
            &HSTRING::from(target),
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        )
    };
    result.0 as usize > 32
}

#[cfg(test)]
thread_local! {
    pub(crate) static OPENED_LINK: Cell<Option<String>> = const { Cell::new(None) };
}

#[cfg(test)]
fn open_link(_: HWND, target: &str) -> bool {
    OPENED_LINK.set(Some(target.to_owned()));
    true
}

fn link_error() -> &'static str {
    tr!(
        "Couldn’t open the link. Check your default browser.",
        "Không thể mở liên kết. Kiểm tra trình duyệt mặc định."
    )
}

pub(crate) fn report_temperature(owner: HWND) {
    if !open_link(owner, TEMPERATURE_REPORT) {
        unsafe {
            let _ = MessageBoxW(
                Some(owner),
                &HSTRING::from(link_error()),
                crate::identity::NAME,
                MB_OK | MB_ICONWARNING,
            );
        }
    }
}

fn url(id: usize) -> Option<&'static str> {
    Some(match id {
        RELEASES => concat!(env!("CARGO_PKG_REPOSITORY"),"/releases"),
        ISSUES => concat!(env!("CARGO_PKG_REPOSITORY"),"/issues"),
        FEEDBACK => concat!(env!("CARGO_PKG_REPOSITORY"),"/issues/new?title=%5BFeedback%5D%20&body=What%20would%20make%20joltmon%20more%20useful%20to%20you%3F%0A%0A"),
        BUG => concat!(env!("CARGO_PKG_REPOSITORY"),"/issues/new?title=%5BBug%5D%20&body=Steps%20to%20reproduce%0A%0AExpected%20result%0A%0AActual%20result%0A%0A"),
        STAR => env!("CARGO_PKG_REPOSITORY"),
        WEBSITE => "https://azadshaikh.com",
        PROFILE => "https://github.com/azadshaikh",
        _ => return None,
    })
}

pub(super) unsafe fn click(id: usize) {
    if id == INSTALL {
        let action = UpdateAction::current();
        if action != UpdateAction::Restart {
            let target = STATE.with_borrow(|s| {
                if s.transfer.is_some() || s.pending.is_some() {
                    return None;
                }
                action.download_url(s.policy.available.as_deref()?)
            });
            if target.is_some_and(|url| !open_link(WINDOW.get(), &url)) {
                label(STATUS, link_error());
            }
            return;
        }
    }
    if id == WELCOME {
        if !crate::overlay::welcome::replay(WINDOW.get()) {
            label(
                STATUS,
                tr!(
                    "The widget is hidden. Make room on the taskbar and try again.",
                    "Tiện ích đang ẩn. Hãy tạo khoảng trống trên thanh tác vụ rồi thử lại."
                ),
            );
        } else {
            show_page(true);
        }
    } else if matches!(id, QUERY | DAILY | BETA | SKIP | LATER | INSTALL) {
        STATE.with_borrow_mut(|s| {
            if s.transfer.is_some() && id != DAILY {
                return;
            }
            match id {
                INSTALL => s.download(),
                QUERY => s.start(now()),
                DAILY => s.policy.toggle_daily(),
                BETA if s.pending.is_none() => {
                    s.failed_update = false;
                    s.policy.toggle_beta();
                    s.result = None;
                }
                SKIP => s.policy.skip_or_restore(now()),
                LATER => s.policy.remind(now()),
                _ => {}
            }
            s.notified = s.policy.notify(now());
        });
        if id == LATER {
            let _ = SetFocus(Some(control(SKIP)));
        }
        render();
        super::layout();
    } else if let Some(target) = url(id) {
        let target = if id == RELEASES {
            release_url()
        } else {
            target.to_owned()
        };
        if !open_link(WINDOW.get(), &target) {
            label(STATUS, link_error());
        }
    }
}

#[cfg(test)]
pub(super) unsafe fn exercise() {
    assert!(IsWindowVisible(control(HERO)).as_bool());
    let mut version = [0u16; 128];
    let len = send(
        HERO,
        WM_GETTEXT,
        version.len(),
        version.as_mut_ptr() as isize,
    ) as usize;
    assert_eq!(
        String::from_utf16_lossy(&version[..len]),
        concat!("joltmon v", env!("CARGO_PKG_VERSION"), " · MIT")
    );
    assert!(!IsWindowVisible(control(TITLE)).as_bool());
    assert!(STATE.with_borrow(|s| s.pending.is_none() && s.result.is_none()));
    assert!(url(QUERY).is_none());
    assert!(IsWindowVisible(control(WELCOME)).as_bool());
    assert!(url(WELCOME).is_none());
    for id in [RELEASES, FEEDBACK, BUG, ISSUES, STAR] {
        assert!(IsWindowVisible(control(id)).as_bool());
        assert!(url(id)
            .unwrap()
            .starts_with("https://github.com/joltmon/joltmon"));
    }
    assert_ne!(url(FEEDBACK), url(BUG));
    for id in [AUTHOR, WEBSITE, PROFILE] {
        assert!(IsWindowVisible(control(id)).as_bool());
    }
    assert_eq!(url(WEBSITE), Some("https://azadshaikh.com"));
    assert_eq!(url(PROFILE), Some("https://github.com/azadshaikh"));
    assert!(url(AUTHOR).is_none());
    let enabled =
        || windows::Win32::UI::Input::KeyboardAndMouse::IsWindowEnabled(control(QUERY)).as_bool();
    assert!(enabled());
    let has_release = || STATE.with_borrow(|s| s.policy.available.is_some());
    capture("about-start");
    assert!(!notify() && !has_release());
    assert!(!Policy::load().daily && !Policy::load().beta);
    click(BETA);
    assert!(Policy::load().beta);
    click(BETA);
    // Simulate a completed check today before opting in so the test remains offline.
    STATE.with_borrow_mut(|s| s.policy.started(now()));
    click(DAILY);
    assert!(Policy::load().daily && !Policy::load().due(now()));
    click(DAILY);
    assert!(!Policy::load().daily);
    let (tx, rx) = channel();
    STATE.with_borrow_mut(|s| s.pending = Some(rx));
    render();
    assert!(!enabled());
    click(QUERY);
    tx.send(Report::Available("v2.1.0".into())).unwrap();
    super::refresh();
    assert!(enabled());
    assert!(IsWindowVisible(control(INSTALL)).as_bool());
    assert!(IsWindowVisible(control(QUERY)).as_bool());
    capture("about");
    click(INSTALL);
    assert_eq!(
        OPENED_LINK.take().as_deref(),
        Some("https://github.com/joltmon/joltmon/releases/download/v2.1.0/joltmon-portable.zip")
    );
    assert!(STATE.with_borrow(|s| s.transfer.is_none()));
    render_for(UpdateAction::Restart);
    assert!(primary(INSTALL) && !primary(QUERY));
    capture("about-installed");
    let choice = i18n::choice();
    i18n::set_choice(i18n::Choice::Vi);
    localize();
    show_page(true);
    render_for(UpdateAction::Restart);
    capture("about-vi");
    i18n::set_choice(choice);
    localize();
    show_page(true);
    let rect = |id| {
        let mut bounds = RECT::default();
        GetWindowRect(control(id), &mut bounds).unwrap();
        bounds
    };
    let verify_layout = || {
        for (above, below) in [
            (HERO, MESSAGE),
            (DETAIL, RELEASES),
            (INSTALL, SKIP),
            (RELEASES, PREFERENCES),
            (DAILY, LINE1),
            (LINE1, BETA),
            (BETA, COMMUNITY),
            (ISSUES, WELCOME),
            (WELCOME, LINE3),
            (LINE3, PROFILE),
        ] {
            assert!(
                rect(above).bottom <= rect(below).top,
                "overlapping controls {above} and {below}"
            );
        }
        assert!(rect(LATER).right <= rect(SKIP).left);
        assert!(rect(DETAIL).right < rect(INSTALL).left);
        assert!(rect(QUERY).right <= rect(RELEASES).left);
        assert!(rect(RELEASES).right <= rect(LATER).left);
        assert!(rect(SKIP).right <= rect(HERO).right);
    };
    verify_layout();
    let mut original = RECT::default();
    GetWindowRect(WINDOW.get(), &mut original).unwrap();
    let resize = |width, height| {
        SetWindowPos(
            WINDOW.get(),
            None,
            0,
            0,
            width,
            height,
            SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE,
        )
        .unwrap();
    };
    resize(scale(715), scale(624));
    verify_layout();
    capture("about-compact");
    resize(scale(560), scale(360));
    verify_layout();
    resize(
        original.right - original.left,
        original.bottom - original.top,
    );
    let mut text = [0u16; 64];
    let n = GetWindowTextW(control(MESSAGE), &mut text) as usize;
    assert!(String::from_utf16_lossy(&text[..n]).contains("v2.1.0"));
    assert!(STATE
        .with_borrow(|s| s.pending.is_none() && matches!(s.result, Some(Report::Available(_)))));
    let (tx, rx) = channel();
    STATE.with_borrow_mut(|s| s.pending = Some(rx));
    drop(tx);
    super::refresh();
    assert!(enabled());
    assert!(STATE.with_borrow(|s| matches!(s.result, Some(Report::Failed))));
    assert!(notify(), "a failed refresh should keep the known release");
    assert_eq!(
        release_url(),
        "https://github.com/joltmon/joltmon/releases/tag/v2.1.0"
    );
    assert!(IsWindowVisible(control(LATER)).as_bool());
    assert!(
        IsWindowVisible(control(INSTALL)).as_bool(),
        "portable update stays available after a failed check"
    );
    let (tx, rx) = channel();
    STATE.with_borrow_mut(|s| s.transfer = Some(rx));
    render();
    assert!(!enabled());
    drop(tx);
    super::refresh();
    assert!(enabled());
    assert!(STATE.with_borrow(|s| s.failed_update && s.transfer.is_none()));
    assert!(
        notify(),
        "a failed download should leave the release available"
    );
    click(LATER);
    assert!(!notify() && !IsWindowVisible(control(LATER)).as_bool());
    assert!(IsWindowVisible(control(INSTALL)).as_bool());
    click(BETA);
    click(BETA);
    STATE.with_borrow_mut(|s| s.policy.received(&Report::Available("v2.1.0".into())));
    let saved = Policy::load();
    assert!(!saved.notify(now()) && saved.notify(now() + 86_401));
    click(SKIP); // restore
    assert!(notify());
    click(SKIP);
    assert!(!notify() && Policy::load().skipped());
    click(BETA);
    STATE.with_borrow_mut(|s| {
        s.policy
            .received(&Report::Available("v2.2.0-beta.1".into()));
        assert!(
            s.policy.notify(now()),
            "a different tag has its own notification"
        );
    });
    click(SKIP);
    click(BETA);
    STATE.with_borrow_mut(|s| {
        s.policy = Policy::load();
        s.policy.received(&Report::Available("v2.1.0".into()));
        assert!(s.policy.skipped() && Policy::load().skipped());
    });
    click(SKIP); // restoring stable does not restore the skipped beta
    assert!(notify());
    click(BETA);
    STATE.with_borrow_mut(|s| {
        s.policy
            .received(&Report::Available("v2.2.0-beta.1".into()));
        assert!(s.policy.skipped());
        s.policy
            .received(&Report::Available("v2.2.0-BETA.1".into()));
        assert!(s.policy.notify(now()), "release tags are case-sensitive");
    });
    click(BETA);
    STATE.with_borrow_mut(|s| {
        s.policy.received(&Report::Available("v2.2.0".into()));
    });
    assert!(notify() && Policy::load().notify(now()));
    // Simulate the cached tag + MutedUntil pair written by a Beta 3 profile.
    crate::overlay::write_setting(crate::identity::UPDATES, w!("MutedUntil"), u32::MAX);
    STATE.with_borrow_mut(|s| {
        s.policy = Policy::load();
        assert!(s.policy.skipped());
        s.policy.received(&Report::Current);
        s.policy.received(&Report::Available("v2.2.0".into()));
        assert!(s.policy.skipped());
    });
    click(BETA);
    assert!(!notify() && !has_release());
    click(BETA);
    let (tx, rx) = channel();
    STATE.with_borrow_mut(|s| s.pending = Some(rx));
    DestroyWindow(WINDOW.get()).unwrap();
    tx.send(Report::Available("v2.3.0".into())).unwrap();
    super::refresh();
    assert!(super::update_available());
    super::open(0);
    assert_eq!(page(), 0);
    super::show_update_if_available();
    assert_eq!(page(), ABOUT);
    assert!(IsWindowVisible(control(SKIP)).as_bool());
    STATE.with_borrow_mut(|s| s.policy.received(&Report::Current));
    assert!(!notify() && Policy::load().available.is_none());
    STATE.replace(State::default());
    render();
    assert!(primary(QUERY) && !IsWindowVisible(control(INSTALL)).as_bool());
}

#[test]
fn manual_downloads_require_a_valid_release_tag() {
    assert_eq!(
        UpdateAction::Installer
            .download_url("v1.2.0-beta.1")
            .as_deref(),
        Some("https://github.com/joltmon/joltmon/releases/download/v1.2.0-beta.1/joltmon.exe")
    );
    for action in [UpdateAction::Installer, UpdateAction::Portable] {
        for bad in ["", "../latest", "v1.2.3/foo", "v1.2.3?asset=other"] {
            assert!(action.download_url(bad).is_none());
        }
    }
    assert!(UpdateAction::Restart.download_url("v1.2.3").is_none());
}

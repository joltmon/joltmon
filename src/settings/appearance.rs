use super::*;
use crate::{
    gdi::blend,
    overlay::{displays::Profile, skin::Palette},
};
use windows::Win32::{
    Graphics::{Dwm::*, Gdi::*},
    UI::{
        Input::KeyboardAndMouse::{GetFocus, IsWindowEnabled},
        Shell::{DefSubclassProc, SetWindowSubclass},
    },
};

thread_local! { static COLORS:Cell<Palette>=Cell::new(Palette::brand()); }
pub(super) fn palette() -> Palette {
    COLORS.get()
}
pub(super) fn brand_width(width: i32) -> i32 {
    if width >= scale(850) {
        scale(146)
    } else {
        0
    }
}
pub(super) unsafe fn apply() {
    let mut p = Palette::resolve(Profile::load());
    // Use a soft neutral surface on standard themes. Preserve navy and contrast.
    if !p.contrast && p.bg == rgb(0, 0, 0) {
        p.bg = rgb(22, 24, 29);
        p.panel = rgb(35, 38, 45);
        p.divider = rgb(59, 63, 73);
    }
    COLORS.set(p);
    let dark = i32::from(p.bg.0 & 255 < 128);
    let _ = DwmSetWindowAttribute(
        WINDOW.get(),
        DWMWA_USE_IMMERSIVE_DARK_MODE,
        (&dark as *const i32).cast(),
        4,
    );
    send(LIST, LVM_SETBKCOLOR, 0, p.panel.0 as isize);
    send(LIST, LVM_SETTEXTBKCOLOR, 0, p.panel.0 as isize);
    send(LIST, LVM_SETTEXTCOLOR, 0, p.text.0 as isize);
    let _ = RedrawWindow(
        Some(WINDOW.get()),
        None,
        None,
        RDW_INVALIDATE | RDW_ERASE | RDW_ALLCHILDREN,
    );
}
pub(super) unsafe fn background(h: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let p = palette();
    let dc = HDC(w.0 as _);
    let brush = GetStockObject(DC_BRUSH);
    let field = matches!(msg, WM_CTLCOLOREDIT | WM_CTLCOLORLISTBOX);
    let bg = if field { p.panel } else { p.bg };
    SetDCBrushColor(dc, bg);
    if msg == WM_ERASEBKGND {
        let mut r = RECT::default();
        let _ = GetClientRect(h, &mut r);
        FillRect(dc, &r, HBRUSH(brush.0));
        if brand_width(r.right) > 0 {
            let c = Canvas::new(scale(164), scale(64));
            c.fill(0, 0, c.w, c.h, p.bg);
            c.app_icon(scale(24), scale(20), scale(32));
            let title = Font::new(scale(21), 600);
            c.font(&title);
            c.text(scale(65), scale(21), "joltmon", p.text);
            c.release_font();
            c.blit(dc);
        }
        SetDCBrushColor(dc, p.divider);
        FillRect(
            dc,
            &RECT {
                left: scale(24),
                right: r.right - scale(24),
                top: scale(65),
                bottom: scale(65) + 1,
            },
            HBRUSH(brush.0),
        );
        return LRESULT(1);
    }
    let id = GetDlgCtrlID(HWND(l.0 as _)) as usize;
    SetBkColor(dc, bg);
    SetTextColor(
        dc,
        if matches!(id, INFO | STATUS) || (NOTE..NOTE + OPTIONS.len()).contains(&id) {
            p.dim
        } else {
            p.text
        },
    );
    LRESULT(brush.0 as _)
}
pub(super) unsafe fn button(h: HWND) -> bool {
    let mut name = [0; 16];
    let n = GetClassNameW(h, &mut name);
    String::from_utf16_lossy(&name[..n as usize]).eq_ignore_ascii_case("button")
}
unsafe fn caption(h: HWND) -> String {
    let mut buf = [0; 512];
    let n = GetWindowTextW(h, &mut buf);
    String::from_utf16_lossy(&buf[..n as usize])
}
fn rect(c: &Canvas, i: i32) -> RECT {
    RECT {
        left: i,
        top: i,
        right: c.w - i,
        bottom: c.h - i,
    }
}
pub(super) unsafe fn paint_button(c: &Canvas, item: &NMCUSTOMDRAW, focused: bool) {
    let p = palette();
    let h = item.hdr.hwndFrom;
    let id = item.hdr.idFrom;
    let enabled = IsWindowEnabled(h).as_bool();
    let hot = enabled && item.uItemState.contains(CDIS_HOT);
    let checked = matches!(
        GetWindowLongW(h, GWL_STYLE) & 15,
        BS_CHECKBOX | BS_AUTOCHECKBOX
    );
    let font = Font::new(scale(15), if checked && id >= 500 { 400 } else { 600 });
    c.font(&font);
    let text = caption(h).replace("&&", "&");
    let ink = if !enabled {
        p.dim
    } else if id == timeline::CLEAR {
        p.hot
    } else {
        p.text
    };
    let edge = if focused || hot { p.accent } else { p.divider };
    let radius = scale(6);
    if checked {
        let on = send(id, BM_GETCHECK, 0, 0) == 1;
        if hot || focused {
            c.rounded(rect(c, 0), radius, edge);
            c.rounded(rect(c, 1), radius, p.panel);
        }
        let compact = c.w < scale(180);
        let r = scale(if compact { 8 } else { 9 });
        let x = scale(3);
        let y = c.h / 2;
        let w = if compact { r * 3 + scale(3) } else { 4 * r };
        let track = if !enabled {
            p.track
        } else if on {
            p.accent
        } else {
            p.dim
        };
        c.rounded(
            RECT {
                left: x,
                top: y - r,
                right: x + w,
                bottom: y + r,
            },
            r,
            track,
        );
        if !on {
            c.rounded(
                RECT {
                    left: x + 1,
                    top: y - r + 1,
                    right: x + w - 1,
                    bottom: y + r - 1,
                },
                r - 1,
                p.panel,
            );
        }
        let middle = if on { x + w - r } else { x + r };
        let k = r - scale(3);
        c.rounded(
            RECT {
                left: middle - k,
                top: y - k,
                right: middle + k,
                bottom: y + k,
            },
            k,
            if on { p.bg } else { track },
        );
        let left = x + w + scale(8);
        c.text_fit(
            left,
            (c.h - c.measure(&text).1) / 2,
            c.w - left,
            c.h,
            &text,
            ink,
        );
    } else {
        c.rounded(rect(c, 0), radius, edge);
        let fill = if item.uItemState.contains(CDIS_SELECTED) {
            p.track
        } else if hot {
            blend(p.accent, p.panel, 0.12)
        } else {
            p.panel
        };
        c.rounded(rect(c, if focused { scale(2) } else { 1 }), radius, fill);
        let x = ((c.w - c.measure(&text).0) / 2).max(scale(4));
        c.text_fit(x, (c.h - c.measure(&text).1) / 2, c.w - x, c.h, &text, ink);
    }
    c.release_font();
}
pub(super) unsafe fn attach(h: HWND, class: PCWSTR, id: usize) {
    if class.as_wide() == w!("COMBOBOX").as_wide() || id == timeline::GRAPH {
        let _ = SetWindowSubclass(h, Some(surface), id, 0);
    }
}
unsafe extern "system" fn surface(
    h: HWND,
    msg: u32,
    w: WPARAM,
    l: LPARAM,
    id: usize,
    _: usize,
) -> LRESULT {
    if id == timeline::GRAPH {
        if msg == WM_MOUSEMOVE {
            let _ = InvalidateRect(Some(h), None, false);
        }
    } else if !crate::overlay::skin::system_contrast() {
        if matches!(msg, WM_PAINT | WM_PRINTCLIENT | WM_PRINT) {
            let mut ps = PAINTSTRUCT::default();
            let dc = if msg == WM_PAINT {
                BeginPaint(h, &mut ps)
            } else {
                HDC(w.0 as _)
            };
            let mut r = RECT::default();
            let _ = GetClientRect(h, &mut r);
            let p = palette();
            let c = Canvas::new(r.right, r.bottom);
            c.fill(0, 0, c.w, c.h, p.bg);
            c.rounded(
                rect(&c, 0),
                scale(5),
                if GetFocus() == h { p.accent } else { p.divider },
            );
            c.rounded(rect(&c, 1), scale(5), p.panel);
            let font = Font::new(scale(15), 400);
            c.font(&font);
            let mut text = caption(h);
            if id == timeline::DAYS && text.is_empty() {
                text = timeline::saved_days_label();
            }
            c.text_fit(
                scale(9),
                (c.h - c.measure("Ag").1) / 2,
                c.w - scale(38),
                c.h,
                &text,
                if IsWindowEnabled(h).as_bool() {
                    p.text
                } else {
                    p.dim
                },
            );
            let arrow = Font::with_face(scale(11), 400, "Segoe MDL2 Assets");
            c.font(&arrow);
            c.text(c.w - scale(22), (c.h - scale(11)) / 2, "\u{e70d}", p.dim);
            c.release_font();
            c.blit(dc);
            if msg == WM_PAINT {
                let _ = EndPaint(h, &ps);
            }
            return LRESULT(0);
        }
        if matches!(
            msg,
            CB_SETCURSEL
                | WM_SETFOCUS
                | WM_KILLFOCUS
                | WM_ENABLE
                | CB_SHOWDROPDOWN
                | WM_KEYDOWN
                | WM_COMMAND
        ) {
            let _ = InvalidateRect(Some(h), None, false);
        }
    }
    DefSubclassProc(h, msg, w, l)
}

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
    let p = Palette::surface(Profile::load());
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
    let id = if msg == WM_ERASEBKGND {
        0
    } else {
        GetDlgCtrlID(HWND(l.0 as _)) as usize
    };
    let bg = if field {
        p.panel
    } else if about::on_banner(id) {
        about::banner_color()
    } else {
        p.bg
    };
    SetDCBrushColor(dc, bg);
    if msg == WM_ERASEBKGND {
        let mut r = RECT::default();
        let _ = GetClientRect(h, &mut r);
        FillRect(dc, &r, HBRUSH(brush.0));
        let offset = viewport::offset();
        if brand_width(r.right) > 0 {
            let c = Canvas::new(scale(164), scale(64));
            c.fill(0, 0, c.w, c.h, p.bg);
            c.app_icon(scale(24), scale(18), scale(30));
            let title = Font::new(scale(21), 600);
            c.font(&title);
            c.text(scale(63), scale(18), "joltmon", p.text);
            c.fill(scale(151), scale(19), 1, scale(27), p.divider);
            c.release_font();
            c.blit_at(dc, -offset.x, -offset.y);
        }
        SetDCBrushColor(dc, p.divider);
        FillRect(
            dc,
            &RECT {
                left: scale(24),
                right: r.right - scale(24),
                top: scale(65) - offset.y,
                bottom: scale(65) - offset.y + 1,
            },
            HBRUSH(brush.0),
        );
        // Anchor rules to their actual controls, including scrolled and
        // expanded layouts, rather than duplicating the page geometry.
        for (id, gap) in [
            (CHECK + 8, 7),
            (preferences::START, 7),
            (preferences::TEMPERATURE_GROUP, 12),
            (CHECK + 2, 9),
            (timeline::METRIC, 11),
        ] {
            let h = control(id);
            if !IsWindowVisible(h).as_bool() {
                continue;
            }
            let mut bounds = RECT::default();
            let _ = GetWindowRect(h, &mut bounds);
            let mut point = POINT {
                x: bounds.left,
                y: bounds.top,
            };
            let _ = ScreenToClient(WINDOW.get(), &mut point);
            let top = point.y - scale(gap);
            let rule = RECT {
                left: scale(24) - offset.x,
                right: r.right - scale(24),
                top,
                bottom: top + 1,
            };
            FillRect(dc, &rule, HBRUSH(brush.0));
        }
        if IsWindowVisible(control(about::HERO)).as_bool() {
            about::background(dc);
        }
        return LRESULT(1);
    }
    SetBkColor(dc, bg);
    SetTextColor(
        dc,
        if matches!(id, INFO | STATUS)
            || about::muted(id)
            || preferences::muted(id)
            || (NOTE..NOTE + OPTIONS.len()).contains(&id)
        {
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
pub(super) unsafe fn cues(h: HWND) -> bool {
    SendMessageW(h, WM_QUERYUISTATE, None, None).0 & UISF_HIDEACCEL as isize == 0
}

#[test]
fn captions_interpret_shortcuts_and_keep_literal_ampersands() {
    let c = Canvas::new(240, 36);
    let font = Font::new(15, 600);
    c.font(&font);
    for (raw, visible) in [
        ("Send &feedback", "Send feedback"),
        ("&Report an issue", "Report an issue"),
        ("A && B", "A & B"),
        ("Gửi gó&p ý", "Gửi góp ý"),
    ] {
        assert_eq!(c.caption_width(raw), c.measure(visible).0);
    }
    c.release_font();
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
    let primary = about::primary(id) || id == preferences::SAVE;
    let link = !primary
        && (about::link(id)
            || matches!(
                id,
                preferences::ADVANCED | preferences::LIMITS | preferences::REPORT
            ));
    let base = if about::on_banner(id) {
        about::banner_color()
    } else {
        p.bg
    };
    c.fill(0, 0, c.w, c.h, base);
    let font = Font::new(
        scale(if link { 14 } else { 15 }),
        if link || (checked && id >= 500) {
            400
        } else {
            600
        },
    );
    c.font(&font);
    let text = caption(h);
    let ink = if !enabled {
        p.dim
    } else if primary {
        p.bg
    } else if link {
        p.accent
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
        let y = c.h / 2;
        let w = if compact { r * 3 + scale(3) } else { 4 * r };
        let trailing = about::switch(id);
        let x = if trailing {
            c.w - w - scale(5)
        } else {
            scale(3)
        };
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
        let left = if trailing { scale(3) } else { x + w + scale(8) };
        let right = if trailing { x - scale(8) } else { c.w };
        c.caption(left, right - left, &text, ink, cues(h));
    } else {
        let pressed = item.uItemState.contains(CDIS_SELECTED);
        if !link || hot || focused || pressed {
            let fill = if primary && enabled {
                blend(
                    p.text,
                    p.accent,
                    if pressed {
                        0.25
                    } else if hot {
                        0.12
                    } else {
                        0.0
                    },
                )
            } else if pressed {
                p.track
            } else if hot {
                blend(p.accent, base, 0.10)
            } else if link {
                base
            } else if enabled {
                p.bg
            } else {
                p.panel
            };
            let border = if focused {
                p.text
            } else if link || primary {
                fill
            } else {
                edge
            };
            c.rounded(rect(c, 0), radius, border);
            let inset = if focused { scale(2) } else { 1 };
            if focused && primary {
                c.rounded(rect(c, inset), radius, p.bg);
            }
            c.rounded(rect(c, inset + i32::from(focused && primary)), radius, fill);
        }
        let glyph = if id == preferences::REPORT {
            Some("\u{e8a7}")
        } else {
            about::glyph(id)
        };
        let w = c.caption_width(&text);
        let icon_space = if glyph.is_some() && w + scale(30) < c.w {
            scale(23)
        } else {
            0
        };
        let mut x = if link {
            scale(6)
        } else {
            ((c.w - w - icon_space) / 2).max(scale(4))
        };
        if let Some(glyph) = glyph.filter(|_| icon_space > 0) {
            let icon = Font::with_face(scale(15), 400, "Segoe MDL2 Assets");
            c.font(&icon);
            c.text(
                x,
                (c.h - c.measure(glyph).1) / 2,
                glyph,
                if enabled { p.accent } else { ink },
            );
            c.font(&font);
            x += icon_space;
        }
        c.caption(x, c.w - x - scale(2), &text, ink, cues(h));
    }
    c.release_font();
}
// The list's header sends custom draw to the list, not the settings window.
// Let the native header keep its sorting, sizing and keyboard behavior.
unsafe extern "system" fn list(
    h: HWND,
    msg: u32,
    w: WPARAM,
    l: LPARAM,
    _: usize,
    _: usize,
) -> LRESULT {
    if msg == WM_NOTIFY && l.0 != 0 && !crate::overlay::skin::system_contrast() {
        let hdr = &*(l.0 as *const NMHDR);
        if hdr.code == NM_CUSTOMDRAW && hdr.hwndFrom.0 as isize == send(LIST, LVM_GETHEADER, 0, 0) {
            return list_header(&*(l.0 as *const NMCUSTOMDRAW));
        }
    }
    DefSubclassProc(h, msg, w, l)
}

unsafe fn list_header(item: &NMCUSTOMDRAW) -> LRESULT {
    let p = palette();
    if item.dwDrawStage == CDDS_PREPAINT {
        return LRESULT((CDRF_NOTIFYITEMDRAW | CDRF_NOTIFYPOSTPAINT) as isize);
    }
    if item.dwDrawStage == CDDS_POSTPAINT {
        // The header paints a native filler beyond the final column when the
        // scrollbar disappears. Match the rest of the header in dark themes.
        let mut last = RECT::default();
        if SendMessageW(
            item.hdr.hwndFrom,
            HDM_GETITEMRECT,
            Some(WPARAM(columns().len() - 1)),
            Some(LPARAM(&mut last as *mut _ as isize)),
        )
        .0 != 0
            && last.right < item.rc.right
        {
            let rest = RECT {
                left: last.right,
                ..item.rc
            };
            SetDCBrushColor(item.hdc, p.bg);
            FillRect(item.hdc, &rest, HBRUSH(GetStockObject(DC_BRUSH).0));
        }
        return LRESULT(0);
    }
    if item.dwDrawStage != CDDS_ITEMPREPAINT || item.rc.right <= item.rc.left {
        return LRESULT(0);
    }
    let mut buf = [0u16; 96];
    let mut column = HDITEMW {
        mask: HDI_TEXT | HDI_FORMAT,
        pszText: PWSTR(buf.as_mut_ptr()),
        cchTextMax: buf.len() as i32,
        ..Default::default()
    };
    if SendMessageW(
        item.hdr.hwndFrom,
        HDM_GETITEMW,
        Some(WPARAM(item.dwItemSpec)),
        Some(LPARAM(&mut column as *mut _ as isize)),
    )
    .0 == 0
    {
        return LRESULT(0);
    }
    let n = buf.iter().position(|&v| v == 0).unwrap_or(buf.len());
    let text = String::from_utf16_lossy(&buf[..n]);
    let r = item.rc;
    let c = Canvas::new(r.right - r.left, r.bottom - r.top);
    let active = text.ends_with(['↓', '↑']);
    let hot = item.uItemState.contains(CDIS_HOT);
    let bg = if active || hot {
        blend(p.accent, p.bg, 0.11)
    } else {
        p.bg
    };
    c.fill(0, 0, c.w, c.h, bg);
    c.fill(0, c.h - 1, c.w, 1, p.divider);
    c.fill(c.w - 1, 0, 1, c.h, p.divider);
    let font = Font::new(scale(14), 600);
    c.font(&font);
    let pad = scale(6);
    let (tw, th) = c.measure(&text);
    let x = if column.fmt.0 & HDF_RIGHT.0 != 0 {
        (c.w - pad - tw).max(pad)
    } else {
        pad
    };
    c.text_fit(
        x,
        (c.h - th) / 2,
        c.w - x - pad,
        c.h,
        &text,
        if active { p.accent } else { p.text },
    );
    c.release_font();
    c.blit_at(item.hdc, r.left, r.top);
    LRESULT(CDRF_SKIPDEFAULT as isize)
}

pub(super) unsafe fn attach(h: HWND, class: PCWSTR, id: usize) {
    if id == LIST {
        let _ = SetWindowSubclass(h, Some(list), id, 0);
    }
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

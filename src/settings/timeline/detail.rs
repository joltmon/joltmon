use super::*;
use crate::recorder::{Metric, SpikeEvent};

type Key = (u64, u64);
thread_local! {
    static KEYS:RefCell<Vec<(Key,u32)>>=const{RefCell::new(Vec::new())};
    static MARKERS:RefCell<Vec<(i32,Key,usize)>>=const{RefCell::new(Vec::new())};
}
fn key(e: &SpikeEvent) -> Key {
    (e.id, e.started)
}
fn chart(metric: Metric) -> usize {
    match metric {
        Metric::Cpu => 0,
        Metric::Gpu => 1,
        Metric::Ram => 2,
        Metric::Vram => 3,
        Metric::Temp | Metric::CpuTemp => 4,
        Metric::GpuTemp => 5,
    }
}
pub(super) fn visible() -> bool {
    EVENT.get().is_some() || history::with(|s| s.config.apps)
}
pub(super) fn reset_markers() {
    MARKERS.with_borrow_mut(Vec::clear);
}
pub(super) fn marker(x: i32, e: &SpikeEvent) {
    MARKERS.with_borrow_mut(|m| m.push((x, key(e), chart(e.metric))));
}
fn nearest_marker(cursor: i32, current: usize) -> Option<(i32, Key, usize)> {
    MARKERS.with_borrow(|m| {
        m.iter()
            .min_by_key(|(x, _, chart)| ((*x - cursor).abs(), *chart != current))
            .copied()
    })
}
#[test]
fn simultaneous_temperature_markers_prefer_the_displayed_device() {
    assert_eq!(chart(Metric::CpuTemp), 4);
    assert_eq!(chart(Metric::GpuTemp), 5);
    MARKERS.replace(vec![(100, (1, 200), 4), (100, (2, 200), 5)]);
    assert_eq!(nearest_marker(101, 5).unwrap().1, (2, 200));
    assert_eq!(nearest_marker(101, 4).unwrap().1, (1, 200));
    reset_markers();
}
pub(super) unsafe fn pick_marker() {
    let mut cursor = POINT::default();
    let _ = GetCursorPos(&mut cursor);
    let _ = ScreenToClient(control(GRAPH), &mut cursor);
    let hit = nearest_marker(cursor.x, index(METRIC));
    if let Some((x, k, _)) = hit {
        if (x - cursor.x).abs() <= scale(6) {
            select(Some(k));
        }
    }
}
pub(super) unsafe fn choose() {
    let choice = index(EVENTS)
        .checked_sub(1)
        .and_then(|i| KEYS.with_borrow(|keys| keys.get(i).map(|&(k, _)| k)));
    select(choice);
}
unsafe fn select(choice: Option<Key>) {
    EVENT.set(choice);
    OFFSET.set(0);
    if let Some(k) = choice {
        if let Some(metric) = crate::with_monitor(|m| {
            m.recorder
                .events()
                .iter()
                .find(|e| key(e) == k)
                .map(|e| e.metric)
        })
        .flatten()
        {
            send(METRIC, CB_SETCURSEL, chart(metric), 0);
            send(RANGE, CB_SETCURSEL, 0, 0);
        }
    }
    super::super::layout();
    super::refresh(true);
}
pub(super) unsafe fn refresh(force: bool) {
    let keys = crate::with_monitor(|m| {
        m.recorder
            .events()
            .iter()
            .map(|e| (key(e), e.peak.to_bits()))
            .collect::<Vec<_>>()
    })
    .unwrap_or_default();
    if send(EVENTS, CB_GETDROPPEDSTATE, 0, 0) == 0 && (force || KEYS.with_borrow(|v| *v != keys)) {
        let selected = keys.iter().position(|&(k, _)| Some(k) == EVENT.get());
        if selected.is_none() && EVENT.take().is_some() {
            OFFSET.set(0);
            super::super::layout();
        }
        let titles = crate::with_monitor(|m| {
            m.recorder
                .events()
                .iter()
                .map(|e| format!("{}   ·   {}", local(e.started as i64), e.title()))
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
        send(EVENTS, CB_RESETCONTENT, 0, 0);
        let heading = if keys.is_empty() {
            tr!("No recorded spikes", "Chưa ghi sự kiện").to_owned()
        } else {
            format!("{} ({})", tr!("Inspect a spike", "Xem sự kiện"), keys.len())
        };
        for text in std::iter::once(heading).chain(titles) {
            send(
                EVENTS,
                CB_ADDSTRING,
                0,
                HSTRING::from(text).as_ptr() as isize,
            );
        }
        send(EVENTS, CB_SETCURSEL, selected.map_or(0, |i| i + 1), 0);
        let _ = EnableWindow(control(EVENTS), !keys.is_empty());
        KEYS.replace(keys);
    }
    if let Some((_, at)) = EVENT.get() {
        OFFSET.set((history::now() - at as i64 - 450).max(0));
    }
}
fn format_peak(metric: usize, v: f64) -> String {
    match metric {
        2 | 3 | 7 => format!("{:.1} MiB", v / 1048576.),
        12 | 13 => format!("{:.2} MiB/s", v / 1048576.),
        _ => format!("{v:.1}%"),
    }
}
pub(super) fn draw(item: &DRAWITEMSTRUCT) {
    let p = appearance::palette();
    let c = Canvas::new(item.rcItem.right, item.rcItem.bottom);
    c.fill(0, 0, c.w, c.h, p.bg);
    c.rounded(item.rcItem, scale(10), p.panel);
    let title = Font::new(scale(15), 600);
    let body = Font::new(scale(13), 400);
    let event = EVENT.get().and_then(|k| {
        crate::with_monitor(|m| {
            m.recorder
                .events()
                .iter()
                .find(|e| key(e) == k)
                .map(|e| (e.title(), e.coverage(), e.contributors(5)))
        })
        .flatten()
    });
    let (heading, coverage, rows) = event.unwrap_or_else(|| {
        history::with(|s| {
            let metric = s.report.as_ref().map_or(0, |r| r.query.metric);
            let label = match metric {
                1 | 5 => "GPU",
                2 | 7 => "RAM",
                3 => "VRAM",
                12 => tr!("Read I/O", "Đọc I/O"),
                13 => tr!("Write I/O", "Ghi I/O"),
                _ => "CPU",
            };
            let rows = s
                .report
                .as_ref()
                .into_iter()
                .flat_map(|r| r.ranking.iter())
                .map(|a| {
                    (
                        a.name.clone(),
                        format!("{} · {}m", format_peak(metric, a.peak), a.minutes),
                    )
                })
                .collect();
            (
                format!("{} · {label}", tr!("App peaks", "Đỉnh ứng dụng")),
                tr!(
                    "Sampled top five · minutes seen",
                    "5 ứng dụng · số phút ghi"
                )
                .to_owned(),
                rows,
            )
        })
    });
    let pad = scale(14);
    let width = c.w - 2 * pad;
    c.font(&title);
    c.text_fit(pad, scale(12), width, scale(22), &heading, p.text);
    c.font(&body);
    c.text_fit(pad, scale(35), width, scale(20), &coverage, p.dim);
    if rows.is_empty() {
        c.text_fit(
            pad,
            scale(75),
            width,
            scale(22),
            tr!("No app samples in this range", "Không có mẫu ứng dụng"),
            p.dim,
        );
    }
    for (i, (name, value)) in rows.iter().enumerate() {
        let y = scale(62) + i as i32 * ((c.h - scale(66)) / 5).min(scale(38));
        c.fill(pad, y - scale(5), width, 1, p.divider);
        c.text_fit(
            pad,
            y,
            width - c.measure(value).0 - scale(6),
            scale(23),
            name,
            p.text,
        );
        c.text_right(c.w - pad, y, value, p.accent);
    }
    c.release_font();
    c.blit(item.hDC);
}

//! Opt-in local spike recorder and threshold alert source.
//! Metrics and top app names stay on this PC. Disabling retries any pending deletion.
mod storage;
use crate::apps::{self, Access, Snapshot as AppSnapshot};
use crate::features::{self, ALERTS, RECORDER};
use crate::metrics::Snapshot;
use crate::overlay::displays::Limits;
use crate::sensors::{self, Hub, TemperatureSample};
use std::collections::{HashMap, VecDeque};
#[cfg(test)]
use std::fs;
use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const BEFORE: usize = 30;
const AFTER: usize = 30;
const MAX_EVENTS: usize = 20;
const ALERT_COOLDOWN: Duration = Duration::from_secs(60);
const MAGIC: &[u8] = b"OWLSPK1\0";
const TEMP_SOURCES: &[u8] = b"TMP1";
const MAX_NAME_BYTES: usize = 1024;
const MAX_FRAME_APPS: usize = 32;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Metric {
    Cpu = 0,
    Gpu = 1,
    Vram = 2,
    Ram = 3,
    Temp = 4, // Old events did not specify a device.
    CpuTemp = 5,
    GpuTemp = 6,
}

impl Metric {
    const LIVE: [Self; 6] = [
        Self::Cpu,
        Self::Gpu,
        Self::Vram,
        Self::Ram,
        Self::CpuTemp,
        Self::GpuTemp,
    ];

    fn from_u8(v: u8) -> Option<Self> {
        Some(match v {
            0 => Self::Cpu,
            1 => Self::Gpu,
            2 => Self::Vram,
            3 => Self::Ram,
            4 => Self::Temp,
            5 => Self::CpuTemp,
            6 => Self::GpuTemp,
            _ => return None,
        })
    }
    pub fn name(self) -> String {
        match self {
            Self::Cpu => tr!("CPU", "CPU"),
            Self::Gpu => tr!("GPU", "GPU"),
            Self::Vram => tr!("VRAM", "VRAM"),
            Self::Ram => tr!("RAM", "RAM"),
            Self::Temp => tr!("Temperature", "Nhiệt độ"),
            Self::CpuTemp => tr!("CPU temperature", "Nhiệt độ CPU"),
            Self::GpuTemp => tr!("GPU temperature", "Nhiệt độ GPU"),
        }
        .into()
    }
    fn frame_value(self, frame: &Frame) -> Option<f32> {
        match self {
            Self::Cpu => frame.cpu,
            Self::Gpu => frame.gpu,
            Self::Vram => frame.vram,
            Self::Ram => frame.ram,
            Self::CpuTemp => frame.temperatures[0],
            Self::GpuTemp => frame.temperatures[1],
            Self::Temp => frame.temperatures.into_iter().flatten().reduce(f32::max),
        }
    }

    fn forget(self, frame: &mut Frame) {
        match self {
            Self::Cpu => frame.cpu = None,
            Self::Gpu => frame.gpu = None,
            Self::Vram => frame.vram = None,
            Self::Ram => frame.ram = None,
            Self::CpuTemp => frame.temperatures[0] = None,
            Self::GpuTemp => frame.temperatures[1] = None,
            Self::Temp => frame.temperatures = [None; 2],
        }
    }

    fn is_temperature(self) -> bool {
        matches!(self, Self::Temp | Self::CpuTemp | Self::GpuTemp)
    }
}

#[derive(Clone, Debug, Default)]
pub struct EventApp {
    pub name: String,
    pub cpu: Option<f32>,
    pub gpu: Option<f32>,
    pub vram: Option<f64>,
    pub ram: Option<f64>,
    pub read: Option<f64>,
    pub write: Option<f64>,
}

#[derive(Clone, Debug, Default)]
pub struct Frame {
    pub at: u64,
    pub cpu: Option<f32>,
    pub gpu: Option<f32>,
    pub vram: Option<f32>,
    pub ram: Option<f32>,
    pub temperatures: [Option<f32>; 2],
    pub battery_pct: Option<u8>,
    pub battery_discharging: bool,
    pub battery_w: Option<f32>,
    pub apps: Vec<EventApp>,
}

#[derive(Clone, Debug)]
pub struct SpikeEvent {
    pub id: u64,
    pub metric: Metric,
    pub threshold: f32,
    pub peak: f32,
    pub started: u64,
    pub frames: Vec<Frame>,
}

impl SpikeEvent {
    pub fn peak_text(&self) -> String {
        match self.metric {
            Metric::Temp | Metric::CpuTemp | Metric::GpuTemp => {
                sensors::temperature(self.peak as f64)
            }
            _ => format!("{:.0}%", self.peak),
        }
    }

    pub fn title(&self) -> String {
        format!("{} {}", self.metric.name(), self.peak_text())
    }

    pub fn contributors(&self, limit: usize) -> Vec<(String, String)> {
        #[derive(Default)]
        struct Agg {
            name: String,
            cpu: f32,
            gpu: f32,
            vram: f64,
            ram: f64,
            read: f64,
            write: f64,
        }
        let qualifies = |frame: &Frame| {
            let Some(value) = self.metric.frame_value(frame) else {
                return false;
            };
            if self.threshold > 0.0 {
                value >= self.threshold
            } else {
                value >= self.peak * 0.9
            }
        };
        // The pre-trigger window can contain a separate, completed burst.
        // Keep it for context, but attribute only the run that reached the
        // trigger and qualifying samples during follow-up.
        let start = self
            .frames
            .iter()
            .rposition(|frame| frame.at < self.started && !qualifies(frame))
            .map_or(0, |i| i + 1);
        let mut map: HashMap<String, Agg> = HashMap::new();
        for frame in self.frames[start..].iter().filter(|f| qualifies(f)) {
            for app in &frame.apps {
                let key = app.name.to_lowercase();
                let a = map.entry(key).or_insert_with(|| Agg {
                    name: app.name.clone(),
                    ..Default::default()
                });
                a.cpu = a.cpu.max(app.cpu.unwrap_or(0.0));
                a.gpu = a.gpu.max(app.gpu.unwrap_or(0.0));
                a.vram = a.vram.max(app.vram.unwrap_or(0.0));
                a.ram = a.ram.max(app.ram.unwrap_or(0.0));
                a.read = a.read.max(app.read.unwrap_or(0.0));
                a.write = a.write.max(app.write.unwrap_or(0.0));
            }
        }
        let mut rows: Vec<(String, f64, String)> = map
            .into_values()
            .filter_map(|a| {
                let (value, text) = match self.metric {
                    Metric::Cpu | Metric::CpuTemp => (a.cpu as f64, format!("{:.0}% CPU", a.cpu)),
                    Metric::Gpu | Metric::GpuTemp => (a.gpu as f64, format!("{:.0}% GPU", a.gpu)),
                    Metric::Vram => (a.vram, format!("{:.0} MiB VRAM", a.vram / 1048576.0)),
                    Metric::Ram => (a.ram, format!("{:.1} GiB RAM", a.ram / 1073741824.0)),
                    Metric::Temp => (
                        (a.cpu + a.gpu) as f64,
                        format!("{:.0}% activity", a.cpu + a.gpu),
                    ),
                };
                (value > 0.01).then_some((a.name, value, text))
            })
            .collect();
        rows.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        rows.truncate(limit);
        rows.into_iter()
            .map(|(name, _, text)| (name, text))
            .collect()
    }

    pub fn top_line(&self) -> Option<String> {
        self.contributors(1)
            .into_iter()
            .next()
            .map(|(name, value)| format!("{name} {value}"))
    }

    pub fn age_text(&self) -> String {
        let now = unix_now();
        let age = now.saturating_sub(self.started);
        if age < 60 {
            tr!("just now", "vừa xong").into()
        } else if age < 3600 {
            format!("{}m {}", age / 60, tr!("ago", "trước"))
        } else if age < 86400 {
            format!("{}h {}", age / 3600, tr!("ago", "trước"))
        } else {
            format!("{}d {}", age / 86400, tr!("ago", "trước"))
        }
    }

    pub fn coverage(&self) -> String {
        let span = self
            .frames
            .first()
            .zip(self.frames.last())
            .map_or(0, |(a, b)| b.at.saturating_sub(a.at));
        format!(
            "{} {} · {} {}",
            self.frames.len(),
            tr!("samples", "mẫu"),
            span,
            tr!("seconds captured", "giây được ghi")
        )
    }
}

#[derive(Clone, Debug)]
pub struct Alert {
    pub id: u64,
    pub metric: Metric,
    pub peak: f32,
    threshold: f32,
    pub top: Option<String>,
}

impl Alert {
    pub fn text(&self) -> String {
        let mut text = match self.metric {
            Metric::Temp | Metric::CpuTemp | Metric::GpuTemp => format!(
                "{} {} {}",
                self.metric.name(),
                sensors::temperature(self.peak as f64),
                tr!("sustained at a critical level", "duy trì ở mức nguy cấp")
            ),
            _ => format!(
                "{} {:.0}% · {} {:.0}%",
                self.metric.name(),
                self.peak,
                tr!("critical threshold", "ngưỡng nguy cấp"),
                self.threshold
            ),
        };
        if let Some(top) = &self.top {
            text.push_str(tr!(" · Top app ", " · Ứng dụng cao nhất "));
            text.push_str(top);
        }
        text
    }
}

/// Each metric has its own trigger, follow-up capture and notification cooldown.
#[derive(Clone, Copy, Default)]
struct Tracker {
    previous: [Option<f32>; 2],
    last_sample: Option<Instant>,
    limit: f32,
    active: Option<Active>,
    last_trigger: Option<Instant>,
}

impl Tracker {
    fn observe(&mut self, value: Option<f32>, limit: f32, sample: Option<Instant>) -> Option<f32> {
        if self.limit != limit {
            self.previous = [None; 2];
            self.limit = limit;
        }
        if let (Some(current), Some(last)) = (sample, self.last_sample) {
            if current <= last {
                return None;
            }
            if sensors::sample_expired(current.duration_since(last)) {
                self.previous = [None; 2];
            }
        }
        self.last_sample = sample;
        let critical = value.filter(|v| limit > 0. && v.is_finite() && *v >= limit);
        let [first, second] = self.previous;
        self.previous = [second, critical];
        Some(first?.max(second?).max(critical?))
    }
}

#[derive(Clone, Copy)]
struct Active {
    id: u64,
    remaining: u8,
}

pub struct Recorder {
    worker: Option<apps::Worker>,
    latest_apps: AppSnapshot,
    storage: Option<PathBuf>,
    loaded: bool,
    save_pending: bool,
    delete_pending: bool,
    was_enabled: bool,
    frames: VecDeque<Frame>,
    events: VecDeque<SpikeEvent>,
    latest_id: u64,
    trackers: [Tracker; 7],
    capacities: [Option<u64>; 2],
    pending_alerts: VecDeque<Alert>,
    last_tick: Option<Instant>,
}

impl Default for Recorder {
    fn default() -> Self {
        Self::with_storage(default_path())
    }
}

fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

fn default_path() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA").map(|base| {
        PathBuf::from(base)
            .join(crate::identity::DATA_DIR)
            .join("events.bin")
    })
}

impl Recorder {
    pub fn with_storage(storage: Option<PathBuf>) -> Self {
        let delete_pending = storage
            .as_ref()
            .is_some_and(|p| p.with_extension("delete").is_file());
        Self {
            worker: None,
            latest_apps: AppSnapshot::default(),
            storage,
            loaded: false,
            save_pending: false,
            delete_pending,
            was_enabled: false,
            frames: VecDeque::with_capacity(BEFORE),
            events: VecDeque::new(),
            latest_id: 0,
            trackers: Default::default(),
            capacities: [None; 2],
            pending_alerts: VecDeque::new(),
            last_tick: None,
        }
    }

    pub fn events(&self) -> &VecDeque<SpikeEvent> {
        &self.events
    }
    #[cfg(test)]
    pub(crate) fn fixture_event(&mut self, at: u64) {
        self.events.push_front(SpikeEvent {
            id: 901,
            metric: Metric::Cpu,
            threshold: 90.,
            peak: 96.,
            started: at,
            frames: vec![Frame {
                at,
                cpu: Some(96.),
                apps: vec![
                    EventApp {
                        name: "Renderer.exe".into(),
                        cpu: Some(65.),
                        ..Default::default()
                    },
                    EventApp {
                        name: "Studio.exe".into(),
                        cpu: Some(24.),
                        ..Default::default()
                    },
                ],
                ..Default::default()
            }],
        });
    }
    pub(crate) fn fresh_apps(&self) -> Option<&AppSnapshot> {
        self.latest_apps
            .fresh_at(Instant::now())
            .then_some(&self.latest_apps)
    }

    pub fn pending_alert(&self) -> Option<Alert> {
        self.pending_alerts.front().cloned()
    }

    pub fn alert_sent(&mut self, id: u64) {
        if self.pending_alerts.front().is_some_and(|a| a.id == id) {
            self.pending_alerts.pop_front();
        }
    }

    #[cfg(test)]
    fn take_alert(&mut self) -> Option<Alert> {
        let alert = self.pending_alert()?;
        self.alert_sent(alert.id);
        Some(alert)
    }

    /// Stop background sampling. Turning the feature off also clears the
    /// local event file, so opting out removes recorded app identities.
    pub fn preferences_changed(&mut self) {
        self.sync_enabled();
    }

    fn sync_enabled(&mut self) {
        if !features::enabled(ALERTS) {
            self.pending_alerts.clear();
        }
        let enabled = features::enabled(RECORDER);
        if !enabled {
            if self.was_enabled {
                self.was_enabled = false;
                self.clear_events();
                self.resume();
                self.loaded = false;
            } else if self.delete_pending {
                self.flush_storage();
            }
            return;
        }
        self.was_enabled = true;
        self.flush_storage();
        if self.worker.is_none() {
            self.worker = apps::Worker::start();
        }
    }

    pub fn resume(&mut self) {
        self.end_window();
        self.pending_alerts.clear();
        self.latest_apps = AppSnapshot::default();
        self.worker = None;
        self.last_tick = None;
    }

    fn end_window(&mut self) {
        self.finish_captures();
        self.frames.clear();
        for t in &mut self.trackers {
            t.previous = [None; 2];
            t.last_sample = None;
        }
    }

    pub fn clear_events(&mut self) {
        self.events.clear();
        self.trackers = Default::default();
        self.pending_alerts.clear();
        self.frames.clear();
        self.save_pending = false;
        self.delete_pending = self.storage.is_some();
        self.flush_storage();
    }

    pub(crate) fn finish_captures(&mut self) {
        for tracker in &mut self.trackers {
            self.save_pending |= tracker.active.take().is_some();
        }
        self.flush_storage();
    }

    fn reset_metric(&mut self, metric: Metric) {
        if self.trackers[metric as usize].active.is_some() {
            self.persist();
        }
        self.trackers[metric as usize] = Tracker::default();
        self.pending_alerts.retain(|alert| alert.metric != metric);
        for frame in &mut self.frames {
            metric.forget(frame);
        }
    }

    pub(crate) fn cpu_mode_changed(&mut self) {
        self.reset_metric(Metric::Cpu);
    }

    pub(crate) fn gpu_changed(&mut self) {
        for metric in [Metric::Gpu, Metric::Vram, Metric::GpuTemp] {
            self.reset_metric(metric);
        }
        self.capacities[1] = None;
    }

    pub fn tick(&mut self, snap: &Snapshot, hub: &Hub, cpu_name: &str) {
        self.sync_enabled();
        if !self.was_enabled {
            return;
        }
        let now = Instant::now();
        if self
            .last_tick
            .is_some_and(|last| now.duration_since(last) >= std::time::Duration::from_secs(10))
        {
            self.resume();
        }
        self.last_tick = Some(now);
        if self.worker.is_none() {
            self.worker = apps::Worker::start();
        }
        if let Some(worker) = &self.worker {
            use std::sync::mpsc::TryRecvError;
            loop {
                match worker.output.try_recv() {
                    Ok(snapshot) => self.latest_apps = snapshot,
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => {
                        self.latest_apps = AppSnapshot::default();
                        self.worker = None;
                        break;
                    }
                }
            }
        }
        let now_unix = unix_now();
        self.expire(now_unix, crate::history::days());
        self.ingest(
            snap,
            hub,
            cpu_name,
            &crate::overlay::displays::Profile::load().limits,
            now_unix,
            features::enabled(ALERTS),
        );
    }

    fn ingest(
        &mut self,
        snap: &Snapshot,
        hub: &Hub,
        cpu_name: &str,
        limits: &[Limits; 6],
        now_unix: u64,
        alerts: bool,
    ) {
        let info = hub.battery_info();
        let [cpu, gpu, vram, ram] = snap.usage_percentages();
        let capacities = [
            snap.ram.map(|(_, total)| total),
            snap.main_gpu().map(|g| g.vram_total),
        ];
        for (index, metric) in [Metric::Ram, Metric::Vram].into_iter().enumerate() {
            // An unavailable sample breaks the streak but does not prove a resize.
            if let Some(total) = capacities[index].filter(|&n| n > 0) {
                if self.capacities[index]
                    .replace(total)
                    .is_some_and(|old| old != total)
                {
                    self.reset_metric(metric);
                }
            }
        }
        let frame = Frame {
            at: now_unix,
            cpu,
            gpu,
            vram,
            ram,
            battery_pct: info.and_then(|i| i.percent),
            battery_discharging: info.is_some_and(|i| i.discharging),
            battery_w: info
                .filter(|i| i.discharging)
                .and_then(|i| i.rate_w)
                .map(|v| v as f32),
            apps: self
                .fresh_apps()
                .map(|s| frame_apps(s, capacities))
                .unwrap_or_default(),
            ..Default::default()
        };
        self.record(frame, hub.temperature_samples(cpu_name), limits, alerts);
    }

    fn record(
        &mut self,
        mut frame: Frame,
        temperatures: [Option<TemperatureSample>; 2],
        limits: &[Limits; 6],
        alerts: bool,
    ) {
        frame.temperatures = temperatures.map(|s| s.map(|v| v.celsius as f32));
        let now = frame.at;
        let tick = self.last_tick.unwrap_or_else(Instant::now);
        // Explorer may be rebuilding the notification area. Give Windows a
        // chance to accept the alert, but never replay an old cooldown period.
        self.pending_alerts.retain(|alert| {
            alerts
                && self.trackers[alert.metric as usize]
                    .last_trigger
                    .is_some_and(|last| tick.duration_since(last) < ALERT_COOLDOWN)
        });
        // Like History, break context when wall time moves backwards or
        // several ticks are missing. The cooldown uses elapsed time only.
        if self
            .frames
            .back()
            .is_some_and(|last| now < last.at || now - last.at > 4)
        {
            self.end_window();
        }
        self.frames.push_back(frame);
        if self.frames.len() > BEFORE {
            self.frames.pop_front();
        }
        let frame = self.frames.back().unwrap();
        let mut dirty = false;
        for metric in Metric::LIVE {
            let i = metric as usize;
            let tracker = &mut self.trackers[i];
            let value = metric.frame_value(frame);
            let (threshold, sampled) = if metric.is_temperature() {
                let sensor = temperatures[usize::from(metric == Metric::GpuTemp)];
                (
                    sensor.map_or(0., |s| s.critical_limit(limits[5]) as f32),
                    sensor.map(|s| s.at),
                )
            } else {
                (f32::from(limits[i].critical), None)
            };
            if tracker.limit != threshold {
                self.pending_alerts.retain(|alert| alert.metric != metric);
            }
            if let Some(active) = &mut tracker.active {
                if let Some(event) = self.events.iter_mut().find(|e| e.id == active.id) {
                    if let Some(v) = value {
                        event.peak = event.peak.max(v);
                    }
                    event.frames.push(frame.clone());
                    active.remaining -= 1;
                    if active.remaining > 0 {
                        continue;
                    }
                    dirty = true;
                }
                tracker.active = None;
                continue;
            }

            let Some(peak) = tracker.observe(value, threshold, sampled) else {
                continue;
            };
            if tracker
                .last_trigger
                .is_some_and(|last| tick.duration_since(last) < ALERT_COOLDOWN)
            {
                continue;
            }
            self.latest_id = self.latest_id.saturating_add(1);
            let id = self.latest_id;
            let event = SpikeEvent {
                id,
                metric,
                threshold,
                peak,
                started: now,
                frames: self.frames.iter().cloned().collect(),
            };
            if alerts {
                self.pending_alerts.push_back(Alert {
                    id,
                    metric,
                    peak,
                    threshold,
                    top: event.top_line(),
                });
            }
            self.events.push_front(event);
            self.events.truncate(MAX_EVENTS);
            tracker.active = Some(Active {
                id,
                remaining: AFTER as u8,
            });
            tracker.previous = [None; 2];
            tracker.last_trigger = Some(tick);
            dirty = true;
        }
        if dirty {
            self.persist();
        }
    }

    pub fn expire(&mut self, now: u64, days: u32) {
        let cutoff = now.saturating_sub(u64::from(days) * 86400);
        let before = self.events.len();
        self.events
            .retain(|e| e.frames.first().map_or(e.started, |f| f.at) >= cutoff);
        if self.events.len() != before {
            for tracker in &mut self.trackers {
                if tracker
                    .active
                    .is_some_and(|a| !self.events.iter().any(|e| e.id == a.id))
                {
                    tracker.active = None;
                }
            }
            self.persist();
        }
    }

    /// Relative app activity during recent unplugged samples. This is an
    /// activity proxy, never a claim of measured per-app watts.
    pub fn battery_activity(&self) -> Vec<(String, f32)> {
        let mut by_app: HashMap<String, (String, f64)> = HashMap::new();
        let mut total = 0.0;
        for frame in &self.frames {
            if !frame.battery_discharging {
                continue;
            }
            for app in &frame.apps {
                let score = app.cpu.unwrap_or(0.0) + app.gpu.unwrap_or(0.0);
                if score <= 0.0 {
                    continue;
                }
                total += score as f64;
                let entry = by_app
                    .entry(app.name.to_lowercase())
                    .or_insert_with(|| (app.name.clone(), 0.0));
                entry.1 += score as f64;
            }
        }
        if total <= 0.0 {
            return Vec::new();
        }
        let mut rows: Vec<_> = by_app.into_values().collect();
        rows.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        rows.truncate(2);
        rows.into_iter()
            .map(|(name, value)| (name, (value / total * 100.0) as f32))
            .collect()
    }
}

fn frame_apps(snapshot: &AppSnapshot, capacities: [Option<u64>; 2]) -> Vec<EventApp> {
    let share = |bytes: Option<f64>, total: Option<u64>| {
        total
            .filter(|&v| v > 0)
            .map_or(0., |n| bytes.unwrap_or(0.) * 100. / n as f64)
    };
    let mut ranked: Vec<_> = snapshot
        .apps
        .iter()
        .filter(|a| !matches!(a.access, Access::Unavailable | Access::Denied))
        .filter_map(|a| {
            let scores = [
                a.usage.cpu.unwrap_or(0.),
                a.usage.gpu().unwrap_or(0.),
                share(a.usage.memory, capacities[0]),
                share(a.usage.vram, capacities[1]),
            ];
            let total = scores.iter().sum::<f64>();
            (total > 0.).then_some((a, scores, total))
        })
        .collect();
    ranked.sort_by(|a, b| b.2.total_cmp(&a.2).then_with(|| a.0.name.cmp(&b.0.name)));
    // Reserve space for each metric's largest contributor. Otherwise six busy
    // CPU processes can hide the app responsible for a RAM or VRAM spike.
    let mut keep = 0;
    for i in 0..4 {
        let Some(best) = (0..ranked.len()).max_by(|&a, &b| {
            ranked[a].1[i]
                .total_cmp(&ranked[b].1[i])
                .then_with(|| b.cmp(&a))
        }) else {
            break;
        };
        if best >= keep && ranked[best].1[i] > 0. {
            ranked[keep..=best].rotate_right(1);
            keep += 1;
        }
    }
    ranked
        .into_iter()
        .take(6)
        .map(|(a, _, _)| a)
        .map(|a| EventApp {
            name: a.name.clone(),
            cpu: a.usage.cpu.map(|v| v as f32),
            gpu: a.usage.gpu().map(|v| v as f32),
            vram: a.usage.vram,
            ram: a.usage.memory,
            read: a.usage.read,
            write: a.usage.write,
        })
        .collect()
}

fn put_u8(out: &mut Vec<u8>, v: u8) {
    out.push(v);
}
fn put_u32(out: &mut Vec<u8>, v: u32) {
    out.extend_from_slice(&v.to_le_bytes());
}
fn put_u64(out: &mut Vec<u8>, v: u64) {
    out.extend_from_slice(&v.to_le_bytes());
}
fn put_f32(out: &mut Vec<u8>, v: f32) {
    out.extend_from_slice(&v.to_le_bytes());
}
fn put_f64(out: &mut Vec<u8>, v: f64) {
    out.extend_from_slice(&v.to_le_bytes());
}
fn put_opt_f32(out: &mut Vec<u8>, v: Option<f32>) {
    match v {
        Some(v) => {
            put_u8(out, 1);
            put_f32(out, v);
        }
        None => put_u8(out, 0),
    }
}
fn put_opt_f64(out: &mut Vec<u8>, v: Option<f64>) {
    match v {
        Some(v) => {
            put_u8(out, 1);
            put_f64(out, v);
        }
        None => put_u8(out, 0),
    }
}
fn put_str(out: &mut Vec<u8>, s: &str) {
    let bytes = s.as_bytes();
    let len = s.floor_char_boundary(MAX_NAME_BYTES);
    out.extend_from_slice(&(len as u16).to_le_bytes());
    out.extend_from_slice(&bytes[..len]);
}

fn get_u8(b: &[u8], i: &mut usize) -> Option<u8> {
    let v = *b.get(*i)?;
    *i += 1;
    Some(v)
}
fn get_u16(b: &[u8], i: &mut usize) -> Option<u16> {
    let end = (*i).checked_add(2)?;
    let slice = b.get(*i..end)?;
    *i = end;
    Some(u16::from_le_bytes(slice.try_into().ok()?))
}
fn get_u32(b: &[u8], i: &mut usize) -> Option<u32> {
    let end = (*i).checked_add(4)?;
    let slice = b.get(*i..end)?;
    *i = end;
    Some(u32::from_le_bytes(slice.try_into().ok()?))
}
fn get_u64(b: &[u8], i: &mut usize) -> Option<u64> {
    let end = (*i).checked_add(8)?;
    let slice = b.get(*i..end)?;
    *i = end;
    Some(u64::from_le_bytes(slice.try_into().ok()?))
}
fn get_f32(b: &[u8], i: &mut usize) -> Option<f32> {
    let end = (*i).checked_add(4)?;
    let slice = b.get(*i..end)?;
    *i = end;
    Some(f32::from_le_bytes(slice.try_into().ok()?))
}
fn get_f64(b: &[u8], i: &mut usize) -> Option<f64> {
    let end = (*i).checked_add(8)?;
    let slice = b.get(*i..end)?;
    *i = end;
    Some(f64::from_le_bytes(slice.try_into().ok()?))
}
fn get_opt_f32(b: &[u8], i: &mut usize) -> Option<Option<f32>> {
    match get_u8(b, i)? {
        0 => Some(None),
        1 => Some(Some(get_f32(b, i)?)),
        _ => None,
    }
}
fn get_opt_f64(b: &[u8], i: &mut usize) -> Option<Option<f64>> {
    match get_u8(b, i)? {
        0 => Some(None),
        1 => Some(Some(get_f64(b, i)?)),
        _ => None,
    }
}
fn get_str(b: &[u8], i: &mut usize) -> Option<String> {
    let len = get_u16(b, i)? as usize;
    if len > MAX_NAME_BYTES {
        return None;
    }
    let end = (*i).checked_add(len)?;
    let slice = b.get(*i..end)?;
    *i = end;
    String::from_utf8(slice.to_vec()).ok()
}

fn encode_events(events: &VecDeque<SpikeEvent>) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(MAGIC);
    put_u32(&mut out, events.len() as u32);
    for event in events {
        put_u64(&mut out, event.id);
        // Keep the v1 record layout readable by previous releases. The optional
        // trailer identifies which device supplied each temperature event.
        let metric = if event.metric.is_temperature() {
            Metric::Temp
        } else {
            event.metric
        };
        put_u8(&mut out, metric as u8);
        put_f32(&mut out, event.threshold);
        put_f32(&mut out, event.peak);
        put_u64(&mut out, event.started);
        put_u32(&mut out, event.frames.len() as u32);
        for frame in &event.frames {
            put_u64(&mut out, frame.at);
            put_opt_f32(&mut out, frame.cpu);
            put_opt_f32(&mut out, frame.gpu);
            put_opt_f32(&mut out, frame.vram);
            put_opt_f32(&mut out, frame.ram);
            let source = if event.metric.is_temperature() {
                event.metric
            } else {
                Metric::Temp
            };
            put_opt_f32(&mut out, source.frame_value(frame));
            put_u8(&mut out, frame.battery_pct.unwrap_or(u8::MAX));
            put_u8(&mut out, frame.battery_discharging as u8);
            put_opt_f32(&mut out, frame.battery_w);
            put_u8(&mut out, frame.apps.len().min(MAX_FRAME_APPS) as u8);
            for app in frame.apps.iter().take(MAX_FRAME_APPS) {
                put_str(&mut out, &app.name);
                put_opt_f32(&mut out, app.cpu);
                put_opt_f32(&mut out, app.gpu);
                put_opt_f64(&mut out, app.vram);
                put_opt_f64(&mut out, app.ram);
                put_opt_f64(&mut out, app.read);
                put_opt_f64(&mut out, app.write);
            }
        }
    }
    if events
        .iter()
        .any(|e| matches!(e.metric, Metric::CpuTemp | Metric::GpuTemp))
    {
        out.extend_from_slice(TEMP_SOURCES);
        out.extend(events.iter().map(|e| e.metric as u8));
    }
    out
}

fn decode_events(b: &[u8]) -> Option<VecDeque<SpikeEvent>> {
    if !b.starts_with(MAGIC) {
        return None;
    }
    let mut i = MAGIC.len();
    let count = get_u32(b, &mut i)? as usize;
    if count > MAX_EVENTS {
        return None;
    }
    let mut events = VecDeque::with_capacity(count);
    for _ in 0..count {
        let id = get_u64(b, &mut i)?;
        let metric = Metric::from_u8(get_u8(b, &mut i)?)?;
        let threshold = get_f32(b, &mut i)?;
        let peak = get_f32(b, &mut i)?;
        let started = get_u64(b, &mut i)?;
        let frame_count = get_u32(b, &mut i)? as usize;
        if frame_count > (BEFORE + AFTER + 2) {
            return None;
        }
        let mut frames = Vec::with_capacity(frame_count);
        for _ in 0..frame_count {
            let at = get_u64(b, &mut i)?;
            let cpu = get_opt_f32(b, &mut i)?;
            let gpu = get_opt_f32(b, &mut i)?;
            let vram = get_opt_f32(b, &mut i)?;
            let ram = get_opt_f32(b, &mut i)?;
            let temp = get_opt_f32(b, &mut i)?;
            let bp = get_u8(b, &mut i)?;
            let battery_pct = (bp != u8::MAX).then_some(bp);
            let battery_discharging = get_u8(b, &mut i)? != 0;
            let battery_w = get_opt_f32(b, &mut i)?;
            let app_count = get_u8(b, &mut i)? as usize;
            if app_count > MAX_FRAME_APPS {
                return None;
            }
            let mut apps = Vec::with_capacity(app_count);
            for _ in 0..app_count {
                apps.push(EventApp {
                    name: get_str(b, &mut i)?,
                    cpu: get_opt_f32(b, &mut i)?,
                    gpu: get_opt_f32(b, &mut i)?,
                    vram: get_opt_f64(b, &mut i)?,
                    ram: get_opt_f64(b, &mut i)?,
                    read: get_opt_f64(b, &mut i)?,
                    write: get_opt_f64(b, &mut i)?,
                });
            }
            frames.push(Frame {
                at,
                cpu,
                gpu,
                vram,
                ram,
                temperatures: [temp; 2],
                battery_pct,
                battery_discharging,
                battery_w,
                apps,
            });
        }
        events.push_back(SpikeEvent {
            id,
            metric,
            threshold,
            peak,
            started,
            frames,
        });
    }
    if let Some(sources) = b[i..].strip_prefix(TEMP_SOURCES) {
        for (event, &raw) in events.iter_mut().zip(sources) {
            if event.metric == Metric::Temp {
                if let Some(source @ (Metric::CpuTemp | Metric::GpuTemp)) = Metric::from_u8(raw) {
                    event.metric = source;
                }
            }
        }
    }
    Some(events)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_event() -> SpikeEvent {
        let app = EventApp {
            name: "Build.exe".into(),
            cpu: Some(82.0),
            gpu: Some(4.0),
            vram: Some(1048576.0),
            ram: Some(1073741824.0),
            read: Some(0.0),
            write: Some(0.0),
        };
        SpikeEvent {
            id: 7,
            metric: Metric::Cpu,
            threshold: 85.0,
            peak: 92.0,
            started: 1000,
            frames: vec![Frame {
                at: 1000,
                cpu: Some(90.0),
                apps: vec![app],
                ..Default::default()
            }],
        }
    }

    #[test]
    fn events_round_trip_and_rank_contributors() {
        let mut events = VecDeque::new();
        events.push_back(sample_event());
        let bytes = encode_events(&events);
        let decoded = decode_events(&bytes).unwrap();
        assert_eq!(decoded.len(), 1);
        let event = &decoded[0];
        assert_eq!(event.id, 7);
        assert_eq!(event.metric, Metric::Cpu);
        assert_eq!(event.peak_text(), "92%");
        assert_eq!(
            event.contributors(1),
            vec![("Build.exe".into(), "82% CPU".into())]
        );
        assert!(decode_events(b"bad").is_none());
    }

    #[test]
    fn persisted_events_survive_reload_and_clear_removes_file() {
        let dir = std::env::temp_dir().join(format!(
            "joltmon-recorder-test-{}-persist",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("events.bin");
        let limits = crate::overlay::displays::Profile::default().limits;
        let hub = Hub::default();
        let mut r = Recorder::with_storage(Some(path.clone()));
        for t in 0..3u64 {
            r.ingest(
                &Snapshot {
                    cpu: Some(95.0),
                    ..Default::default()
                },
                &hub,
                "",
                &limits,
                2000 + t,
                false,
            );
        }
        assert!(r.take_alert().is_none());
        assert!(path.is_file());
        let loaded = decode_events(&fs::read(&path).unwrap()).unwrap();
        assert_eq!(loaded.len(), 1);
        assert_eq!(loaded[0].metric, Metric::Cpu);
        r.ingest(
            &Snapshot {
                cpu: Some(99.),
                ..Default::default()
            },
            &hub,
            "",
            &limits,
            2003,
            false,
        );
        r.resume();
        let saved = decode_events(&fs::read(&path).unwrap()).unwrap();
        assert_eq!(saved[0].peak, 99.);
        assert_eq!(saved[0].frames.len(), 4);
        r.expire(2000 + 30 * 86400, 30);
        assert_eq!(r.events().len(), 1);
        r.expire(2000 + 30 * 86400 + 1, 30);
        assert!(decode_events(&fs::read(&path).unwrap()).unwrap().is_empty());
        r.clear_events();
        assert!(!path.exists());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn sustained_critical_cpu_records_before_and_after_context() {
        let limits = crate::overlay::displays::Profile::default().limits;
        let hub = Hub::default();
        let mut r = Recorder::with_storage(None);
        for t in 0..30u64 {
            r.frames.push_back(Frame {
                at: 1000 + t,
                cpu: Some(10.0),
                ..Default::default()
            });
        }
        for t in 0..3u64 {
            r.ingest(
                &Snapshot {
                    cpu: Some(90.0),
                    ..Default::default()
                },
                &hub,
                "",
                &limits,
                1030 + t,
                false,
            );
        }
        assert_eq!(r.events.len(), 1);
        let event = &r.events[0];
        assert_eq!(event.metric, Metric::Cpu);
        assert_eq!(event.peak, 90.0);
        assert_eq!(event.frames.len(), BEFORE);
        assert!(r.trackers[Metric::Cpu as usize].active.is_some());
        for t in 3..(3 + AFTER as u64) {
            r.ingest(
                &Snapshot {
                    cpu: Some(20.0),
                    ..Default::default()
                },
                &hub,
                "",
                &limits,
                1030 + t,
                false,
            );
        }
        assert!(r.trackers[Metric::Cpu as usize].active.is_none());
        assert_eq!(r.events[0].frames.len(), BEFORE + AFTER);
    }

    #[test]
    fn ram_upgrade_uses_current_capacity_and_preserves_recorded_percentages() {
        let gib = 1_u64 << 30;
        let limits = crate::overlay::displays::Profile::default().limits;
        let hub = Hub::default();
        let mut r = Recorder::with_storage(None);
        let sample = |used, total| Snapshot {
            ram: Some((used * gib, total * gib)),
            ..Default::default()
        };
        for t in 0..3 {
            r.ingest(&sample(14, 16), &hub, "", &limits, 1000 + t, true);
        }
        let old = r.take_alert().unwrap();
        assert_eq!(
            (old.metric, old.peak, old.threshold),
            (Metric::Ram, 87.5, 85.0)
        );
        r.resume();
        for t in 0..3 {
            r.ingest(&sample(14, 24), &hub, "", &limits, 1100 + t, true);
        }
        assert_eq!(r.events.len(), 1);
        assert!(r.take_alert().is_none());
        let usage = r.frames.back().unwrap().ram.unwrap();
        assert!((usage - 58.333).abs() < 0.001);
        assert_eq!(limits[Metric::Ram as usize].level(usage.into()), 0);
        for t in 0..3 {
            r.ingest(&sample(21, 24), &hub, "", &limits, 1103 + t, true);
        }
        let new = r.take_alert().unwrap();
        assert_eq!(
            (new.metric, new.peak, new.threshold),
            (Metric::Ram, 87.5, 85.0)
        );
        assert!(new.text().contains("88%"));
        assert!(new.text().contains("85%"));
        let events = decode_events(&encode_events(&r.events)).unwrap();
        assert_eq!(events.len(), 2);
        assert!(events.iter().all(|e| e.threshold == 85.0 && e.peak == 87.5));
    }

    #[test]
    fn memory_streaks_restart_on_capacity_changes_missing_samples_and_limit_edits() {
        let mut limits = crate::overlay::displays::Profile::default().limits;
        let hub = Hub::default();
        for metric in [Metric::Ram, Metric::Vram] {
            let i = metric as usize;
            let mut r = Recorder::with_storage(None);
            let mut sample = |t, used, total, critical| {
                let mut snap = Snapshot::default();
                if metric == Metric::Ram {
                    snap.ram = Some((used, total));
                } else {
                    snap.gpus.push(crate::metrics::GpuStat {
                        vram_used: Some(used),
                        vram_total: total,
                        ..Default::default()
                    });
                    snap.main_gpu = Some(0);
                }
                limits[i].critical = critical;
                r.ingest(&snap, &hub, "", &limits, t, true);
                r.take_alert()
            };
            assert!(sample(0, 16, 16, 85).is_none());
            assert!(sample(1, 16, 16, 85).is_none());
            assert!(sample(2, 23, 24, 85).is_none());
            assert!(sample(3, 23, 24, 85).is_none());
            assert!(sample(4, 0, 0, 85).is_none());
            assert!(sample(5, 23, 24, 85).is_none());
            assert!(sample(6, 23, 24, 85).is_none());
            assert!(sample(7, 22, 24, 90).is_none());
            assert!(sample(8, 22, 24, 90).is_none());
            let alert = sample(9, 22, 24, 90).unwrap();
            assert_eq!((alert.metric, alert.threshold), (metric, 90.0));
            assert!((alert.peak - 91.667).abs() < 0.001);
        }
    }

    #[test]
    fn a_prior_burst_does_not_get_credit_for_the_new_spike() {
        let mut r = Recorder::with_storage(None);
        let limits = crate::overlay::displays::Profile::default().limits;
        for at in 0..5 {
            let old = at < 2;
            let frame = Frame {
                at,
                ram: Some(if at == 1 { 25. } else { 90. }),
                apps: vec![EventApp {
                    name: if old { "Old.exe" } else { "New.exe" }.to_owned(),
                    ram: Some(if old { 12. } else { 7. } * 1073741824.),
                    ..Default::default()
                }],
                ..Default::default()
            };
            r.record(frame, [None; 2], &limits, true);
        }
        assert_eq!(r.events[0].frames.len(), 5);
        assert_eq!(
            r.take_alert().unwrap().top.as_deref(),
            Some("New.exe 7.0 GiB RAM")
        );
        assert_eq!(r.events[0].contributors(5).len(), 1);
    }

    #[test]
    fn disabling_a_limit_cancels_its_queued_notification() {
        let mut r = Recorder::with_storage(None);
        let mut limits = crate::overlay::displays::Profile::default().limits;
        for at in 0..3 {
            r.record(
                Frame {
                    at,
                    cpu: Some(90.),
                    ram: Some(92.),
                    ..Default::default()
                },
                [None; 2],
                &limits,
                true,
            );
        }
        assert_eq!(r.take_alert().unwrap().metric, Metric::Cpu);
        limits[Metric::Ram as usize] = Limits::default();
        r.record(
            Frame {
                at: 3,
                ram: Some(98.),
                ..Default::default()
            },
            [None; 2],
            &limits,
            true,
        );
        assert!(r.take_alert().is_none());
        assert_eq!(r.events.len(), 2);
    }

    #[test]
    fn pending_alerts_wait_for_shell_acceptance_then_expire() {
        let mut r = Recorder::with_storage(None);
        let limits = crate::overlay::displays::Profile::default().limits;
        let base = Instant::now();
        for at in 0..=62 {
            r.last_tick = Some(base + Duration::from_secs(at));
            let value = if at < 3 { 91. } else { 12. };
            r.record(
                Frame {
                    // A system clock adjustment must not discard queued alerts.
                    at: if at < 4 { at } else { at + 3600 },
                    cpu: Some(value),
                    ram: Some(value),
                    ..Default::default()
                },
                [None; 2],
                &limits,
                true,
            );
            match at {
                2 => assert_eq!(r.pending_alert().unwrap().metric, Metric::Cpu),
                4 => {
                    let first = r.pending_alert().unwrap();
                    assert_eq!(first.metric, Metric::Cpu);
                    r.alert_sent(first.id);
                    r.alert_sent(first.id);
                    assert_eq!(r.pending_alert().unwrap().metric, Metric::Ram);
                }
                61 => assert!(r.pending_alert().is_some()),
                62 => assert!(r.pending_alert().is_none()),
                _ => {}
            }
        }
    }

    #[test]
    fn a_clock_correction_does_not_change_the_cooldown() {
        let mut r = Recorder::with_storage(None);
        let limits = crate::overlay::displays::Profile::default().limits;
        let origin = Instant::now();
        for elapsed in 0..=62 {
            r.last_tick = Some(origin + std::time::Duration::from_secs(elapsed));
            let wall = if elapsed < 35 { 7200 } else { 3600 };
            r.record(
                Frame {
                    at: wall + elapsed,
                    cpu: Some(95.),
                    ..Default::default()
                },
                [None; 2],
                &limits,
                true,
            );
            assert_eq!(
                r.take_alert().is_some(),
                matches!(elapsed, 2 | 62),
                "second {elapsed}"
            );
        }
    }

    #[test]
    fn an_unreadable_file_is_preserved_until_recovery() {
        let path = std::env::temp_dir().join(format!(
            "joltmon-recorder-test-{}-recovery.bin",
            std::process::id()
        ));
        fs::write(&path, MAGIC).unwrap();
        let mut r = Recorder::with_storage(Some(path.clone()));
        r.was_enabled = true;
        r.fixture_event(1010);
        r.persist();
        assert_eq!(fs::read(&path).unwrap(), MAGIC);
        assert!(r.storage_notice().is_some());
        let previous = VecDeque::from([sample_event()]);
        fs::write(&path, encode_events(&previous)).unwrap();
        r.flush_storage();
        assert!(r.storage_notice().is_none());
        let saved = decode_events(&fs::read(&path).unwrap()).unwrap();
        assert_eq!(saved.len(), 2);
        assert_eq!(saved[0].started, 1010);
        assert_eq!(saved[1].started, 1000);
        r.clear_events();
    }

    #[test]
    fn locked_event_file_retries_saving_and_deleting() {
        use std::os::windows::fs::OpenOptionsExt;
        let dir =
            std::env::temp_dir().join(format!("joltmon-recorder-test-{}-lock", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("events.bin");
        let lock = || {
            fs::OpenOptions::new()
                .read(true)
                .share_mode(0)
                .open(&path)
                .unwrap()
        };
        let limits = crate::overlay::displays::Profile::default().limits;
        let mut r = Recorder::with_storage(Some(path.clone()));
        r.was_enabled = true;
        for at in 0..4 {
            r.record(
                Frame {
                    at,
                    cpu: Some(if at == 3 { 99. } else { 90. }),
                    ..Default::default()
                },
                [None; 2],
                &limits,
                false,
            );
        }
        let file = lock();
        r.finish_captures();
        assert!(r.storage_notice().is_some());
        assert!(!path.with_extension("tmp").exists());
        drop(file);
        r.finish_captures();
        assert!(r.storage_notice().is_none());
        let events = decode_events(&fs::read(&path).unwrap()).unwrap();
        assert_eq!(events[0].peak, 99.);
        let file = lock();
        // An event can be triggered while the previous file is still busy
        // at startup. Reopening the file should retain both.
        let mut r = Recorder::with_storage(Some(path.clone()));
        r.was_enabled = true;
        for at in 10..13 {
            r.record(
                Frame {
                    at,
                    ram: Some(95.),
                    ..Default::default()
                },
                [None; 2],
                &limits,
                false,
            );
        }
        assert!(r.storage_notice().is_some());
        drop(file);
        r.flush_storage();
        let merged = decode_events(&fs::read(&path).unwrap()).unwrap();
        assert_eq!(
            (merged[0].metric, merged[1].metric),
            (Metric::Ram, Metric::Cpu)
        );
        assert_ne!(merged[0].id, merged[1].id);
        let file = lock();
        r.clear_events();
        assert!(r.events.is_empty());
        assert!(r.storage_notice().is_some());
        drop(r);
        let mut r = Recorder::with_storage(Some(path.clone()));
        r.was_enabled = true;
        r.flush_storage();
        assert!(r.events.is_empty());
        assert!(r.storage_notice().is_some());
        drop(file);
        r.finish_captures();
        assert!(!path.exists());
        assert!(!path.with_extension("delete").exists());
        assert!(r.storage_notice().is_none());
        fs::remove_dir(&dir).unwrap();
    }

    #[test]
    fn lost_readings_and_clock_gaps_break_incomplete_streaks() {
        let mut t = Tracker::default();
        let base = Instant::now();
        let mut observe =
            |elapsed| t.observe(Some(90.), 85., Some(base + Duration::from_secs(elapsed)));
        assert_eq!(observe(0), None);
        assert_eq!(observe(3), None);
        assert_eq!(observe(9), None);
        assert_eq!(observe(12), None);
        assert_eq!(observe(15), Some(90.));
        let limits = crate::overlay::displays::Profile::default().limits;
        let mut r = Recorder::with_storage(None);
        for at in [100, 101, 106, 107, 90, 91, 92] {
            r.record(
                Frame {
                    at,
                    ram: Some(95.),
                    ..Default::default()
                },
                [None; 2],
                &limits,
                true,
            );
            assert_eq!(r.take_alert().is_some(), at == 92);
        }
    }

    #[test]
    fn simultaneous_spikes_and_spikes_during_capture_are_not_lost() {
        let hub = Hub::default();
        let limits = crate::overlay::displays::Profile::default().limits;
        let mut r = Recorder::with_storage(None);
        for t in 0..=AFTER as u64 + 7 {
            let snap = Snapshot {
                cpu: Some(if t < 3 { 97. } else { 0. }),
                ram: Some((if t < 3 { 21 } else { 4 }, 24)),
                gpus: vec![crate::metrics::GpuStat {
                    util: Some(if (5..8).contains(&t) { 95. } else { 0. }),
                    ..Default::default()
                }],
                main_gpu: Some(0),
                ..Default::default()
            };
            r.ingest(&snap, &hub, "", &limits, t, true);
        }
        assert_eq!(r.events.len(), 3);
        for (metric, at) in [(Metric::Cpu, 2), (Metric::Ram, 2), (Metric::Gpu, 7)] {
            let event = r.events.iter().find(|e| e.metric == metric).unwrap();
            assert_eq!(event.started, at);
            assert_eq!(event.frames.last().unwrap().at, at + AFTER as u64);
            assert_eq!(r.take_alert().unwrap().metric, metric);
        }
        assert!(r.take_alert().is_none());
    }

    #[test]
    fn a_long_executable_name_does_not_invalidate_all_saved_events() {
        let mut event = sample_event();
        let name = format!("{}.exe", "測".repeat(125));
        event.frames[0].apps[0].name = name.clone();
        let bytes = encode_events(&VecDeque::from([event, sample_event()]));
        let events = decode_events(&bytes).unwrap();
        assert_eq!(events[0].frames[0].apps[0].name, name);
        assert_eq!(events.len(), 2);
    }

    #[test]
    fn temperature_spikes_need_distinct_readings_from_one_device() {
        let limits = crate::overlay::displays::Profile::default().limits;
        let mut r = Recorder::with_storage(None);
        let base = Instant::now();
        let reading = |sec, celsius, rating| {
            Some(TemperatureSample {
                at: base + std::time::Duration::from_secs(sec),
                celsius,
                rated: Some(rating),
            })
        };
        for t in 0..=9 {
            let poll = t - t % 3;
            let cpu = reading(poll, if t < 3 { 94. } else { 88. }, 100.);
            let gpu = reading(poll, if t < 3 { 65. } else { 82. }, 90.);
            r.record(
                Frame {
                    at: t,
                    ..Default::default()
                },
                [cpu, gpu],
                &limits,
                true,
            );
            if t < 9 {
                assert!(r.events.is_empty(), "premature event at {t}");
            }
        }
        let alert = r.take_alert().unwrap();
        assert_eq!(
            (alert.metric, alert.peak, alert.threshold),
            (Metric::GpuTemp, 82., 81.)
        );
        assert!(r.take_alert().is_none());
        for t in [12, 15, 18] {
            r.record(
                Frame {
                    at: t,
                    ..Default::default()
                },
                [reading(t, 96., 100.), reading(t, 83., 90.)],
                &limits,
                true,
            );
        }
        assert_eq!(r.take_alert().unwrap().metric, Metric::CpuTemp);
        assert_eq!(r.events[1].peak, 83.);
        let mut bytes = encode_events(&r.events);
        let saved = decode_events(&bytes).unwrap();
        assert_eq!(
            (saved[0].metric, saved[1].metric),
            (Metric::CpuTemp, Metric::GpuTemp)
        );
        assert_eq!(
            saved[1].metric.frame_value(saved[1].frames.last().unwrap()),
            Some(83.)
        );
        bytes.truncate(bytes.len() - TEMP_SOURCES.len() - r.events.len());
        let legacy = decode_events(&bytes).unwrap();
        assert!(legacy.iter().all(|event| event.metric == Metric::Temp));
    }

    #[test]
    fn switching_gpu_or_cpu_mode_invalidates_only_affected_streaks() {
        let limits = crate::overlay::displays::Profile::default().limits;
        let mut r = Recorder::with_storage(None);
        for t in 0..5 {
            if t == 2 {
                r.gpu_changed();
                r.cpu_mode_changed();
            }
            r.record(
                Frame {
                    at: t,
                    ram: Some(90.),
                    vram: Some(90.),
                    gpu: Some(90.),
                    cpu: Some(90.),
                    ..Default::default()
                },
                [None; 2],
                &limits,
                true,
            );
            if t == 2 {
                assert_eq!(r.take_alert().unwrap().metric, Metric::Ram);
                assert!(r.take_alert().is_none());
            }
        }
        assert_eq!(r.events.len(), 4);
        assert!(r.events.iter().take(3).all(|e| e.started == 4));
        r.clear_events();
        assert!(r.take_alert().is_none());
        assert!(r.frames.is_empty());
    }

    #[test]
    fn memory_contributors_survive_busy_cpu_apps_and_expire_with_the_sample() {
        let mut r = Recorder::with_storage(None);
        for i in 0..8 {
            let mut app = apps::App {
                name: format!("busy-{i}"),
                ..Default::default()
            };
            app.usage.cpu = Some(12.);
            r.latest_apps.apps.push(app);
        }
        for (name, ram, vram) in [("RAM", Some(2.), None), ("VRAM", None, Some(1.))] {
            let mut app = apps::App {
                name: name.into(),
                ..Default::default()
            };
            app.usage.memory = ram;
            app.usage.vram = vram;
            r.latest_apps.apps.push(app);
        }
        let snap = Snapshot {
            ram: Some((90, 100)),
            gpus: vec![crate::metrics::GpuStat {
                vram_total: 100,
                vram_used: Some(90),
                ..Default::default()
            }],
            main_gpu: Some(0),
            ..Default::default()
        };
        let hub = Hub::default();
        let limits = crate::overlay::displays::Profile::default().limits;
        r.latest_apps.sampled = Some(Instant::now());
        r.ingest(&snap, &hub, "", &limits, 0, true);
        let apps = &r.frames[0].apps;
        assert_eq!(apps.len(), 6);
        assert!(apps.iter().any(|app| app.name == "RAM"));
        assert!(apps.iter().any(|app| app.name == "VRAM"));
        r.latest_apps.sampled = Some(Instant::now() - std::time::Duration::from_secs(20));
        r.ingest(&snap, &hub, "", &limits, 1, true);
        assert!(r.frames[1].apps.is_empty());
    }

    #[test]
    fn changing_capacity_during_capture_does_not_update_the_old_peak() {
        let hub = Hub::default();
        let limits = crate::overlay::displays::Profile::default().limits;
        let mut r = Recorder::with_storage(None);
        for t in 0..6 {
            let snap = Snapshot {
                ram: Some(if t < 3 { (14, 16) } else { (24, 24) }),
                ..Default::default()
            };
            r.ingest(&snap, &hub, "", &limits, t, true);
        }
        assert_eq!(r.events.back().unwrap().peak, 87.5);
        assert_eq!(r.events.front().unwrap().peak, 100.);
        assert_eq!(r.events.len(), 2);
    }

    #[test]
    fn a_different_spike_cannot_bridge_two_short_ram_bursts() {
        let hub = Hub::default();
        let limits = crate::overlay::displays::Profile::default().limits;
        let mut r = Recorder::with_storage(None);
        let after_capture = AFTER as u64 + 3;
        for t in 0..=after_capture {
            let used = if t < 2 || t == after_capture { 15 } else { 4 };
            let snap = Snapshot {
                cpu: Some(if t < 3 { 95.0 } else { 0.0 }),
                ram: Some((used, 16)),
                ..Default::default()
            };
            r.ingest(&snap, &hub, "", &limits, t, true);
        }
        assert_eq!(r.take_alert().unwrap().metric, Metric::Cpu);
        assert!(r.take_alert().is_none());
        assert_eq!(r.events.len(), 1);
    }

    #[test]
    fn relative_battery_activity_labels_are_shares_not_watts() {
        let mut r = Recorder::with_storage(None);
        let frame = Frame {
            battery_discharging: true,
            apps: vec![
                EventApp {
                    name: "A.exe".into(),
                    cpu: Some(30.0),
                    gpu: Some(10.0),
                    ..Default::default()
                },
                EventApp {
                    name: "B.exe".into(),
                    cpu: Some(10.0),
                    gpu: Some(0.0),
                    ..Default::default()
                },
            ],
            ..Default::default()
        };
        r.frames.push_back(frame);
        let activity = r.battery_activity();
        assert_eq!(activity.len(), 2);
        assert_eq!(activity[0].0, "A.exe");
        assert!((activity[0].1 - 80.0).abs() < 0.01);
        assert!((activity[1].1 - 20.0).abs() < 0.01);
    }
}

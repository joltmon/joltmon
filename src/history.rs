//! Executable names cross the history boundary only with separate consent. The UI thread
//! owns the accumulator; all filesystem and SQLite work belongs to the worker.
mod contributors;
mod store;
use crate::{
    features::*,
    identity::SETTINGS,
    metrics::Monitor,
    overlay::{read_dword, write_setting},
};
pub use contributors::Ranking;
use contributors::{Collector, Sample};
use std::{
    cell::RefCell,
    sync::mpsc::{self, Receiver, SyncSender},
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use windows::core::w;

pub const DAY: i64 = 86400;
const KEYS: [&str; 19] = [
    "cpu",
    "gpu",
    "ram",
    "vram",
    "cpu_temp",
    "gpu_temp",
    "clock",
    "commit",
    "down",
    "up",
    "active",
    "latency",
    "read",
    "write",
    "battery",
    "discharge",
    "power",
    "charging",
    "processes",
];
pub const COUNT: usize = KEYS.len();
// Keep throughputs at byte precision so quiet links contribute to totals.
// All other readings use hundredths of their displayed base unit.
fn precision(metric: usize) -> f64 {
    match KEYS[metric] {
        "down" | "up" | "read" | "write" => 1048576.,
        _ => 100.,
    }
}
pub fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Config {
    pub on: bool,
    pub apps: bool,
    pub paused: bool,
    pub days: u32,
}
impl Config {
    fn load() -> Self {
        if cfg!(test) && std::env::var_os("joltmon_ISOLATED_CHILD").is_none() {
            return Self {
                on: false,
                apps: false,
                paused: false,
                days: 30,
            };
        }
        let v = read_dword(SETTINGS, w!("History")).unwrap_or(30);
        Self {
            on: v & 256 != 0,
            apps: v & 1280 == 1280,
            paused: v & 512 != 0,
            days: (v & 255).clamp(1, 30),
        }
    }
    fn save(self) -> bool {
        write_setting(
            SETTINGS,
            w!("History"),
            self.days
                | (self.on as u32) << 8
                | (self.paused as u32) << 9
                | (self.apps as u32) << 10,
        );
        Self::load() == self
    }
}

#[derive(Default, Clone, Copy)]
struct Stat {
    sum: i64,
    ms: i64,
    peak: Option<i64>,
    n: i64,
}
#[derive(Default)]
struct Bucket {
    apps: Vec<Sample>,
    at: i64,
    session: i64,
    duration: i64,
    stats: [Stat; COUNT],
}
impl Bucket {
    fn push(&mut self, values: [Option<f64>; COUNT], ms: i64) {
        self.duration += ms;
        for (metric, (s, value)) in self.stats.iter_mut().zip(values).enumerate() {
            if let Some(v) = value.filter(|v| v.is_finite() && v.abs() < 1e9) {
                let scaled = (v * precision(metric)).round() as i64;
                if scaled.unsigned_abs() > 1_000_000_000_000 {
                    continue;
                }
                s.sum += scaled * ms;
                s.ms += ms;
                s.peak = Some(s.peak.map_or(scaled, |old| old.max(scaled)));
                s.n += 1;
            }
        }
    }
}

fn sample(m: &Monitor, io: [Option<f64>; 2]) -> [Option<f64>; COUNT] {
    let s = &m.snap;
    let gpu = s.main_gpu();
    let mut temps = [None; 2];
    if enabled(TEMPERATURE) {
        for t in m.sensors.dashboard_temperatures(&m.cpu_name) {
            if t.label.starts_with("CPU") {
                temps[0] = t.current
            }
            if t.label.starts_with("GPU") {
                temps[1] = t.current
            }
        }
    }
    let battery = enabled(POWER).then(|| m.sensors.battery_info()).flatten();
    let net = enabled(NETWORK).then(|| m.network.rates()).flatten();
    let mib = |v: f64| v / 1048576.;
    [
        s.cpu.map(f64::from),
        gpu.and_then(|g| g.util).map(f64::from),
        s.ram_pct().map(f64::from),
        gpu.and_then(|g| g.vram_pct()).map(f64::from),
        temps[0],
        temps[1],
        (s.cpu_mhz > 0.).then_some(s.cpu_mhz as f64),
        s.commit.map(|v| mib(v.0 as f64)),
        net.map(|v| mib(v[0])),
        net.map(|v| mib(v[1])),
        s.disk.active.map(f64::from),
        s.disk.latency_ms.map(f64::from),
        io[0].map(mib),
        io[1].map(mib),
        battery.and_then(|b| b.percent).map(f64::from),
        battery.filter(|b| b.discharging).and_then(|b| b.rate_w),
        enabled(POWER).then(|| m.sensors.reading(true).2).flatten(),
        battery.map(|b| if b.charging { 100. } else { 0. }),
        s.processes.map(f64::from),
    ]
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Query {
    pub metric: usize,
    pub span: i64,
    pub offset: i64,
}
pub struct Point {
    pub at: i64,
    pub avg: f64,
    pub peak: f64,
    pub ms: i64,
    pub session: i64,
    pub last_session: i64,
}
pub struct Report {
    pub ranking: Vec<Ranking>,
    pub query: Query,
    pub start: i64,
    pub end: i64,
    pub step: i64,
    pub points: Vec<Point>,
    pub bytes: u64,
    pub oldest: Option<i64>,
}

enum Job {
    Data(Box<Bucket>),
    Configure(Config, bool),
    Query(Query, u64),
    Flush,
}
enum Reply {
    Report(Report, u64),
    Saved,
    Failed,
    Cleared,
    Dropped,
}
struct Worker {
    tx: SyncSender<Job>,
    rx: Receiver<Reply>,
    join: thread::JoinHandle<()>,
}
impl Worker {
    fn start(config: Config) -> Option<Self> {
        let path = std::path::PathBuf::from(std::env::var_os("LOCALAPPDATA")?)
            .join(crate::identity::DATA_DIR)
            .join("history.db");
        let (tx, input) = mpsc::sync_channel(36);
        let (output, rx) = mpsc::channel();
        let join = thread::Builder::new()
            .name("history".into())
            .spawn(move || {
                let mut db = None;
                let mut pending = Vec::new();
                let mut cfg = config;
                let mut clearing = false;
                let mut purge_apps = !cfg.apps;
                let mut last = Instant::now();
                loop {
                    let job = input.recv_timeout(Duration::from_secs(60));
                    let stop = matches!(job, Err(mpsc::RecvTimeoutError::Disconnected));
                    let mut query = None;
                    match job {
                        Ok(Job::Data(b)) => {
                            if pending.len() == 30 {
                                pending.remove(0);
                                let _ = output.send(Reply::Dropped);
                            }
                            pending.push(*b);
                            if pending.len() < 6 && last.elapsed().as_secs() < 60 {
                                continue;
                            }
                        }
                        Ok(Job::Configure(next, clear)) => {
                            cfg = next;
                            if !cfg.apps {
                                purge_apps = true;
                                for row in &mut pending {
                                    row.apps.clear();
                                }
                            }
                            if clear {
                                pending.clear();
                                db = None;
                                clearing = true;
                            }
                        }
                        Ok(Job::Query(q, token)) => query = Some((q, token)),
                        _ => {}
                    }
                    let result = (|| -> std::result::Result<(), Box<dyn std::error::Error>> {
                        if clearing {
                            store::clear(&path)?;
                            write_setting(SETTINGS, w!("HistoryDeletePending"), 0);
                            if deletion_pending() {
                                return Err("Cannot complete history deletion".into());
                            }
                            clearing = false;
                            let _ = output.send(Reply::Cleared);
                        }
                        if !cfg.on {
                            return Ok(());
                        }
                        if db.is_none() {
                            db = Some(store::Store::open(&path)?);
                        }
                        let storage = db.as_mut().unwrap();
                        if purge_apps {
                            storage.clear_apps()?;
                            purge_apps = false;
                        }
                        let at = now();
                        if query.is_none() || last.elapsed().as_secs() >= 60 {
                            storage.maintain_size(&path)?;
                            storage.flush(&pending, at, cfg.days)?;
                            pending.clear();
                            last = Instant::now();
                            let _ = output.send(Reply::Saved);
                        }
                        if let Some((q, token)) = query {
                            let mut report = storage.report(&path, q, at, cfg.days)?;
                            if cfg.apps {
                                storage.rank(&mut report)?;
                            }
                            let _ = output.send(Reply::Report(report, token));
                        }
                        Ok(())
                    })();
                    if result.is_err() {
                        let _ = output.send(Reply::Failed);
                    }
                    if stop || (!cfg.on && !clearing) {
                        break;
                    }
                }
            })
            .ok()?;
        Some(Self { tx, rx, join })
    }
}

pub struct State {
    collector: Collector,
    pub config: Config,
    pub report: Option<Report>,
    pub failed: bool,
    pub dropped: usize,
    pub clearing: bool,
    worker: Option<Worker>,
    bucket: Option<Bucket>,
    session: i64,
    last: Option<(i64, Instant)>,
    requested: Option<Query>,
    token: u64,
}
impl State {
    fn new() -> Self {
        let config = Config::load();
        let mut s = Self {
            collector: Collector::default(),
            config,
            report: None,
            failed: false,
            dropped: 0,
            clearing: false,
            worker: None,
            bucket: None,
            session: 0,
            last: None,
            requested: None,
            token: 0,
        };
        if deletion_pending() {
            s.clearing = true;
            s.send(Job::Configure(config, true));
        } else if config.on {
            s.send(Job::Flush);
        }
        s
    }
    fn send(&mut self, job: Job) -> bool {
        if self.worker.is_none() {
            self.worker = Worker::start(self.config);
        }
        if self
            .worker
            .as_ref()
            .is_some_and(|w| w.tx.try_send(job).is_ok())
        {
            true
        } else {
            self.failed = true;
            false
        }
    }
    fn finish(&mut self) {
        if let Some(b) = self.bucket.take() {
            if !self.send(Job::Data(Box::new(b))) {
                self.dropped += 1;
            }
        }
    }
    pub fn configure(&mut self, cfg: Config, clear: bool) -> bool {
        if self.clearing || (cfg.apps && !cfg.on) || !(1..=30).contains(&cfg.days) || !cfg.save() {
            return false;
        }
        if clear {
            write_setting(SETTINGS, w!("HistoryDeletePending"), 1);
            if !deletion_pending() {
                self.config.save();
                return false;
            }
        } else {
            if !cfg.apps {
                if let Some(b) = self.bucket.as_mut() {
                    b.apps.clear();
                }
            }
            self.finish();
        }
        if !self.send(Job::Configure(cfg, clear)) {
            if clear {
                write_setting(SETTINGS, w!("HistoryDeletePending"), 0);
            }
            self.config.save();
            return false;
        }
        self.config = cfg;
        self.collector = Collector::default();
        self.last = None;
        self.bucket = None;
        self.report = None;
        self.requested = None;
        self.clearing = clear;
        if clear {
            self.dropped = 0;
        }
        true
    }
    pub fn request(&mut self, q: Query) {
        if self.config.on
            && !self.clearing
            && self.requested != Some(q)
            && self.send(Job::Query(q, self.token + 1))
        {
            self.token += 1;
            self.requested = Some(q);
            if self.report.as_ref().is_some_and(|r| r.query != q) {
                self.report = None;
            }
        }
    }
    pub(crate) fn poll(&mut self) {
        let Some(w) = &self.worker else { return };
        while let Ok(reply) = w.rx.try_recv() {
            match reply {
                Reply::Report(r, token)
                    if token == self.token && Some(r.query) == self.requested && !self.clearing =>
                {
                    self.report = Some(r);
                    self.requested = None;
                }
                Reply::Failed => {
                    self.failed = true;
                    self.requested = None;
                }
                Reply::Dropped => self.dropped += 1,
                Reply::Saved => self.failed = false,
                Reply::Cleared => {
                    self.clearing = false;
                    self.failed = false;
                }
                _ => {}
            }
        }
        if !self.config.on && !self.clearing {
            self.worker = None;
        }
        if let Some(r) = self.report.as_mut() {
            let cutoff = now() - i64::from(self.config.days) * DAY;
            if r.start < cutoff {
                r.points.retain(|p| p.at >= cutoff);
                r.oldest = r.oldest.filter(|&t| t >= cutoff);
            }
        }
    }
    pub fn release_view(&mut self) {
        self.report = None;
        self.requested = None;
    }
    #[cfg(test)]
    pub(crate) fn seed_example(&mut self, at: i64) {
        assert!(self.config.apps && self.config.paused);
        for i in 0..90 {
            let mut bucket = Bucket {
                at: at - 900 + i * 10,
                session: 1,
                ..Default::default()
            };
            let mut values = [None; COUNT];
            let load = if i == 45 {
                96.
            } else {
                12. + (i as f64 / 6.).sin() * 6. + ((i * 17) % 13) as f64
            };
            values[0] = Some(load);
            bucket.push(values, 10000);
            for (name, share) in [
                ("Renderer.exe", 0.68),
                ("Studio.exe", 0.25),
                ("Preview.exe", 0.07),
            ] {
                let cpu = load * share;
                bucket.apps.push(Sample {
                    name: name.into(),
                    values: [Some(cpu), None, None, None, None, None],
                    score: cpu,
                });
            }
            self.worker
                .as_ref()
                .unwrap()
                .tx
                .send(Job::Data(Box::new(bucket)))
                .unwrap();
        }
        self.worker.as_ref().unwrap().tx.send(Job::Flush).unwrap();
    }
}
fn deletion_pending() -> bool {
    (!cfg!(test) || std::env::var_os("joltmon_ISOLATED_CHILD").is_some())
        && read_dword(SETTINGS, w!("HistoryDeletePending")) == Some(1)
}
thread_local! {static STATE:RefCell<State>=RefCell::new(State::new());}
pub fn with<T>(f: impl FnOnce(&mut State) -> T) -> T {
    STATE.with_borrow_mut(f)
}
pub fn recording() -> bool {
    with(|s| s.config.on && !s.config.paused && !s.clearing)
}
pub fn days() -> u32 {
    with(|s| s.config.days)
}
pub fn resume() {
    with(|s| {
        s.finish();
        s.release_view();
        s.collector = Collector::default();
        s.last = None;
        if s.config.on {
            s.send(Job::Flush);
        }
    })
}
pub fn tick(m: &Monitor, io: [Option<f64>; 2]) {
    with(|s| {
        s.poll();
        if !s.config.on || s.config.paused || s.clearing {
            return;
        }
        let at = now();
        let instant = Instant::now();
        let elapsed = s.last.replace((at, instant)).and_then(|(old, t)| {
            let ms = instant.duration_since(t).as_millis() as i64;
            ((0..=4).contains(&(at - old)) && (1..=4000).contains(&ms)).then_some(ms)
        });
        if elapsed.is_none() || s.bucket.as_ref().is_some_and(|b| b.at / 10 != at / 10) {
            s.finish();
        }
        if elapsed.is_none() {
            s.collector = Collector::default();
            s.session = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos() as i64;
        }
        let b = s.bucket.get_or_insert_with(|| Bucket {
            at,
            session: s.session,
            ..Default::default()
        });
        b.push(sample(m, io), elapsed.unwrap_or(1000));
        if s.config.apps {
            s.collector.collect(m, &mut b.apps);
        }
    });
}
pub fn shutdown() {
    with(|s| {
        s.finish();
        if let Some(w) = s.worker.take() {
            drop(w.tx);
            let _ = w.join.join();
        }
    });
}

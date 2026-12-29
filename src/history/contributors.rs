use super::*;
use crate::apps;

#[derive(Default)]
pub(super) struct Collector {
    worker: Option<apps::Worker>,
    last: Option<Instant>,
}

#[derive(Clone, Debug)]
pub(super) struct Sample {
    pub name: String,
    pub values: [Option<f64>; 6],
    pub score: f64,
}
pub struct Ranking {
    pub name: String,
    pub peak: f64,
    pub minutes: i64,
}

impl Collector {
    pub fn collect(&mut self, m: &Monitor, top: &mut Vec<Sample>) {
        let owned;
        let snapshot = if enabled(RECORDER) {
            self.worker = None;
            m.recorder.fresh_apps()
        } else {
            if self.worker.is_none() {
                self.worker = apps::Worker::for_history();
            }
            owned = self.worker.as_ref().and_then(|w| w.output.try_recv().ok());
            owned.as_ref().filter(|s| s.fresh_at(Instant::now()))
        };
        let Some(snapshot) = snapshot else { return };
        if snapshot.sampled == self.last {
            return;
        }
        self.last = snapshot.sampled;
        let ram = m.snap.ram.map(|(_, total)| total).unwrap_or(0);
        let vram = m.snap.main_gpu().map_or(0, |gpu| gpu.vram_total);
        for app in &snapshot.apps {
            let values = app.usage.numbers();
            let [cpu, memory, read, write, gpu, video] = values.map(|v| v.unwrap_or(0.));
            let share = |v: f64, total: u64| {
                if total == 0 {
                    0.
                } else {
                    v * 100. / total as f64
                }
            };
            // Rank by the busiest resource. I/O is process-wide (including
            // non-disk transfers) and uses a 100 MiB/s reference scale.
            let score = cpu
                .max(gpu)
                .max(share(memory, ram))
                .max(share(video, vram))
                .max(((read + write) / 1048576.).min(100.));
            if score <= 0. || !score.is_finite() {
                continue;
            }
            if let Some(old) = top.iter_mut().find(|a| a.name == app.name) {
                for (dst, v) in old.values.iter_mut().zip(values) {
                    if v > *dst {
                        *dst = v;
                    }
                }
                old.score = old.score.max(score);
            } else {
                if top.len() == 5 && score <= top[4].score {
                    continue;
                }
                let name = app.name.rsplit(['\\', '/']).next().unwrap_or_default();
                if name.is_empty() || name.len() > 1024 || name.contains([':', '\0']) {
                    continue;
                }
                top.push(Sample {
                    name: name.into(),
                    values,
                    score,
                });
            }
            top.sort_by(|a, b| {
                b.score
                    .total_cmp(&a.score)
                    .then_with(|| a.name.cmp(&b.name))
            });
            top.truncate(5);
        }
    }
}

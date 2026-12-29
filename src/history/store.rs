//! A single connection owned by the writer. Column names come exclusively
//! from the fixed metric catalog, never from settings or user input.
use super::*;
use rusqlite::{params_from_iter, Connection};
use std::{fs, path::Path};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
const BUDGET: u64 = 250 * 1024 * 1024;

fn files(path: &Path) -> impl Iterator<Item = std::path::PathBuf> + '_ {
    ["", "-wal", "-shm", "-journal"].into_iter().map(|suffix| {
        let mut name = path.as_os_str().to_owned();
        name.push(suffix);
        name.into()
    })
}

pub(super) fn clear(path: &Path) -> Result<()> {
    for file in files(path) {
        match fs::remove_file(file) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e.into()),
            _ => {}
        }
    }
    Ok(())
}

pub(super) struct Store {
    db: Connection,
    insert: String,
    rollup: String,
    next_rollup: i64,
}

impl Store {
    pub(super) fn open(path: &Path) -> Result<Self> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let db = Connection::open(path)?;
        db.busy_timeout(Duration::from_millis(750))?;
        let mut columns = String::new();
        let mut aggregates = String::new();
        for key in KEYS {
            columns +=
                &format!(",{key}_sum INTEGER,{key}_ms INTEGER,{key}_peak INTEGER,{key}_n INTEGER");
            aggregates += &format!(",sum({key}_sum),sum({key}_ms),max({key}_peak),sum({key}_n)");
        }
        match db.query_row("PRAGMA user_version", [], |r| r.get::<_, i32>(0))? {
            0 => {
                let schema = format!("(at INTEGER, session INTEGER,duration INTEGER{columns}, PRIMARY KEY(at,session)) WITHOUT ROWID");
                db.execute_batch(&format!(
                    "PRAGMA auto_vacuum=INCREMENTAL;
                    BEGIN; CREATE TABLE recent {schema}; CREATE TABLE archive {schema};
                    PRAGMA user_version=1; COMMIT;"
                ))?;
            }
            1 | 2 => (),
            _ => return Err("Unsupported history version".into()),
        }
        if db.query_row("PRAGMA user_version", [], |r| r.get::<_, i32>(0))? == 1 {
            db.execute_batch("BEGIN;
                CREATE TABLE names(id INTEGER PRIMARY KEY, name TEXT UNIQUE NOT NULL COLLATE NOCASE);
                CREATE TABLE activity(at INTEGER, app INTEGER, cpu REAL, ram REAL, reads REAL,
                    writes REAL, gpu REAL, vram REAL, score REAL, PRIMARY KEY(at,app)) WITHOUT ROWID;
                CREATE INDEX by_app ON activity(app);
                CREATE TRIGGER unused_name AFTER DELETE ON activity BEGIN
                    DELETE FROM names WHERE id=old.app AND NOT EXISTS(SELECT 1 FROM activity WHERE app=old.app);
                END;
                PRAGMA user_version=2; COMMIT;")?;
        }
        // Reserve space for the WAL and its shared memory index.
        db.execute_batch(
            "PRAGMA journal_mode=WAL; PRAGMA synchronous=NORMAL;
            PRAGMA cache_size=-2048; PRAGMA wal_autocheckpoint=256;
            PRAGMA journal_size_limit=2097152; PRAGMA max_page_count=57344;",
        )?;
        let insert = format!(
            "INSERT INTO recent VALUES (?{} )",
            ",?".repeat(2 + KEYS.len() * 4)
        );
        let rollup = format!(
            "INSERT INTO archive SELECT min(at),session,sum(duration){aggregates}
            FROM recent WHERE at < ? GROUP BY at/60,session"
        );
        Ok(Self {
            db,
            insert,
            rollup,
            next_rollup: 0,
        })
    }

    pub(super) fn flush(&mut self, rows: &[Bucket], now: i64, days: u32) -> Result<()> {
        let cutoff = now - i64::from(days) * DAY;
        self.expire_apps(cutoff)?;
        for table in ["recent", "archive"] {
            let mut stmt = self.db.prepare_cached(&format!(
                "DELETE FROM {table} WHERE (at,session) IN
                (SELECT at,session FROM {table} WHERE at < ? LIMIT 512)"
            ))?;
            while stmt.execute([cutoff])? == 512 {}
        }
        if now >= self.next_rollup || self.next_rollup > now + 600 {
            // Move complete minutes in bounded transactions, including after long sleeps.
            let end = (now - DAY).div_euclid(60) * 60;
            while let Some(first) =
                self.db
                    .query_row("SELECT min(at) FROM recent WHERE at < ?", [end], |r| {
                        r.get::<_, Option<i64>>(0)
                    })?
            {
                let limit = end.min(first / 60 * 60 + 3600);
                let tx = self.db.transaction()?;
                tx.prepare_cached(&self.rollup)?.execute([limit])?;
                tx.execute("DELETE FROM recent WHERE at < ?", [limit])?;
                tx.commit()?;
            }
            self.db.execute_batch("PRAGMA incremental_vacuum(128)")?;
            self.next_rollup = now + 600;
        }
        // Commit last so an error in maintenance cannot replay a saved batch.
        if !rows.is_empty() {
            let tx = self.db.transaction()?;
            {
                let mut stmt = tx.prepare_cached(&self.insert)?;
                for row in rows.iter().filter(|r| r.at >= cutoff) {
                    let params = [Some(row.at), Some(row.session), Some(row.duration)]
                        .into_iter()
                        .chain(
                            row.stats
                                .iter()
                                .flat_map(|s| [Some(s.sum), Some(s.ms), s.peak, Some(s.n)]),
                        );
                    stmt.execute(params_from_iter(params))?;
                    if !row.apps.is_empty() {
                        Self::save_apps(&tx, row)?;
                    }
                }
            }
            tx.commit()?;
        }
        Ok(())
    }

    pub(super) fn report(&self, path: &Path, query: Query, now: i64, days: u32) -> Result<Report> {
        let end = now - query.offset;
        let start = (end - query.span).max(now - i64::from(days) * DAY);
        let key = KEYS[query.metric];
        let divisor = precision(query.metric);
        let step = match query.span {
            21600 => 30,
            86400 => 120,
            604800 => 900,
            2592000 => 3600,
            n => ((n + 8999) / 9000 * 10).max(10),
        };
        let select = |table: &str| {
            format!(
                "SELECT at,session,{key}_sum AS total,{key}_ms AS ms,{key}_peak AS peak
            FROM {table} WHERE at>=?1 AND at<?2 AND {key}_ms>0"
            )
        };
        let sql = format!(
            "SELECT (at-?1)/?3, sum(total),sum(ms),max(peak),min(session),max(session)
            FROM ({} UNION ALL {}) GROUP BY 1 ORDER BY 1 LIMIT 1000",
            select("recent"),
            select("archive")
        );
        let mut stmt = self.db.prepare_cached(&sql)?;
        let points = stmt
            .query_map([start, end + 1, step], |r| {
                let ms: i64 = r.get(2)?;
                let sum: i64 = r.get(1)?;
                Ok(Point {
                    at: start + r.get::<_, i64>(0)? * step,
                    avg: sum as f64 / ms as f64 / divisor,
                    peak: r.get::<_, i64>(3)? as f64 / divisor,
                    ms,
                    session: r.get(4)?,
                    last_session: r.get(5)?,
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        let oldest = self.db.query_row(
            "SELECT min(t) FROM (SELECT min(at) t FROM recent WHERE at>=?1
            UNION ALL SELECT min(at) FROM archive WHERE at>=?1)",
            [now - i64::from(days) * DAY],
            |r| r.get(0),
        )?;
        let bytes = size(path);
        Ok(Report {
            ranking: Vec::new(),
            query,
            start,
            end,
            step,
            points,
            oldest,
            bytes,
        })
    }

    fn save_apps(db: &Connection, row: &Bucket) -> Result<()> {
        let at = row.at.div_euclid(60) * 60;
        let mut name = db.prepare_cached("INSERT OR IGNORE INTO names(name) VALUES(?)")?;
        let mut save=db.prepare_cached("INSERT INTO activity SELECT ?1,id,?3,?4,?5,?6,?7,?8,?9 FROM names WHERE name=?2
            ON CONFLICT(at,app) DO UPDATE SET
            cpu=CASE WHEN cpu IS NULL OR excluded.cpu>cpu THEN excluded.cpu ELSE cpu END,
            ram=CASE WHEN ram IS NULL OR excluded.ram>ram THEN excluded.ram ELSE ram END,
            reads=CASE WHEN reads IS NULL OR excluded.reads>reads THEN excluded.reads ELSE reads END,
            writes=CASE WHEN writes IS NULL OR excluded.writes>writes THEN excluded.writes ELSE writes END,
            gpu=CASE WHEN gpu IS NULL OR excluded.gpu>gpu THEN excluded.gpu ELSE gpu END,
            vram=CASE WHEN vram IS NULL OR excluded.vram>vram THEN excluded.vram ELSE vram END,
            score=max(score,excluded.score)")?;
        for a in &row.apps {
            name.execute([&a.name])?;
            let [cpu, ram, read, write, gpu, vram] = a.values;
            save.execute(rusqlite::params![
                at, a.name, cpu, ram, read, write, gpu, vram, a.score
            ])?;
        }
        db.prepare_cached(
            "DELETE FROM activity WHERE at=?1 AND app IN
            (SELECT app FROM activity WHERE at=?1 ORDER BY score DESC,app LIMIT -1 OFFSET 5)",
        )?
        .execute([at])?;
        Ok(())
    }
    fn expire_apps(&self, cutoff: i64) -> Result<()> {
        let mut stmt = self.db.prepare_cached(
            "DELETE FROM activity WHERE (at,app) IN
            (SELECT at,app FROM activity WHERE at<? LIMIT 1024)",
        )?;
        while stmt.execute([cutoff])? == 1024 {}
        Ok(())
    }
    pub(super) fn clear_apps(&self) -> Result<()> {
        self.expire_apps(i64::MAX)
    }
    pub(super) fn rank(&self, r: &mut Report) -> Result<()> {
        let metric = match r.query.metric {
            1 | 5 => "gpu",
            2 | 7 => "ram",
            3 => "vram",
            12 => "reads",
            13 => "writes",
            _ => "cpu",
        };
        // Walk the time-ordered primary key once. GROUP BY app would sort up
        // to 216,000 samples into a temporary B-tree on every refresh.
        let sql = format!(
            "SELECT app,{metric} FROM activity WHERE at>=? AND at<? AND {metric} IS NOT NULL"
        );
        let mut stmt = self.db.prepare_cached(&sql)?;
        let mut rows = stmt.query([r.start.div_euclid(60) * 60, r.end])?;
        let mut totals = std::collections::HashMap::<i64, (f64, i64)>::new();
        while let Some(row) = rows.next()? {
            let entry = totals.entry(row.get(0)?).or_default();
            entry.0 = entry.0.max(row.get(1)?);
            entry.1 += 1;
        }
        let mut top: Vec<_> = totals
            .into_iter()
            .filter(|(_, (peak, _))| *peak > 0.)
            .collect();
        top.sort_unstable_by(|(i, (a, _)), (j, (b, _))| b.total_cmp(a).then(i.cmp(j)));
        let mut names = self
            .db
            .prepare_cached("SELECT name FROM names WHERE id=?")?;
        r.ranking.clear();
        for (id, (peak, minutes)) in top.into_iter().take(5) {
            r.ranking.push(Ranking {
                name: names.query_row([id], |row| row.get(0))?,
                peak,
                minutes,
            });
        }
        Ok(())
    }

    pub(super) fn maintain_size(&self, path: &Path) -> Result<()> {
        if size(path) > BUDGET - 32 * 1024 * 1024 {
            let reclaim = || -> Result<()> {
                self.db.execute_batch("PRAGMA incremental_vacuum(2048)")?;
                let busy: i32 = self
                    .db
                    .query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |r| r.get(0))?;
                if busy != 0 {
                    return Err("Checkpoint blocked by another reader".into());
                }
                Ok(())
            };
            reclaim()?;
            while size(path) > BUDGET - 32 * 1024 * 1024 {
                let mut removed = 0;
                for table in ["archive", "recent"] {
                    removed = self.db.execute(
                        &format!(
                            "DELETE FROM {table} WHERE (at,session) IN
                        (SELECT at,session FROM {table} ORDER BY at LIMIT 1024)"
                        ),
                        [],
                    )?;
                    if removed > 0 {
                        break;
                    }
                }
                reclaim()?;
                self.expire_apps(self.db.query_row("SELECT min(t) FROM (SELECT min(at) t FROM recent UNION ALL SELECT min(at) FROM archive)",[],|r|r.get::<_,Option<i64>>(0))?.unwrap_or(i64::MAX))?;
                if removed == 0 && size(path) > BUDGET - 32 * 1024 * 1024 {
                    return Err("Storage limit reached".into());
                }
            }
        }
        Ok(())
    }
}

fn size(path: &Path) -> u64 {
    files(path)
        .filter_map(|p| fs::metadata(p).ok())
        .map(|m| m.len())
        .sum()
}

#[cfg(test)]
mod tests {
    use super::*;
    fn bucket(at: i64, session: i64, value: f64, ms: i64) -> Bucket {
        let mut b = Bucket {
            at,
            session,
            ..Default::default()
        };
        let mut values = [None; COUNT];
        values[0] = Some(value);
        b.push(values, ms);
        b
    }
    fn path(name: &str) -> std::path::PathBuf {
        std::env::temp_dir().join(format!("joltmon-history-{}-{name}.db", std::process::id()))
    }
    #[test]
    fn weighted_peaks_gaps_restart_and_retention() -> Result<()> {
        let path = path("rollup");
        clear(&path)?;
        let now = 100 * DAY;
        let query = Query {
            metric: 0,
            span: 30 * DAY,
            offset: 0,
        };
        {
            let mut db = Store::open(&path)?;
            db.flush(
                &[
                    bucket(now - 2 * DAY, 1, 100., 1000),
                    bucket(now - 2 * DAY + 10, 1, 20., 3000),
                    bucket(now - DAY, 2, 40., 5000),
                    bucket(now - 10, 3, 60., 1000),
                ],
                now,
                30,
            )?;
            db.next_rollup = 0;
            db.flush(&[], now, 30)?;
            assert_eq!(
                db.db
                    .query_row("SELECT count(*) FROM archive", [], |r| r.get::<_, i64>(0))?,
                1
            );
        }
        let mut db = Store::open(&path)?;
        let r = db.report(&path, query, now, 30)?;
        assert_eq!(r.points.len(), 3);
        assert_eq!((r.points[0].avg, r.points[0].peak), (40., 100.));
        assert!(db
            .report(&path, Query { metric: 1, ..query }, now, 30)?
            .points
            .is_empty());
        assert_eq!(db.report(&path, query, now, 1)?.points.len(), 2);
        db.flush(&[], now + 1, 1)?;
        assert_eq!(db.report(&path, query, now + 1, 30)?.points.len(), 1);
        drop(db);
        clear(&path)?;
        assert!(files(&path).all(|f| !f.exists()));
        Ok(())
    }
    #[test]
    fn failed_batch_is_atomic_and_newer_versions_are_preserved() -> Result<()> {
        let path = path("failure");
        clear(&path)?;
        let mut db = Store::open(&path)?;
        let at = now();
        assert!(db
            .flush(&[bucket(at, 1, 1., 1000), bucket(at, 1, 2., 1000)], at, 30)
            .is_err());
        assert_eq!(
            db.db
                .query_row("SELECT count(*) FROM recent", [], |r| r.get::<_, i64>(0))?,
            0
        );
        db.db.execute_batch("PRAGMA user_version=99")?;
        drop(db);
        assert!(Store::open(&path).is_err());
        clear(&path)
    }
    #[test]
    fn full_database_and_locked_writer_can_retry_without_duplicates() -> Result<()> {
        let path = path("limits");
        clear(&path)?;
        let mut db = Store::open(&path)?;
        let now = now();
        let rows: Vec<_> = (1..=512)
            .map(|i| bucket(now - i * 10, 1, 25., 1000))
            .collect();
        let pages: i64 = db.db.query_row("PRAGMA page_count", [], |r| r.get(0))?;
        db.db
            .execute_batch(&format!("PRAGMA max_page_count={pages}"))?;
        assert!(db.flush(&rows, now, 30).is_err());
        db.db.execute_batch("PRAGMA max_page_count=57344")?;
        db.db.busy_timeout(Duration::from_millis(10))?;
        let other = Connection::open(&path)?;
        other.execute_batch("BEGIN IMMEDIATE")?;
        assert!(db.flush(&rows, now, 30).is_err());
        other.execute_batch("ROLLBACK")?;
        drop(other);
        db.flush(&rows, now, 30)?;
        assert_eq!(
            db.db
                .query_row("SELECT count(*) FROM recent", [], |r| r.get::<_, i64>(0))?,
            rows.len() as i64
        );
        drop(db);
        clear(&path)
    }
    #[test]
    fn app_migration_ranking_retention_and_opt_out() -> Result<()> {
        let path = path("activity");
        clear(&path)?;
        let now = 100 * DAY;
        let mut db = Store::open(&path)?;
        db.flush(&[bucket(now - 90, 1, 5., 1000)], now, 30)?;
        db.db
            .execute_batch("DROP TABLE activity; DROP TABLE names; PRAGMA user_version=1;")?;
        drop(db);
        let mut db = Store::open(&path)?;
        let mut before = bucket(now - 2 * DAY, 1, 10., 1000);
        let sample = |name: &str, cpu: f64| Sample {
            name: name.into(),
            values: [Some(cpu), None, None, None, None, None],
            score: cpu,
        };
        before.apps.push(sample("old.exe", 5.));
        let mut a = bucket(now - 60, 2, 88., 1000);
        let mut b = bucket(now - 50, 2, 10., 1000);
        a.apps = (1..=5)
            .map(|n| sample(&format!("app{n}.exe"), n as f64))
            .collect();
        b.apps = vec![sample("APP4.exe", 88.), sample("new.exe", 20.)];
        db.flush(&[before, a, b], now, 30)?;
        drop(db);
        let mut db = Store::open(&path)?;
        let mut r = db.report(
            &path,
            Query {
                metric: 0,
                span: 900,
                offset: 0,
            },
            now,
            30,
        )?;
        db.rank(&mut r)?;
        assert_eq!(r.ranking.len(), 5);
        assert_eq!(r.ranking[0].name, "app4.exe");
        assert_eq!(r.ranking[0].peak, 88.);
        assert_eq!(r.ranking[0].minutes, 1);
        assert_eq!(r.points.len(), 3);
        db.flush(&[], now, 1)?;
        let names = || {
            db.db
                .query_row("SELECT count(*) FROM names", [], |r| r.get::<_, i64>(0))
        };
        assert_eq!(names()?, 5);
        db.clear_apps()?;
        assert_eq!(names()?, 0);
        db.rank(&mut r)?;
        assert!(r.ranking.is_empty());
        assert_eq!(db.report(&path, r.query, now, 1)?.points.len(), 3);
        drop(db);
        clear(&path)
    }
    #[test]
    fn recover_unfinished_transaction() -> Result<()> {
        const CHILD: &str = "JOLTMON_TEST_WAL_DIR";
        if let Some(dir) = std::env::var_os(CHILD) {
            let path = std::path::PathBuf::from(dir).join("wal-test.db");
            assert!(!path.exists());
            let mut db = Store::open(&path)?;
            db.flush(&[bucket(100 * DAY, 1, 33., 1000)], 100 * DAY, 30)?;
            db.db
                .execute_batch("BEGIN IMMEDIATE; DELETE FROM recent;")?;
            std::process::exit(0);
        }
        let dir = std::env::temp_dir().join(format!("joltmon-wal-{}", std::process::id()));
        fs::create_dir(&dir)?;
        let status = std::process::Command::new(std::env::current_exe()?)
            .args([
                "--exact",
                "history::store::tests::recover_unfinished_transaction",
            ])
            .env(CHILD, &dir)
            .status()?;
        assert!(status.success());
        let path = dir.join("wal-test.db");
        let db = Store::open(&path)?;
        assert_eq!(
            db.db
                .query_row("SELECT count(*) FROM recent", [], |r| r.get::<_, i64>(0))?,
            1
        );
        drop(db);
        clear(&path)?;
        fs::remove_dir(dir)?;
        Ok(())
    }
    #[test]
    #[ignore = "30-day app query latency benchmark"]
    fn month_of_app_queries_stays_fast() -> Result<()> {
        let path = path("app-query");
        clear(&path)?;
        let db = Store::open(&path)?;
        let end = 100 * DAY;
        let start = end - 30 * DAY;
        let tx = db.db.unchecked_transaction()?;
        {
            let mut name = tx.prepare("INSERT INTO names(name) VALUES(?)")?;
            for i in 0..96 {
                name.execute([format!("fixture-{i}.exe")])?;
            }
            let mut insert = tx.prepare("INSERT INTO activity VALUES(?,?,?,?,?,?,?,?,?)")?;
            for minute in 0..30 * 1440 {
                let at = start + minute * 60;
                for i in 0..5 {
                    insert.execute(rusqlite::params![
                        at,
                        ((minute / 13 + i) % 96) + 1,
                        (i + 1) as f64,
                        Some(1024.),
                        Some(0.),
                        Some(0.),
                        Some(0.),
                        Some(0.),
                        i as f64,
                    ])?;
                }
            }
        }
        tx.commit()?;
        let query = |db: &Store, sql: &str| -> Result<std::time::Duration> {
            let begin = Instant::now();
            let mut stmt = db.db.prepare_cached(sql)?;
            let rows: Vec<(i64, f64, i64)> = stmt
                .query_map([start, end], |row| {
                    Ok((row.get(0)?, row.get(1)?, row.get(2)?))
                })?
                .collect::<rusqlite::Result<_>>()?;
            assert!(!rows.is_empty());
            Ok(begin.elapsed())
        };
        let aggregate =
            "SELECT app,max(cpu),count(cpu) FROM activity WHERE at>=? AND at<? AND cpu IS NOT NULL GROUP BY app ORDER BY 2 DESC, app LIMIT 5";
        let mut sql_times = Vec::new();
        let mut rank_times = Vec::new();
        for _ in 0..20 {
            sql_times.push(query(&db, aggregate)?);
            let mut report = Report {
                ranking: Vec::new(),
                query: Query {
                    metric: 0,
                    span: 30 * DAY,
                    offset: 0,
                },
                start,
                end,
                step: 3600,
                points: Vec::new(),
                oldest: None,
                bytes: 0,
            };
            let begin = Instant::now();
            db.rank(&mut report)?;
            rank_times.push(begin.elapsed());
            assert_eq!(report.ranking.len(), 5);
        }
        sql_times.sort_unstable();
        rank_times.sort_unstable();
        eprintln!(
            "216,000 app samples · SQL aggregate p95 {:?} · rank p95 {:?}",
            sql_times[18], rank_times[18]
        );
        assert!(rank_times[18] < std::time::Duration::from_millis(100));
        drop(db);
        clear(&path)
    }
    #[test]
    #[ignore = "accelerated 35-day release soak with per-minute transactions"]
    fn accelerated_history_soak() -> Result<()> {
        let path = path("soak");
        clear(&path)?;
        let mut db = Store::open(&path)?;
        let start = 100 * DAY;
        let mut largest = 0;
        for minute in 0..35 * 1440 {
            let at = start + minute * 60;
            let mut rows = Vec::with_capacity(6);
            for n in 0..6 {
                let mut b = Bucket {
                    at: at + n * 10,
                    session: minute / 1440,
                    ..Default::default()
                };
                b.push([Some((minute % 100) as f64); COUNT], 10000);
                for i in 0..5 {
                    b.apps.push(Sample {
                        name: format!("fixture-{}.exe", (minute / 13 + i) % 96),
                        values: [Some((i + n + 1) as f64); 6],
                        score: i as f64,
                    });
                }
                rows.push(b);
            }
            db.maintain_size(&path)?;
            db.flush(&rows, at + 60, 30)?;
            if minute % 60 == 0 {
                largest = largest.max(size(&path));
                assert!(largest < BUDGET);
            }
            if minute % 1440 == 1439 {
                drop(db);
                db = Store::open(&path)?;
            }
        }
        let end = start + 35 * DAY;
        db.flush(&[], end, 30)?;
        let started = Instant::now();
        let mut report = db.report(
            &path,
            Query {
                metric: 0,
                span: 30 * DAY,
                offset: 0,
            },
            end,
            30,
        )?;
        db.rank(&mut report)?;
        eprintln!(
            "35 days · peak {:.2} MiB · last 30 days including names {:?} · {} points",
            largest as f64 / 1048576.,
            started.elapsed(),
            report.points.len()
        );
        assert_eq!(report.oldest, Some(end - 30 * DAY));
        assert_eq!(report.ranking.len(), 5);
        assert_eq!(report.points.len(), 720);
        let mut timings = Vec::new();
        for _ in 0..20 {
            let start = Instant::now();
            let mut repeat = db.report(&path, report.query, end, 30)?;
            db.rank(&mut repeat)?;
            timings.push(start.elapsed());
        }
        timings.sort_unstable();
        eprintln!(
            "30-day system + app query p95 (20 warm runs): {:?}",
            timings[18]
        );
        assert_eq!(
            db.db
                .query_row("SELECT count(*) FROM activity", [], |r| r.get::<_, i64>(0))?,
            30 * 1440 * 5
        );
        assert_eq!(
            db.db
                .query_row("PRAGMA integrity_check", [], |r| r.get::<_, String>(0))?,
            "ok"
        );
        db.flush(&[], end, 1)?;
        assert_eq!(
            db.db
                .query_row("SELECT count(*) FROM activity", [], |r| r.get::<_, i64>(0))?,
            1440 * 5
        );
        drop(db);
        clear(&path)
    }
    #[test]
    fn month_of_readings_stays_bounded() -> Result<()> {
        let path = path("month");
        clear(&path)?;
        let mut db = Store::open(&path)?;
        let now = 100 * DAY;
        // Seed already compressed days and one day of ten-second observations.
        for day in (1..=31).rev() {
            let interval = if day == 1 { 10 } else { 60 };
            let rows: Vec<_> = (0..DAY / interval)
                .map(|i| {
                    let mut row = Bucket {
                        at: now - day * DAY + i * interval,
                        session: day,
                        ..Default::default()
                    };
                    row.push([Some(45.25); COUNT], interval * 1000);
                    row
                })
                .collect();
            db.flush(&rows, now, 30)?;
        }
        db.next_rollup = 0;
        db.flush(&[], now, 30)?;
        let count: i64 = db.db.query_row(
            "SELECT (SELECT count(*) FROM recent)+(SELECT count(*) FROM archive)",
            [],
            |r| r.get(0),
        )?;
        assert_eq!(count, 50400);
        let t = Instant::now();
        let r = db.report(
            &path,
            Query {
                metric: 18,
                span: 30 * DAY,
                offset: 0,
            },
            now,
            30,
        )?;
        eprintln!(
            "30 days: {} rows, {:.2} MiB including WAL, {:?} query",
            count,
            r.bytes as f64 / 1048576.,
            t.elapsed()
        );
        assert!(r.bytes < BUDGET && r.points.len() <= 1000);
        assert_eq!(r.oldest, Some(now - 30 * DAY));
        assert!(r.points.iter().all(|p| p.avg == 45.25));
        drop(db);
        clear(&path)
    }
}

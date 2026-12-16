use crate::timer::Event;
use rusqlite::{params, Connection, Result};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

const NOW: &str = "strftime('%Y-%m-%dT%H:%M:%fZ','now')";

/// Active days or clean blocks at one duration before suggesting the next.
const READY_AT: u32 = 14;

pub struct Db(Connection);

#[derive(Clone, Debug, Default, Serialize)]
pub struct Day {
    pub date: String,
    pub completed: u32,
    pub abandoned: u32,
    pub resets: u32,
    pub focus_seconds: u32,
}

#[derive(Debug, Default, Serialize)]
pub struct Rung {
    pub active_days: u32,
    pub completed: u32,
    pub clean: u32,
    pub ready: bool,
}

#[derive(Debug, Serialize)]
pub struct Badge {
    pub name: &'static str,
    pub hint: &'static str,
    pub earned: bool,
}

#[derive(Debug, Serialize)]
pub struct Entry {
    pub at: String,
    pub target_minutes: u32,
    pub outcome: String,
    pub elapsed_seconds: u32,
    pub resets_before_completion: Option<u32>,
}

#[derive(Debug, Serialize)]
pub struct Stats {
    /// The last 30 local days, oldest first, gaps included. The last is today.
    pub days: Vec<Day>,
    pub rungs: BTreeMap<u32, Rung>,
    pub day_streak: u32,
    pub best_day_streak: u32,
    pub clean_streak: u32,
    pub best_clean_streak: u32,
    pub badges: Vec<Badge>,
    pub log: Vec<Entry>,
    pub starting_minutes: Option<u32>,
}

/// SQL for a timestamp's local day as a whole number, so that "consecutive
/// days" is plain subtraction.
fn day(timestamp: &str) -> String {
    format!("CAST(julianday(date({timestamp},'localtime')) + 0.5 AS INTEGER)")
}

impl Db {
    pub fn open(path: &Path) -> Result<Db> {
        Self::init(Connection::open(path)?)
    }

    fn init(conn: Connection) -> Result<Db> {
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS sessions (
               id INTEGER PRIMARY KEY AUTOINCREMENT,
               started_at TEXT NOT NULL,
               ended_at TEXT NOT NULL,
               target_minutes INTEGER NOT NULL,
               elapsed_seconds INTEGER NOT NULL,
               status TEXT NOT NULL CHECK (status IN ('completed', 'abandoned')),
               resets_before_completion INTEGER NOT NULL DEFAULT 0
             );
             CREATE TABLE IF NOT EXISTS reset_events (
               id INTEGER PRIMARY KEY AUTOINCREMENT,
               occurred_at TEXT NOT NULL,
               target_minutes INTEGER NOT NULL,
               elapsed_seconds INTEGER NOT NULL
             );
             CREATE TABLE IF NOT EXISTS progression_log (
               id INTEGER PRIMARY KEY AUTOINCREMENT,
               changed_at TEXT NOT NULL,
               previous_minutes INTEGER NOT NULL,
               new_minutes INTEGER NOT NULL
             );",
        )?;
        Ok(Db(conn))
    }

    pub fn log(&self, event: Event) -> Result<()> {
        let (target, elapsed, status, resets, ago) = match event {
            Event::Started => return Ok(()),
            Event::Reset { target, elapsed } => {
                self.0.execute(
                    &format!("INSERT INTO reset_events (occurred_at, target_minutes, elapsed_seconds) VALUES ({NOW}, ?1, ?2)"),
                    params![target, elapsed],
                )?;
                return Ok(());
            }
            Event::Completed { target, resets, ago } => (target, target * 60, "completed", resets, ago),
            Event::Abandoned { target, elapsed, resets } => (target, elapsed, "abandoned", resets, 0),
        };
        // started_at is the start of the final unbroken stretch, so it always
        // agrees with elapsed_seconds.
        self.0.execute(
            "INSERT INTO sessions (started_at, ended_at, target_minutes, elapsed_seconds, status, resets_before_completion)
                 VALUES (strftime('%Y-%m-%dT%H:%M:%fZ','now', '-' || (?2 + ?5) || ' seconds'),
                         strftime('%Y-%m-%dT%H:%M:%fZ','now', '-' || ?5 || ' seconds'), ?1, ?2, ?3, ?4)",
            params![target, elapsed, status, resets, ago],
        )?;
        Ok(())
    }

    pub fn log_progression(&self, previous: u32, new: u32) -> Result<()> {
        self.0.execute(
            &format!("INSERT INTO progression_log (changed_at, previous_minutes, new_minutes) VALUES ({NOW}, ?1, ?2)"),
            params![previous, new],
        )?;
        Ok(())
    }

    pub fn completed_today(&self) -> Result<u32> {
        self.0.query_row(
            "SELECT count(*) FROM sessions WHERE status = 'completed' AND date(ended_at,'localtime') = date('now','localtime')",
            [],
            |r| r.get(0),
        )
    }

    // shortcut: reads the full history on each dashboard refresh, aggregate in SQL if it ever reaches ~100k rows
    pub fn stats(&self) -> Result<Stats> {
        let today: i64 = self.0.query_row(&format!("SELECT {}", day("'now'")), [], |r| r.get(0))?;

        let mut days: BTreeMap<i64, Day> = BTreeMap::new();
        let mut rungs: BTreeMap<u32, Rung> = BTreeMap::new();
        let mut rung_days = BTreeSet::new();
        let (mut clean_streak, mut best_clean_streak) = (0, 0);

        let mut query = self.0.prepare(&format!(
            "SELECT {}, target_minutes, elapsed_seconds, status = 'completed', resets_before_completion FROM sessions ORDER BY id",
            day("ended_at")
        ))?;
        let mut rows = query.query([])?;
        while let Some(r) = rows.next()? {
            let (day, target, elapsed, completed, resets): (i64, u32, u32, bool, u32) =
                (r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?);
            let clean = completed && resets == 0;
            let d = days.entry(day).or_default();
            if completed {
                d.completed += 1;
                d.focus_seconds += elapsed;
                let rung = rungs.entry(target).or_default();
                rung.completed += 1;
                rung.clean += clean as u32;
                rung.active_days += rung_days.insert((target, day)) as u32;
                rung.ready = rung.active_days >= READY_AT || rung.clean >= READY_AT;
            } else {
                d.abandoned += 1;
            }
            clean_streak = if clean { clean_streak + 1 } else { 0 };
            best_clean_streak = best_clean_streak.max(clean_streak);
        }

        let mut query = self.0.prepare(&format!("SELECT {}, count(*) FROM reset_events GROUP BY 1", day("occurred_at")))?;
        let mut rows = query.query([])?;
        while let Some(r) = rows.next()? {
            days.entry(r.get(0)?).or_default().resets = r.get(1)?;
        }

        let (mut run, mut best_day_streak, mut previous) = (0, 0, 0);
        for (&day, _) in days.iter().filter(|(_, d)| d.completed > 0) {
            run = if previous == day - 1 { run + 1 } else { 1 };
            best_day_streak = best_day_streak.max(run);
            previous = day;
        }
        // Today is still open, so a streak survives until a full day is missed.
        let day_streak = if previous >= today - 1 { run } else { 0 };

        let reached = |minutes: u32| rungs.range(minutes..).next().is_some();
        let badge = |name, hint, earned| Badge { name, hint, earned };
        let badges = vec![
            badge("First Unbroken Block", "Complete a block with no resets", best_clean_streak > 0),
            badge(
                "Zero-Reset Day",
                "End a day with completed blocks and no resets",
                // Only finished days: today's could still be lost to a reset.
                days.range(..today).any(|(_, d)| d.completed > 0 && d.resets == 0),
            ),
            badge("7-Day Rhythm", "Complete a block 7 days in a row", best_day_streak >= 7),
            badge("14-Day Adaptation", "Practice one duration on 14 days", rungs.values().any(|r| r.active_days >= 14)),
            badge("60-Minute Deep Dive", "Complete a block of 60 minutes or more", reached(60)),
            badge("90-Minute Summit", "Complete a 90-minute block", reached(90)),
        ];

        let mut window = Vec::new();
        for n in today - 29..=today {
            let mut d = days.remove(&n).unwrap_or_default();
            d.date = self.0.query_row("SELECT date(?1 - 0.5)", [n], |r| r.get(0))?;
            window.push(d);
        }

        Ok(Stats {
            days: window,
            rungs,
            day_streak,
            best_day_streak,
            clean_streak,
            best_clean_streak,
            badges,
            log: self.entries(200)?,
            starting_minutes: self.0.query_row(
                "SELECT coalesce((SELECT previous_minutes FROM progression_log ORDER BY id LIMIT 1),
                                 (SELECT target_minutes FROM sessions ORDER BY id LIMIT 1))",
                [],
                |r| r.get(0),
            )?,
        })
    }

    /// Sessions and resets in one list, newest first. A negative limit means all.
    fn entries(&self, limit: i64) -> Result<Vec<Entry>> {
        self.0
            .prepare(
                "SELECT ended_at AS at, target_minutes, status, elapsed_seconds, resets_before_completion FROM sessions
                 UNION ALL
                 SELECT occurred_at, target_minutes, 'reset', elapsed_seconds, NULL FROM reset_events
                 ORDER BY at DESC LIMIT ?1",
            )?
            .query_map([limit], |r| {
                Ok(Entry {
                    at: r.get(0)?,
                    target_minutes: r.get(1)?,
                    outcome: r.get(2)?,
                    elapsed_seconds: r.get(3)?,
                    resets_before_completion: r.get(4)?,
                })
            })?
            .collect()
    }

    pub fn export_csv(&self) -> Result<String> {
        let mut out = String::from("at,target_minutes,outcome,elapsed_seconds,resets_before_completion\n");
        for e in self.entries(-1)? {
            let resets = e.resets_before_completion.map(|n| n.to_string()).unwrap_or_default();
            out += &format!("{},{},{},{},{}\n", e.at, e.target_minutes, e.outcome, e.elapsed_seconds, resets);
        }
        Ok(out)
    }

    pub fn export_json(&self) -> Result<String> {
        self.0.query_row(
            "SELECT json_object(
               'sessions', json((SELECT json_group_array(json_object('id', id, 'started_at', started_at, 'ended_at', ended_at,
                  'target_minutes', target_minutes, 'elapsed_seconds', elapsed_seconds, 'status', status,
                  'resets_before_completion', resets_before_completion)) FROM sessions)),
               'reset_events', json((SELECT json_group_array(json_object('id', id, 'occurred_at', occurred_at,
                  'target_minutes', target_minutes, 'elapsed_seconds', elapsed_seconds)) FROM reset_events)),
               'progression_log', json((SELECT json_group_array(json_object('id', id, 'changed_at', changed_at,
                  'previous_minutes', previous_minutes, 'new_minutes', new_minutes)) FROM progression_log)))",
            [],
            |r| r.get(0),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn db() -> Db {
        Db::init(Connection::open_in_memory().unwrap()).unwrap()
    }

    /// A completed, clean block at local noon `ago` days back.
    fn past(db: &Db, ago: u32, target: u32) {
        db.0.execute(
            "INSERT INTO sessions (started_at, ended_at, target_minutes, elapsed_seconds, status)
             SELECT t, t, ?2, ?2 * 60, 'completed' FROM
               (SELECT strftime('%Y-%m-%dT%H:%M:%fZ', date('now','localtime','-' || ?1 || ' days') || ' 12:00', 'utc') AS t)",
            params![ago, target],
        )
        .unwrap();
    }

    fn earned(s: &Stats) -> Vec<&str> {
        s.badges.iter().filter(|b| b.earned).map(|b| b.name).collect()
    }

    #[test]
    fn today_counts_only_completed_time() {
        let db = db();
        db.log(Event::Started).unwrap();
        db.log(Event::Reset { target: 20, elapsed: 90 }).unwrap();
        db.log(Event::Completed { target: 20, resets: 1, ago: 0 }).unwrap();
        db.log(Event::Abandoned { target: 20, elapsed: 300, resets: 0 }).unwrap();
        let s = db.stats().unwrap();
        assert_eq!(s.days.len(), 30);
        let t = &s.days[29];
        assert_eq!((t.completed, t.abandoned, t.resets, t.focus_seconds), (1, 1, 1, 1200));
        let today: String = db.0.query_row("SELECT date('now','localtime')", [], |r| r.get(0)).unwrap();
        assert_eq!(t.date, today);
        assert_eq!(db.completed_today().unwrap(), 1);
        assert_eq!(s.log.len(), 3);
        assert!(earned(&s).is_empty());
    }

    #[test]
    fn a_completion_noticed_late_is_logged_when_it_happened() {
        let db = db();
        db.log(Event::Completed { target: 20, resets: 0, ago: 3 * 86400 }).unwrap();
        let days = db.stats().unwrap().days;
        assert_eq!((days[29].completed, days[26].completed), (0, 1));
    }

    #[test]
    fn streaks_readiness_and_badges() {
        let db = db();
        past(&db, 20, 60);
        for ago in (1..=14).rev() {
            past(&db, ago, 25);
        }
        let s = db.stats().unwrap();
        assert_eq!((s.day_streak, s.best_day_streak, s.clean_streak), (14, 14, 15));
        assert!(s.rungs[&25].ready && !s.rungs[&60].ready);
        assert_eq!(s.rungs[&25].active_days, 14);
        assert_eq!(
            earned(&s),
            ["First Unbroken Block", "Zero-Reset Day", "7-Day Rhythm", "14-Day Adaptation", "60-Minute Deep Dive"]
        );

        db.log(Event::Completed { target: 90, resets: 2, ago: 0 }).unwrap();
        let s = db.stats().unwrap();
        assert_eq!((s.day_streak, s.clean_streak, s.best_clean_streak), (15, 0, 15));
        assert!(earned(&s).contains(&"90-Minute Summit"));
    }

    #[test]
    fn a_missed_day_ends_the_streak() {
        let db = db();
        past(&db, 3, 25);
        past(&db, 2, 25);
        let s = db.stats().unwrap();
        assert_eq!((s.day_streak, s.best_day_streak), (0, 2));
    }

    #[test]
    fn exports_every_row() {
        let db = db();
        db.log(Event::Completed { target: 20, resets: 1, ago: 0 }).unwrap();
        db.log(Event::Reset { target: 20, elapsed: 90 }).unwrap();
        db.log_progression(20, 25).unwrap();
        let csv = db.export_csv().unwrap();
        assert_eq!(csv.lines().count(), 3);
        assert!(csv.contains(",20,completed,1200,1\n") && csv.contains(",20,reset,90,\n"));
        let json: serde_json::Value = serde_json::from_str(&db.export_json().unwrap()).unwrap();
        assert_eq!(json["sessions"][0]["elapsed_seconds"], 1200);
        assert_eq!(json["reset_events"][0]["elapsed_seconds"], 90);
        assert_eq!(json["progression_log"][0]["new_minutes"], 25);
        assert_eq!(db.stats().unwrap().starting_minutes, Some(20));
    }
}

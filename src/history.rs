//! the history database: every reading is stored in SQLite, and the drain rate is learnt from it.

use crate::battery::{Reading, Status};
use anyhow::Result;
use rusqlite::{Connection, params};
use std::path::Path;

// two readings further apart than this are not compared (the laptop was probably asleep).
const MAX_GAP_SECONDS: i64 = 600;

// open (or create) the database file and make sure the table exists
pub fn open(path: &Path) -> Result<Connection> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }

    let conn = Connection::open(path)?;
    conn.execute_batch(
        "
            CREATE TABLE IF NOT EXISTS samples (
                ts  INTEGER NOT NULL, -- unix time in seconds
                capacity    INTEGER NOT NULL, -- 0-100 %
                status  TEXT NOT NULL, -- Charging / Discharging / ...
                ac  INTEGER NOT NULL, -- 1 if the charger is plugged in
                rate REAL -- current_now or power_now, may be NULL
            );

            CREATE INDEX IF NOT EXISTS samples_ts ON samples(ts);
        "
    )?;
    Ok(conn)
}

// store one reading taken at unix time `ts`
pub fn record(conn: &Connection ,ts: i64, r: &Reading) -> Result<()> {
    conn.execute(
        "
            INSERT INTO samples (ts, capacity, status, ac, rate) VALUES (?1, ?2, ?3, ?4, ?5)
        ",
        params![ts, r.capacity, r.status.as_str(), r.ac_online as i64, r.rate]
    )?;
    Ok(())
}

// how many readings are stored.
pub fn count(conn: &Connection) -> Result<i64> {
    Ok(conn.query_row("SELECT count(*) FROM samples", [], |row| row.get(0))?)
}


/// the learnt drain rate in % per hour, from the last `hours` hours of history.
///
/// Walk through consecutive pairs of readings. A pair counts when BOTH are Discharging and they are at most MAK_GAP_SECONDS apart. Add up the % lost and the seconds passed over all counting pairs; the rate is (% lost) / (hours passed). None if there is less than 10 minutes of data.
pub fn drain_rate_per_hour(conn: &Connection, now: i64, hours: u64) -> Result<Option<f64>> {
    let since = now.saturating_sub((hours.min(i64::MAX as u64) as i64).saturating_mul(3600));
    let mut stmt = conn.prepare(
        "
            SELECT ts, capacity, status FROM samples WHERE ts >= ?1 ORDER BY ts
        "
    )?;
    let rows: Vec<(i64, i64, String)> = stmt
        .query_map([since], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?
        .collect::<Result<_, _>>()?;

    let discharging = Status::Discharging.as_str();
    let (mut lost, mut seconds) = (0i64, 0i64);
    for pair in rows.windows(2) {
        let (t0, c0, s0) = &pair[0];
        let (t1, c1, s1) = &pair[1];
        let gap = t1 - t0;
        if s0 == discharging && s1 == discharging && gap > 0 && gap <= MAX_GAP_SECONDS {
            lost += c0 - c1;
            seconds += gap;
        }
    }
    if seconds < 600 || lost <= 0 {
        return Ok(None);
    }
    Ok(Some(lost as f64 / (seconds as f64 / 3600.0)))
}


// minutes left at `capacity` % if the battery keeps losing `rate_per_hour` % per hour
pub fn predict_minutes(capacity: u8, rate_per_hour: f64) -> f64 {
    capacity as f64 / rate_per_hour * 60.0
}


/// one line per day for the last `days` days: (day, min %, max %, number of readings on battery).
/// hours on battery = readings x poll_seconds / 3600 (the caller knows poll_seconds).
pub fn daily_summary(conn: &Connection, now: i64, days: u64) -> Result<Vec<(String, i64, i64, f64)>> {
    let since = now.saturating_sub((days.min(i64::MAX as u64) as i64).saturating_mul(86_400));
    let mut stmt = conn.prepare(
        "
            SELECT date(ts, 'unixepoch', 'localtime') AS day, min(capacity), max(capacity), sum(CASE WHEN status = 'Discharging' THEN 1 ELSE 0 END) FROM samples WHERE ts >= ?1 GROUP BY day ORDER BY day
        "
    )?;
    let rows = stmt.query_map([since], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get::<_, i64>(3)? as f64)))?.collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reading(capacity: u8, status: Status) -> Reading {
        Reading { capacity, status, ac_online: status != Status::Discharging, now: None, rate: None}
    }

    #[test]
    fn learns_ten_percent_per_hour() {
        let conn = open(Path::new(":memory:")).unwrap();
        // 60 readings, one a minute, losing 1% every 6 minutes = 10% per hour
        for i in 0..=60 {
            record(&conn, 100 + i * 60, &reading(80 - (i / 6) as u8, Status::Discharging)).unwrap();
        }
        let rate = drain_rate_per_hour(&conn, 1000 + 3600, 72).unwrap().unwrap();
        assert!((rate - 10.0).abs() < 0.01, "{rate}");
        assert!((predict_minutes(50, rate) - 300.0).abs() < 0.5);
    }

    #[test]
    fn ignores_charging_and_gaps() {
        let conn = open(Path::new(":memory:")).unwrap();
        record(&conn, 0, &reading(50, Status::Discharging)).unwrap();
        record(&conn, 3600, &reading(40, Status::Discharging)).unwrap(); // 1h gap: asleep, ignored
        record(&conn, 3660, &reading(41, Status::Charging)).unwrap();
        assert_eq!(drain_rate_per_hour(&conn, 4000, 72).unwrap(), None);
        assert_eq!(count(&conn).unwrap(), 3);
    }
}

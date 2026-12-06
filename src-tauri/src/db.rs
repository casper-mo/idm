//! SQLite persistence for batches, jobs and settings.
//! Schema changes go in MIGRATIONS; the index of the last one applied is
//! kept in `PRAGMA user_version`.

use crate::model::{now_ms, Job, NewJob, Settings, Status};
use crate::ytdlp::args::Preset;
use rusqlite::{params, Connection, OptionalExtension, Row};
use std::path::Path;

const MIGRATIONS: &[&str] = &[
    // 1: initial schema
    r#"
    CREATE TABLE batches (
      id          TEXT PRIMARY KEY,
      source_url  TEXT NOT NULL,
      platform    TEXT NOT NULL,
      kind        TEXT NOT NULL,            -- single | playlist
      title       TEXT,
      output_dir  TEXT NOT NULL,
      preset      TEXT NOT NULL,
      index_width INTEGER NOT NULL DEFAULT 2,
      created_at  INTEGER NOT NULL
    );
    CREATE TABLE jobs (
      id             TEXT PRIMARY KEY,
      batch_id       TEXT NOT NULL REFERENCES batches(id) ON DELETE CASCADE,
      video_id       TEXT,
      url            TEXT NOT NULL,
      title          TEXT,
      playlist_index INTEGER,
      duration_s     INTEGER,
      thumbnail_url  TEXT,
      preset         TEXT NOT NULL,
      format_spec    TEXT,                  -- reserved for the v2 advanced picker
      status         TEXT NOT NULL,
      progress       REAL NOT NULL DEFAULT 0,
      bytes_total    INTEGER,
      file_path      TEXT,
      error_code     TEXT,
      error_detail   TEXT,
      attempts       INTEGER NOT NULL DEFAULT 0,
      position       INTEGER NOT NULL,
      created_at     INTEGER NOT NULL,
      finished_at    INTEGER
    );
    CREATE INDEX jobs_status_pos ON jobs(status, position);
    CREATE TABLE settings (key TEXT PRIMARY KEY, value TEXT NOT NULL);
    "#,
    // 3 is below; 2: imported cookies.txt per platform (M4)
    r#"
    CREATE TABLE cookies (
      platform    TEXT PRIMARY KEY,
      path        TEXT NOT NULL,
      imported_at INTEGER NOT NULL
    );
    "#,
    // 3: subtitles
    r#"
    ALTER TABLE batches ADD COLUMN subtitles INTEGER NOT NULL DEFAULT 0;
    ALTER TABLE jobs ADD COLUMN subtitle_files TEXT;   -- JSON [{lang, auto, path}]
    ALTER TABLE jobs ADD COLUMN subtitle_error TEXT;
    "#,
];

pub fn open(path: &Path) -> rusqlite::Result<Connection> {
    let mut conn = Connection::open(path)?;
    conn.pragma_update(None, "journal_mode", "WAL")?;
    conn.pragma_update(None, "foreign_keys", "ON")?;
    migrate(&mut conn)?;
    Ok(conn)
}

pub fn migrate(conn: &mut Connection) -> rusqlite::Result<()> {
    let current: usize = conn.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))? as usize;
    for (i, sql) in MIGRATIONS.iter().enumerate().skip(current) {
        let tx = conn.transaction()?;
        tx.execute_batch(sql)?;
        tx.pragma_update(None, "user_version", (i + 1) as i64)?;
        tx.commit()?;
    }
    Ok(())
}

const JOB_SELECT: &str = r#"
  SELECT j.id, j.batch_id, b.title, b.kind, b.platform, j.url, j.video_id, j.title,
         j.playlist_index, b.index_width, j.duration_s, j.thumbnail_url, j.preset,
         j.status, j.progress, j.bytes_total, j.file_path, j.error_code, j.error_detail,
         j.attempts, j.position, b.output_dir, j.created_at, j.finished_at,
         b.subtitles, j.subtitle_files, j.subtitle_error
  FROM jobs j JOIN batches b ON b.id = j.batch_id
"#;

fn job_from_row(r: &Row) -> rusqlite::Result<Job> {
    Ok(Job {
        id: r.get(0)?,
        batch_id: r.get(1)?,
        batch_title: r.get(2)?,
        batch_kind: r.get(3)?,
        platform: r.get(4)?,
        url: r.get(5)?,
        video_id: r.get(6)?,
        title: r.get(7)?,
        playlist_index: r.get(8)?,
        index_width: r.get(9)?,
        duration_s: r.get(10)?,
        thumbnail_url: r.get(11)?,
        preset: Preset::parse(&r.get::<_, String>(12)?),
        status: Status::parse(&r.get::<_, String>(13)?),
        progress: r.get(14)?,
        bytes_total: r.get(15)?,
        file_path: r.get(16)?,
        error_code: r.get(17)?,
        error_detail: r.get(18)?,
        attempts: r.get(19)?,
        position: r.get(20)?,
        output_dir: r.get(21)?,
        created_at: r.get(22)?,
        finished_at: r.get(23)?,
        subtitles: r.get(24)?,
        subtitle_files: r.get::<_, Option<String>>(25)?.and_then(|s| serde_json::from_str(&s).ok()),
        subtitle_error: r.get(26)?,
    })
}

pub struct NewBatch<'a> {
    pub source_url: &'a str,
    pub platform: &'a str,
    pub kind: &'a str,
    pub title: Option<&'a str>,
    pub output_dir: &'a str,
    pub preset: Preset,
    pub index_width: i64,
    pub subtitles: bool,
}

/// Inserts a batch and its jobs in one transaction; returns the new job ids.
pub fn insert_batch(
    conn: &mut Connection,
    batch: &NewBatch,
    jobs: &[NewJob],
) -> rusqlite::Result<(String, Vec<String>)> {
    let tx = conn.transaction()?;
    let batch_id = uuid::Uuid::new_v4().to_string();
    let now = now_ms();
    tx.execute(
        "INSERT INTO batches (id, source_url, platform, kind, title, output_dir, preset, index_width, created_at, subtitles)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
        params![
            batch_id,
            batch.source_url,
            batch.platform,
            batch.kind,
            batch.title,
            batch.output_dir,
            batch.preset.as_str(),
            batch.index_width,
            now,
            batch.subtitles
        ],
    )?;
    let mut pos: i64 = tx.query_row("SELECT COALESCE(MAX(position), 0) FROM jobs", [], |r| r.get(0))?;
    let mut ids = Vec::with_capacity(jobs.len());
    for j in jobs {
        pos += 1;
        let id = uuid::Uuid::new_v4().to_string();
        tx.execute(
            "INSERT INTO jobs (id, batch_id, video_id, url, title, playlist_index, duration_s, thumbnail_url,
                               preset, status, position, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, 'queued', ?10, ?11)",
            params![
                id,
                batch_id,
                j.video_id,
                j.url,
                j.title,
                j.playlist_index,
                j.duration_s,
                j.thumbnail_url,
                batch.preset.as_str(),
                pos,
                now
            ],
        )?;
        ids.push(id);
    }
    tx.commit()?;
    Ok((batch_id, ids))
}

pub fn get_job(conn: &Connection, id: &str) -> rusqlite::Result<Option<Job>> {
    conn.query_row(&format!("{JOB_SELECT} WHERE j.id = ?1"), [id], job_from_row)
        .optional()
}

/// Active = everything not done; history = done, newest first.
pub fn list_jobs(conn: &Connection, history: bool) -> rusqlite::Result<Vec<Job>> {
    let sql = if history {
        format!("{JOB_SELECT} WHERE j.status = 'done' ORDER BY j.finished_at DESC LIMIT 500")
    } else {
        format!("{JOB_SELECT} WHERE j.status != 'done' ORDER BY j.position")
    };
    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt.query_map([], job_from_row)?;
    rows.collect()
}

/// The next queued jobs in order, skipping ids that are already running.
pub fn next_queued(conn: &Connection, limit: usize, skip: &[String]) -> rusqlite::Result<Vec<Job>> {
    let mut stmt = conn.prepare(&format!(
        "{JOB_SELECT} WHERE j.status = 'queued' ORDER BY j.position LIMIT ?1"
    ))?;
    let rows = stmt.query_map([(limit + skip.len()) as i64], job_from_row)?;
    Ok(rows
        .filter_map(Result::ok)
        .filter(|j| !skip.contains(&j.id))
        .take(limit)
        .collect())
}

pub fn set_status(conn: &Connection, id: &str, status: Status) -> rusqlite::Result<()> {
    let finished = matches!(status, Status::Done).then(now_ms);
    conn.execute(
        "UPDATE jobs SET status = ?2, finished_at = COALESCE(?3, finished_at) WHERE id = ?1",
        params![id, status.as_str(), finished],
    )?;
    Ok(())
}

pub fn start_attempt(conn: &Connection, id: &str) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE jobs SET status = 'downloading', attempts = attempts + 1, error_code = NULL, error_detail = NULL
         WHERE id = ?1",
        [id],
    )?;
    Ok(())
}

pub fn set_title(conn: &Connection, id: &str, title: &str) -> rusqlite::Result<()> {
    conn.execute("UPDATE jobs SET title = ?2 WHERE id = ?1", params![id, title])?;
    Ok(())
}

pub fn set_progress(conn: &Connection, id: &str, progress: f64, bytes_total: Option<u64>) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE jobs SET progress = ?2, bytes_total = COALESCE(?3, bytes_total) WHERE id = ?1",
        params![id, progress, bytes_total.map(|b| b as i64)],
    )?;
    Ok(())
}

pub fn finish(conn: &Connection, id: &str, file_path: Option<&str>, note: Option<&str>) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE jobs SET status = 'done', progress = 1, file_path = ?2, error_code = NULL, error_detail = ?3,
                         finished_at = ?4 WHERE id = ?1",
        params![id, file_path, note, now_ms()],
    )?;
    Ok(())
}

pub fn set_subtitles(
    conn: &Connection,
    id: &str,
    files: Option<&[crate::ytdlp::subs::SubtitleFile]>,
    error: Option<&str>,
) -> rusqlite::Result<()> {
    let json = files.map(|f| serde_json::to_string(f).expect("subtitle list serializes"));
    conn.execute(
        "UPDATE jobs SET subtitle_files = ?2, subtitle_error = ?3 WHERE id = ?1",
        params![id, json, error],
    )?;
    Ok(())
}

pub fn fail(conn: &Connection, id: &str, code: &str, detail: &str) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE jobs SET status = 'failed', error_code = ?2, error_detail = ?3 WHERE id = ?1",
        params![id, code, detail],
    )?;
    Ok(())
}

/// Moves jobs in any of `from` to `to`; returns the ids it changed.
pub fn bulk_status(conn: &Connection, from: &[Status], to: Status) -> rusqlite::Result<Vec<String>> {
    let list = from.iter().map(|s| format!("'{}'", s.as_str())).collect::<Vec<_>>().join(",");
    let mut stmt = conn.prepare(&format!("SELECT id FROM jobs WHERE status IN ({list})"))?;
    let ids: Vec<String> = stmt.query_map([], |r| r.get(0))?.filter_map(Result::ok).collect();
    conn.execute(
        &format!("UPDATE jobs SET status = ?1 WHERE status IN ({list})"),
        [to.as_str()],
    )?;
    Ok(ids)
}

pub fn delete_job(conn: &Connection, id: &str) -> rusqlite::Result<()> {
    conn.execute("DELETE FROM jobs WHERE id = ?1", [id])?;
    conn.execute("DELETE FROM batches WHERE id NOT IN (SELECT DISTINCT batch_id FROM jobs)", [])?;
    Ok(())
}

pub fn clear_history(conn: &Connection) -> rusqlite::Result<()> {
    conn.execute("DELETE FROM jobs WHERE status = 'done'", [])?;
    conn.execute("DELETE FROM batches WHERE id NOT IN (SELECT DISTINCT batch_id FROM jobs)", [])?;
    Ok(())
}

/// True when every job of the batch has finished (done, failed or canceled).
pub fn batch_summary(conn: &Connection, batch_id: &str) -> rusqlite::Result<(bool, i64, i64)> {
    conn.query_row(
        "SELECT SUM(status IN ('queued','downloading','merging','paused')) = 0,
                SUM(status = 'done'), COUNT(*)
         FROM jobs WHERE batch_id = ?1",
        [batch_id],
        |r| Ok((r.get::<_, Option<bool>>(0)?.unwrap_or(true), r.get::<_, Option<i64>>(1)?.unwrap_or(0), r.get(2)?)),
    )
}

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CookieInfo {
    pub platform: String,
    pub imported_at: i64,
}

pub fn set_cookies(conn: &Connection, platform: &str, path: &str) -> rusqlite::Result<()> {
    conn.execute(
        "INSERT INTO cookies (platform, path, imported_at) VALUES (?1, ?2, ?3)
         ON CONFLICT(platform) DO UPDATE SET path = excluded.path, imported_at = excluded.imported_at",
        params![platform, path, now_ms()],
    )?;
    Ok(())
}

pub fn cookie_path(conn: &Connection, platform: &str) -> Option<String> {
    conn.query_row("SELECT path FROM cookies WHERE platform = ?1", [platform], |r| r.get(0))
        .optional()
        .ok()
        .flatten()
}

pub fn list_cookies(conn: &Connection) -> rusqlite::Result<Vec<CookieInfo>> {
    let mut stmt = conn.prepare("SELECT platform, imported_at FROM cookies ORDER BY platform")?;
    let rows = stmt.query_map([], |r| Ok(CookieInfo { platform: r.get(0)?, imported_at: r.get(1)? }))?;
    rows.collect()
}

pub fn remove_cookies(conn: &Connection, platform: &str) -> rusqlite::Result<Option<String>> {
    let path = cookie_path(conn, platform);
    conn.execute("DELETE FROM cookies WHERE platform = ?1", [platform])?;
    Ok(path)
}

pub fn load_settings(conn: &Connection) -> Settings {
    conn.query_row("SELECT value FROM settings WHERE key = 'app'", [], |r| r.get::<_, String>(0))
        .ok()
        .and_then(|v| serde_json::from_str(&v).ok())
        .unwrap_or_default()
}

pub fn save_settings(conn: &Connection, s: &Settings) -> rusqlite::Result<()> {
    let json = serde_json::to_string(s).expect("settings serialize");
    conn.execute(
        "INSERT INTO settings (key, value) VALUES ('app', ?1)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        [json],
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mem() -> Connection {
        let mut c = Connection::open_in_memory().unwrap();
        c.pragma_update(None, "foreign_keys", "ON").unwrap();
        migrate(&mut c).unwrap();
        c
    }

    fn batch() -> NewBatch<'static> {
        NewBatch {
            source_url: "https://youtu.be/x",
            platform: "youtube",
            kind: "single",
            title: None,
            output_dir: "/tmp",
            preset: Preset::P720,
            index_width: 2,
            subtitles: true,
        }
    }

    fn new_job(url: &str) -> NewJob {
        NewJob { url: url.into(), video_id: None, title: None, playlist_index: None, duration_s: None, thumbnail_url: None }
    }

    #[test]
    fn migrate_is_idempotent() {
        let mut c = mem();
        migrate(&mut c).unwrap();
        let v: i64 = c.query_row("PRAGMA user_version", [], |r| r.get(0)).unwrap();
        assert_eq!(v as usize, MIGRATIONS.len());
    }

    #[test]
    fn queue_order_and_lifecycle() {
        let mut c = mem();
        let (_, ids) = insert_batch(&mut c, &batch(), &[new_job("a"), new_job("b"), new_job("c")]).unwrap();
        let next = next_queued(&c, 2, &[ids[0].clone()]).unwrap();
        assert_eq!(next.iter().map(|j| j.url.as_str()).collect::<Vec<_>>(), ["b", "c"]);
        assert_eq!(next[0].preset, Preset::P720);

        start_attempt(&c, &ids[0]).unwrap();
        finish(&c, &ids[0], Some("/tmp/a.mp4"), None).unwrap();
        assert_eq!(list_jobs(&c, true).unwrap().len(), 1);
        assert_eq!(list_jobs(&c, false).unwrap().len(), 2);

        assert!(next[0].subtitles);
        assert_eq!(next[0].subtitle_files, None);
        let files = vec![crate::ytdlp::subs::SubtitleFile { lang: "ar".into(), auto: false, path: "/tmp/a.ar.srt".into() }];
        set_subtitles(&c, &ids[0], Some(&files), None).unwrap();
        assert_eq!(get_job(&c, &ids[0]).unwrap().unwrap().subtitle_files, Some(files));
        let (done, ok, total) = batch_summary(&c, &next[0].batch_id).unwrap();
        assert!(!done);
        assert_eq!((ok, total), (1, 3));

        let moved = bulk_status(&c, &[Status::Queued], Status::Paused).unwrap();
        assert_eq!(moved.len(), 2);
        clear_history(&c).unwrap();
        assert_eq!(list_jobs(&c, true).unwrap().len(), 0);
    }

    #[test]
    fn cookies_crud() {
        let c = mem();
        assert_eq!(cookie_path(&c, "instagram"), None);
        set_cookies(&c, "instagram", "/x/instagram.txt").unwrap();
        set_cookies(&c, "instagram", "/y/instagram.txt").unwrap();
        assert_eq!(cookie_path(&c, "instagram").as_deref(), Some("/y/instagram.txt"));
        assert_eq!(list_cookies(&c).unwrap().len(), 1);
        assert_eq!(remove_cookies(&c, "instagram").unwrap().as_deref(), Some("/y/instagram.txt"));
        assert!(list_cookies(&c).unwrap().is_empty());
    }

    #[test]
    fn settings_roundtrip_with_defaults() {
        let c = mem();
        assert_eq!(load_settings(&c).max_concurrent, 3);
        let mut s = load_settings(&c);
        s.max_concurrent = 5;
        s.output_dir = Some("D:\\Videos".into());
        save_settings(&c, &s).unwrap();
        assert_eq!(load_settings(&c).output_dir.as_deref(), Some("D:\\Videos"));
    }
}

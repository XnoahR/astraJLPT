//! Database backups in the S3 bucket, under `backups/` (kept private: the
//! bucket's public-read policy only covers `deck/*` and `bank/*`).
//!
//! - `db-backup [--keep-days N]`: a consistent snapshot (`VACUUM INTO`),
//!   gzipped, uploaded as `backups/astra-YYYYMMDD-HHMMSS.db.gz`; snapshots
//!   older than N days (default 14) are deleted, always keeping the newest 3.
//! - `db-backups`: lists the snapshots.
//! - `db-restore KEY [--out PATH]`: downloads one and writes the database
//!   file; swapping it in is left to the operator (stop the server first).

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::Context;
use astra_core::config::{Config, S3};
use flate2::read::GzDecoder;
use flate2::write::GzEncoder;
use flate2::Compression;

use crate::media::Store;

const PREFIX: &str = "backups/";
/// Snapshots never deleted by age.
const KEEP_NEWEST: usize = 3;

/// `YYYYMMDD-HHMMSS` (UTC) for unix seconds.
pub fn stamp(secs: i64) -> String {
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400);
    // civil-from-days (Howard Hinnant)
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}{m:02}{d:02}-{:02}{:02}{:02}", rem / 3600, rem % 3600 / 60, rem % 60)
}

/// Unix seconds of a `backups/astra-YYYYMMDD-HHMMSS.db.gz` key.
fn key_time(key: &str) -> Option<i64> {
    let s = key.strip_prefix(PREFIX)?.strip_prefix("astra-")?.strip_suffix(".db.gz")?;
    let (date, time) = s.split_once('-')?;
    if date.len() != 8 || time.len() != 6 {
        return None;
    }
    let n = |r: std::ops::Range<usize>, v: &str| v.get(r)?.parse::<i64>().ok();
    let (y, m, d) = (n(0..4, date)?, n(4..6, date)?, n(6..8, date)?);
    let (hh, mm, ss) = (n(0..2, time)?, n(2..4, time)?, n(4..6, time)?);
    // days-from-civil
    let y2 = if m <= 2 { y - 1 } else { y };
    let era = y2.div_euclid(400);
    let yoe = y2 - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    Some(days * 86_400 + hh * 3600 + mm * 60 + ss)
}

/// Keys to delete: older than `keep_days`, never one of the newest few.
fn expired(mut keys: Vec<String>, now: i64, keep_days: i64) -> Vec<String> {
    keys.retain(|k| key_time(k).is_some());
    keys.sort_by_key(|k| std::cmp::Reverse(key_time(k)));
    keys.into_iter()
        .skip(KEEP_NEWEST)
        .filter(|k| key_time(k).is_some_and(|t| now - t > keep_days * 86_400))
        .collect()
}

fn database_path(config: &Config) -> anyhow::Result<PathBuf> {
    let url = &config.database_url;
    let path = url.strip_prefix("sqlite://").or_else(|| url.strip_prefix("sqlite:")).context("DATABASE_URL is not a sqlite:// URL")?;
    Ok(PathBuf::from(path.split('?').next().unwrap_or(path)))
}

fn s3(config: &Config) -> anyhow::Result<&S3> {
    config.s3.as_ref().context("set ASTRA_S3_BUCKET, ASTRA_S3_REGION, ASTRA_S3_ACCESS_KEY_ID and ASTRA_S3_SECRET_ACCESS_KEY in .env")
}

pub async fn backup(config: &Config, keep_days: i64) -> anyhow::Result<()> {
    let store = Arc::new(Store::new(s3(config)?)?);
    let db_path = database_path(config)?;
    anyhow::ensure!(db_path.is_file(), "no database at {}", db_path.display());
    let snapshot = config.data_dir.join(format!(".backup-{}.db", std::process::id()));
    let _ = std::fs::remove_file(&snapshot);

    // A consistent copy while the server keeps running (WAL included).
    let db = sqlx::SqlitePool::connect(&format!("sqlite://{}", db_path.display())).await?;
    sqlx::query("VACUUM INTO ?").bind(snapshot.to_string_lossy().to_string()).execute(&db).await.context("VACUUM INTO")?;
    db.close().await;

    let raw = std::fs::read(&snapshot)?;
    let _ = std::fs::remove_file(&snapshot);
    let mut gz = GzEncoder::new(Vec::new(), Compression::default());
    gz.write_all(&raw)?;
    let body = gz.finish()?;

    let now = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs() as i64;
    let key = format!("{PREFIX}astra-{}.db.gz", stamp(now));
    store.put_bytes(&key, body.clone(), "application/gzip", "private, no-store").await?;
    println!("backup: {key} ({} KB, database {} KB)", body.len() / 1024, raw.len() / 1024);

    let existing: Vec<String> = store.existing(PREFIX).await?.into_keys().collect();
    for old in expired(existing, now, keep_days) {
        store.delete(&old).await?;
        println!("removed {old}");
    }
    Ok(())
}

pub async fn list(config: &Config) -> anyhow::Result<()> {
    let store = Store::new(s3(config)?)?;
    let mut items: Vec<(String, u64)> = store.existing(PREFIX).await?.into_iter().collect();
    items.sort();
    for (key, size) in &items {
        println!("{key}\t{} KB", size / 1024);
    }
    if items.is_empty() {
        println!("no backups yet");
    }
    Ok(())
}

pub async fn restore(config: &Config, key: &str, out: Option<&Path>) -> anyhow::Result<()> {
    anyhow::ensure!(key_time(key).is_some(), "not a backup key: {key} (see db-backups)");
    let store = Store::new(s3(config)?)?;
    let gz = store.get_bytes(key).await?;
    let mut raw = Vec::new();
    GzDecoder::new(&gz[..]).read_to_end(&mut raw).context("unpacking the backup")?;
    let out = out.map(Path::to_path_buf).unwrap_or_else(|| config.data_dir.join(key.trim_start_matches(PREFIX).trim_end_matches(".gz")));
    anyhow::ensure!(!out.exists(), "{} already exists; choose another --out", out.display());
    std::fs::write(&out, &raw)?;
    println!("restored {key} to {} ({} KB).", out.display(), raw.len() / 1024);
    println!("To use it: stop the server, move it over the database file ({}), start the server.", database_path(config)?.display());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stamps_round_trip() {
        assert_eq!(stamp(0), "19700101-000000");
        assert_eq!(stamp(1_795_870_800), "20261128-130000");
        let k = format!("{PREFIX}astra-{}.db.gz", stamp(1_795_870_812));
        assert_eq!(key_time(&k), Some(1_795_870_812));
        assert_eq!(key_time("backups/other.txt"), None);
    }

    #[test]
    fn keeps_recent_and_the_newest_few() {
        let day = 86_400;
        let now = 100 * day;
        let key = |d: i64| format!("{PREFIX}astra-{}.db.gz", stamp(now - d * day));
        let keys = vec![key(0), key(1), key(20), key(30), key(40), "backups/notes.txt".to_owned()];
        assert_eq!(expired(keys, now, 14), [key(30), key(40)], "the newest 3 stay even when old");
        let old_only = vec![key(30), key(40), key(50), key(60)];
        assert_eq!(expired(old_only, now, 14), [key(60)]);
    }
}

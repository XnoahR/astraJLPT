//! Uploads media folders to the S3 bucket (AWS S3 or S3-compatible): `data/deck` → `deck/…`,
//! `data/bank` → `bank/…`. Objects already in the bucket with the same size
//! are skipped, so a sync after a re-import only sends what changed.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use anyhow::Context;
use astra_core::config::S3;
use rusty_s3::actions::ListObjectsV2;
use rusty_s3::{Bucket, Credentials, S3Action, UrlStyle};
use tokio::sync::Semaphore;
use tokio::task::JoinSet;

/// Uploads at the same time.
const PARALLEL: usize = 16;
const SIGN_FOR: Duration = Duration::from_secs(3600);

pub struct Store {
    bucket: Bucket,
    creds: Credentials,
    http: reqwest::Client,
}

pub fn content_type(path: &str) -> &'static str {
    match path.rsplit('.').next().map(str::to_ascii_lowercase).as_deref() {
        Some("mp3") => "audio/mpeg",
        Some("m4a") => "audio/mp4",
        Some("ogg") | Some("oga") => "audio/ogg",
        Some("wav") => "audio/wav",
        Some("webp") => "image/webp",
        Some("png") => "image/png",
        Some("jpg") | Some("jpeg") => "image/jpeg",
        Some("gif") => "image/gif",
        Some("svg") => "image/svg+xml",
        Some("pdf") => "application/pdf",
        Some("json") => "application/json",
        _ => "application/octet-stream",
    }
}

/// Every file under `dir`, as (relative path with `/`, full path, size).
fn files(dir: &Path) -> anyhow::Result<Vec<(String, PathBuf, u64)>> {
    let mut out = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        for entry in std::fs::read_dir(&d).with_context(|| format!("reading {}", d.display()))? {
            let entry = entry?;
            let path = entry.path();
            let meta = entry.metadata()?;
            if meta.is_dir() {
                stack.push(path);
            } else if meta.is_file() {
                let rel = path.strip_prefix(dir)?.to_string_lossy().replace('\\', "/");
                // reports and dot files stay local
                if rel.starts_with('.') || rel.ends_with("import-report.json") {
                    continue;
                }
                out.push((rel, path, meta.len()));
            }
        }
    }
    out.sort();
    Ok(out)
}

impl Store {
    pub fn new(s3: &S3) -> anyhow::Result<Self> {
        let endpoint = url::Url::parse(&s3.endpoint()).context("S3 endpoint")?;
        let style = if s3.path_style { UrlStyle::Path } else { UrlStyle::VirtualHost };
        let bucket = Bucket::new(endpoint, style, s3.bucket.clone(), s3.region.clone()).context("S3 bucket")?;
        Ok(Self {
            bucket,
            creds: Credentials::new(s3.access_key_id.clone(), s3.secret_access_key.clone()),
            http: reqwest::Client::builder().timeout(Duration::from_secs(300)).build()?,
        })
    }

    /// Sizes of the objects under `prefix`.
    pub async fn existing(&self, prefix: &str) -> anyhow::Result<HashMap<String, u64>> {
        let mut out = HashMap::new();
        let mut token: Option<String> = None;
        loop {
            let mut list = self.bucket.list_objects_v2(Some(&self.creds));
            list.with_prefix(prefix);
            if let Some(t) = &token {
                list.with_continuation_token(t.clone());
            }
            let res = self.http.get(list.sign(SIGN_FOR)).send().await.context("listing the bucket")?;
            let status = res.status();
            let body = res.text().await?;
            anyhow::ensure!(status.is_success(), "listing the bucket: {status}: {}", body.chars().take(300).collect::<String>());
            let page = ListObjectsV2::parse_response(&body).context("reading the bucket listing")?;
            for o in page.contents {
                out.insert(o.key, o.size.unwrap_or(0));
            }
            match page.next_continuation_token {
                Some(t) => token = Some(t),
                None => break,
            }
        }
        Ok(out)
    }

    /// Uploads `dir` under `prefix/`. Returns (uploaded, already there).
    pub async fn sync(self: &Arc<Self>, dir: &Path, prefix: &str) -> anyhow::Result<(usize, usize)> {
        if !dir.is_dir() {
            return Ok((0, 0));
        }
        let local = files(dir)?;
        let remote = self.existing(&format!("{prefix}/")).await?;
        let local_count = local.len();
        let todo: Vec<_> = local.into_iter().filter(|(rel, _, size)| remote.get(&format!("{prefix}/{rel}")) != Some(size)).collect();
        let total = todo.len();
        let limit = Arc::new(Semaphore::new(PARALLEL));
        let mut tasks = JoinSet::new();
        for (rel, path, _) in todo {
            let store = self.clone();
            let permit = limit.clone().acquire_owned().await?;
            let key = format!("{prefix}/{rel}");
            tasks.spawn(async move {
                let _permit = permit;
                store.put(&key, &path).await.with_context(|| format!("uploading {key}"))
            });
        }
        let mut done = 0;
        while let Some(r) = tasks.join_next().await {
            r??;
            done += 1;
            if done % 500 == 0 {
                println!("  {prefix}: {done}/{total} uploaded");
            }
        }
        Ok((total, local_count - total))
    }

    async fn put(&self, key: &str, path: &Path) -> anyhow::Result<()> {
        let body = tokio::fs::read(path).await?;
        self.put_bytes(key, body, content_type(key), "public, max-age=604800").await
    }

    /// Uploads bytes (3 tries).
    pub async fn put_bytes(&self, key: &str, body: Vec<u8>, content_type: &str, cache_control: &str) -> anyhow::Result<()> {
        let url = self.bucket.put_object(Some(&self.creds), key).sign(SIGN_FOR);
        for attempt in 1..=3 {
            let res = self
                .http
                .put(url.clone())
                .header(reqwest::header::CONTENT_TYPE, content_type)
                .header(reqwest::header::CACHE_CONTROL, cache_control)
                .body(body.clone())
                .send()
                .await;
            match res {
                Ok(r) if r.status().is_success() => return Ok(()),
                Ok(r) if attempt == 3 => {
                    let status = r.status();
                    anyhow::bail!("{status}: {}", r.text().await.unwrap_or_default().chars().take(300).collect::<String>())
                }
                Err(e) if attempt == 3 => return Err(e.into()),
                _ => tokio::time::sleep(Duration::from_secs(attempt)).await,
            }
        }
        Ok(())
    }
}

impl Store {
    pub async fn get_bytes(&self, key: &str) -> anyhow::Result<Vec<u8>> {
        let url = self.bucket.get_object(Some(&self.creds), key).sign(SIGN_FOR);
        let res = self.http.get(url).send().await?;
        let status = res.status();
        anyhow::ensure!(status.is_success(), "downloading {key}: {status}");
        Ok(res.bytes().await?.to_vec())
    }

    pub async fn delete(&self, key: &str) -> anyhow::Result<()> {
        let url = self.bucket.delete_object(Some(&self.creds), key).sign(SIGN_FOR);
        let res = self.http.delete(url).send().await?;
        let status = res.status();
        anyhow::ensure!(status.is_success(), "deleting {key}: {status}");
        Ok(())
    }
}

/// `media-sync`: both media folders, or `only` one of them (`deck`, `bank`).
pub async fn sync_all(s3: &S3, data_dir: &Path, only: Option<&str>) -> anyhow::Result<()> {
    let store = Arc::new(Store::new(s3)?);
    for prefix in ["deck", "bank"] {
        if only.is_some_and(|o| o != prefix) {
            continue;
        }
        let dir = data_dir.join(prefix);
        let (uploaded, unchanged) = store.sync(&dir, prefix).await?;
        println!("{prefix}: {uploaded} uploaded, {unchanged} already in bucket {}", s3.bucket);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn content_types() {
        assert_eq!(content_type("deck/a.MP3"), "audio/mpeg");
        assert_eq!(content_type("deck/nade_x.webp"), "image/webp");
        assert_eq!(content_type("bank/transcripts/t.pdf"), "application/pdf");
        assert_eq!(content_type("x"), "application/octet-stream");
    }

    #[test]
    fn lists_files_relative() {
        let dir = std::env::temp_dir().join(format!("astra-media-test-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("audio")).unwrap();
        std::fs::write(dir.join("audio/a.mp3"), b"123").unwrap();
        std::fs::write(dir.join("import-report.json"), b"{}").unwrap();
        let f = files(&dir).unwrap();
        assert_eq!(f.iter().map(|(r, _, s)| (r.as_str(), *s)).collect::<Vec<_>>(), [("audio/a.mp3", 3)]);
        std::fs::remove_dir_all(dir).unwrap();
    }
}

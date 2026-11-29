//! `astra-import lyraphi [--export DIR] [--assets DIR]`
//!
//! Imports the LyraPhi question bank into the AstraRust database and copies
//! its audio/images/transcripts to `<data dir>/bank/`. Safe to re-run: the
//! previous LyraPhi import is replaced in one transaction. Writes a quality
//! report to `<data dir>/bank/import-report.json`.
//!
//! `astra-import philia [--dir DIR] [FILE.apkg …]`
//!
//! Imports the Philia Space Anki decks (Kotoba, Bunpou) as study cards and
//! copies the media they use to `<data dir>/deck/`. Without files, reads the
//! usual exports in DIR (default `$ASTRA_PHILIA_DIR` or `~/Immersion/Anki`).
//! Safe to re-run after exporting the decks again.
//!
//! `astra-import media-sync [deck|bank]`
//!
//! Uploads `<data dir>/deck` and `<data dir>/bank` to the S3 bucket
//! (`ASTRA_S3_*`), skipping files already there. The imports above also sync
//! the folder they wrote to when S3 is configured.
//!
//! `astra-import db-backup | db-backups | db-restore`: database snapshots in
//! the bucket under `backups/` (see `backup.rs`).
//!
//! `astra-import admin-hash`: asks for the superadmin password (twice, not
//! shown) and prints the `ASTRA_SUPERADMIN_PASSWORD_HASH` line for `.env`.
//! With piped input it reads one line instead (for scripts and tests).

use std::path::PathBuf;

use anyhow::{bail, Context};
use astra_core::config::Config;

mod backup;
mod cards;
mod lyraphi;
mod media;
mod philia;
mod sqldump;

const DEFAULT_EXPORT: &str = "../Philia-Space/tools/migrate-ayumu/output";
const DEFAULT_ASSETS: &str = "../LyraPhi/public/assets";

fn usage() -> ! {
    eprintln!("usage: astra-import lyraphi [--export DIR] [--assets DIR]");
    eprintln!("       astra-import philia [--dir DIR] [--no-media] [FILE.apkg …]");
    eprintln!("       astra-import media-sync [deck|bank]");
    eprintln!("       astra-import db-backup [--keep-days N] | db-backups | db-restore KEY [--out PATH]");
    eprintln!("       astra-import admin-hash");
    eprintln!("  --export  folder with mondaiPhi_*.sql (default {DEFAULT_EXPORT})");
    eprintln!("  --assets  LyraPhi public/assets folder (default {DEFAULT_ASSETS})");
    std::process::exit(2);
}

/// Shortest accepted superadmin password.
const MIN_PASSWORD: usize = 12;

fn admin_hash() -> anyhow::Result<()> {
    use std::io::{BufRead, IsTerminal};
    let password = if std::io::stdin().is_terminal() {
        let first = rpassword::prompt_password("Superadmin password: ")?;
        let again = rpassword::prompt_password("Again: ")?;
        anyhow::ensure!(first == again, "the passwords do not match");
        first
    } else {
        let mut line = String::new();
        std::io::stdin().lock().read_line(&mut line)?;
        line.trim_end_matches(['\r', '\n']).to_owned()
    };
    anyhow::ensure!(password.chars().count() >= MIN_PASSWORD, "use at least {MIN_PASSWORD} characters");
    let hash = astra_core::password::hash(&password)?;
    // Single quotes: the hash contains `$`, which .env would otherwise expand.
    println!("ASTRA_SUPERADMIN_PASSWORD_HASH='{hash}'");
    Ok(())
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    dotenvy::dotenv().ok();
    let mut args = std::env::args().skip(1);
    match args.next().as_deref() {
        Some("admin-hash") => return admin_hash(),
        Some("lyraphi") => {}
        Some("philia") => return import_philia(args.collect()).await,
        Some("db-backup") => {
            let config = Config::from_env()?;
            let keep_days = match (args.next().as_deref(), args.next()) {
                (None, _) => 14,
                (Some("--keep-days"), Some(n)) => n.parse().unwrap_or_else(|_| usage()),
                _ => usage(),
            };
            return backup::backup(&config, keep_days).await;
        }
        Some("db-backups") => return backup::list(&Config::from_env()?).await,
        Some("db-restore") => {
            let config = Config::from_env()?;
            let key = args.next().unwrap_or_else(|| usage());
            let out = match (args.next().as_deref(), args.next()) {
                (None, _) => None,
                (Some("--out"), Some(p)) => Some(PathBuf::from(p)),
                _ => usage(),
            };
            return backup::restore(&config, &key, out.as_deref()).await;
        }
        Some("media-sync") => {
            let config = Config::from_env()?;
            let s3 = config.s3.as_ref().context("set ASTRA_S3_BUCKET, ASTRA_S3_REGION, ASTRA_S3_ACCESS_KEY_ID and ASTRA_S3_SECRET_ACCESS_KEY in .env")?;
            let only = args.next();
            if only.as_deref().is_some_and(|o| o != "deck" && o != "bank") {
                usage();
            }
            return media::sync_all(s3, &config.data_dir, only.as_deref()).await;
        }
        _ => usage(),
    }
    let (mut export, mut assets) = (PathBuf::from(DEFAULT_EXPORT), PathBuf::from(DEFAULT_ASSETS));
    while let Some(flag) = args.next() {
        let value = args.next().unwrap_or_else(|| usage());
        match flag.as_str() {
            "--export" => export = value.into(),
            "--assets" => assets = value.into(),
            _ => usage(),
        }
    }
    if !export.join("mondaiPhi_questions.sql").is_file() {
        bail!("no mondaiPhi_questions.sql in {}", export.display());
    }
    if !assets.is_dir() {
        bail!("no assets folder at {}", assets.display());
    }

    let config = Config::from_env()?;
    let imported = lyraphi::load(&export, &assets)?;
    println!(
        "parsed {} questions, {} passages, {} files ({} title-card images left out)",
        imported.questions.len(),
        imported.passages.len(),
        imported.files.len(),
        imported.dropped_cards
    );

    let bank_dir = config.data_dir.join("bank");
    let (copied, skipped) = lyraphi::copy_files(&imported.files, &assets, &bank_dir)?;
    println!("assets: {copied} copied, {skipped} already present in {}", bank_dir.display());

    let db = astra_db::connect(&config.database_url).await?;
    astra_db::bank::replace_source(&db, lyraphi::SOURCE, &imported.passages, &imported.questions).await?;

    if let Some(s3) = &config.s3 {
        media::sync_all(s3, &config.data_dir, Some("bank")).await?;
    }

    let report = lyraphi::report(&imported);
    let report_path = bank_dir.join("import-report.json");
    std::fs::write(&report_path, serde_json::to_string_pretty(&report)?).with_context(|| format!("writing {}", report_path.display()))?;

    println!("\nquestions by level and kind:");
    for (level, kinds) in report["by_level_and_kind"].as_object().into_iter().flatten() {
        println!("  {level}: {kinds}");
    }
    println!("\nissues (details in {}):", report_path.display());
    for (issue, v) in report["issues"].as_object().into_iter().flatten() {
        println!("  {issue}: {}", v["count"]);
    }
    Ok(())
}

async fn import_philia(args: Vec<String>) -> anyhow::Result<()> {
    let mut dir = std::env::var("ASTRA_PHILIA_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from(std::env::var("HOME").unwrap_or_default()).join("Immersion/Anki"));
    let mut files = Vec::new();
    let mut with_media = true;
    let mut it = args.into_iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--dir" => dir = it.next().unwrap_or_else(|| usage()).into(),
            "--no-media" => with_media = false,
            f if f.ends_with(".apkg") => files.push(PathBuf::from(f)),
            _ => usage(),
        }
    }
    if files.is_empty() {
        files = philia::DEFAULT_FILES.iter().map(|f| dir.join(f)).filter(|p| p.is_file()).collect();
        anyhow::ensure!(!files.is_empty(), "no Philia Space .apkg exports in {}", dir.display());
    }

    let config = Config::from_env()?;
    let db = astra_db::connect(&config.database_url).await?;
    let media_dir = config.data_dir.join("deck");
    let scratch = std::env::temp_dir().join(format!("astra-import-{}", std::process::id()));
    std::fs::create_dir_all(&scratch)?;
    for file in &files {
        let name = file.file_name().and_then(|n| n.to_str()).unwrap_or_default().to_owned();
        let imported = philia::load(file, &scratch).await?;
        let (copied, present) = if with_media { philia::copy_media(file, &imported.media, &media_dir)? } else { (0, 0) };
        astra_db::deck::replace_source(&db, &name, &imported.notes).await?;
        let mut per: std::collections::BTreeMap<(String, String), (usize, std::collections::BTreeSet<String>)> = Default::default();
        for n in &imported.notes {
            let e = per.entry((n.deck.clone(), n.level.clone())).or_default();
            e.0 += 1;
            e.1.insert(n.lesson_key.clone());
        }
        println!("{name}");
        for ((deck, level), (cards, lessons)) in &per {
            println!("  {deck} {level}: {cards} cards in {} lessons", lessons.len());
        }
        println!("  media: {copied} copied, {present} already in {}", media_dir.display());
        if !imported.skipped_types.is_empty() {
            println!("  skipped note types: {:?}", imported.skipped_types);
        }
    }
    let _ = std::fs::remove_dir_all(&scratch);
    if with_media {
        if let Some(s3) = &config.s3 {
            media::sync_all(s3, &config.data_dir, Some("deck")).await?;
        }
    }
    Ok(())
}

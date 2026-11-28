//! `astra-import lyraphi [--export DIR] [--assets DIR]`
//!
//! Imports the LyraPhi question bank into the AstraRust database and copies
//! its audio/images/transcripts to `<data dir>/bank/`. Safe to re-run: the
//! previous LyraPhi import is replaced in one transaction. Writes a quality
//! report to `<data dir>/bank/import-report.json`.

use std::path::PathBuf;

use anyhow::{bail, Context};
use astra_core::config::Config;

mod cards;
mod lyraphi;
mod sqldump;

const DEFAULT_EXPORT: &str = "../Philia-Space/tools/migrate-ayumu/output";
const DEFAULT_ASSETS: &str = "../LyraPhi/public/assets";

fn usage() -> ! {
    eprintln!("usage: astra-import lyraphi [--export DIR] [--assets DIR]");
    eprintln!("  --export  folder with mondaiPhi_*.sql (default {DEFAULT_EXPORT})");
    eprintln!("  --assets  LyraPhi public/assets folder (default {DEFAULT_ASSETS})");
    std::process::exit(2);
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    dotenvy::dotenv().ok();
    let mut args = std::env::args().skip(1);
    if args.next().as_deref() != Some("lyraphi") {
        usage();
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

//! The reader's own page furniture, taken from one of its paper pages at
//! startup, so AstraRust pages shaped like a paper (JLPT mode) get exactly the
//! reader's stylesheets, settings panel (theme, text size, zoom, spacing,
//! answer marking, ...) and `app.js`. Nothing in the reader is modified; when
//! it is rebuilt with new asset hashes, a restart picks them up.

use std::path::Path;

use anyhow::Context;
use astra_core::reader::ReaderIndex;
use regex::Regex;

#[derive(Debug, Default)]
pub struct ReaderChrome {
    /// `<link rel="stylesheet">` (and `<noscript>`) tags of the reader's head.
    pub styles: String,
    /// `<details id="settings">…</details>`.
    pub settings: String,
    /// `theme-data.js` and `app.js` script tags.
    pub scripts: String,
    /// Typography variables of a modern paper (`style` of its `.paper`).
    pub paper_style: String,
    /// Settings panel of the catalog pages (theme, timer, browser; no paper settings).
    pub catalog_settings: String,
}

/// Reader-relative asset links (`../assets/x`) become absolute (`/assets/x`).
fn absolute(html: &str) -> String {
    html.replace("\"../", "\"/")
}

/// The complete `<details …id="settings"…>` element, nested `<details>` included.
fn settings_element(html: &str) -> Option<&str> {
    let start = Regex::new(r#"<details[^>]*\bid="settings""#).ok()?.find(html)?.start();
    let tags = Regex::new(r"<details\b|</details>").ok()?;
    let mut depth = 0;
    for m in tags.find_iter(&html[start..]) {
        depth += if m.as_str() == "<details" { 1 } else { -1 };
        if depth == 0 {
            return Some(&html[start..start + m.end()]);
        }
    }
    None
}

impl ReaderChrome {
    pub fn parse(html: &str) -> anyhow::Result<Self> {
        let head = &html[..html.find("<body").context("no <body>")?];
        let links = Regex::new(r#"<link[^>]*rel="stylesheet"[^>]*>|<noscript>\s*<link[^>]*>\s*</noscript>"#)?;
        let styles: String = links.find_iter(head).map(|m| absolute(m.as_str())).collect();
        let settings = absolute(settings_element(html).context("no settings panel")?);
        let script = Regex::new(r#"<script[^>]*src="[^"]*/(?:theme-data|app)\.js[^"]*"[^>]*></script>"#)?;
        let scripts: String = script.find_iter(html).map(|m| absolute(m.as_str())).collect();
        anyhow::ensure!(scripts.contains("app.js"), "no app.js");
        let paper_style = Regex::new(r#"<div class="paper[ "][^>]*style="([^"]*)""#)?
            .captures(html)
            .map(|c| c[1].to_owned())
            .unwrap_or_default();
        Ok(Self { styles, settings, scripts, paper_style, ..Self::default() })
    }

    /// Adds the catalog's settings panel (`index.html`).
    pub fn with_catalog(mut self, index_html: &str) -> anyhow::Result<Self> {
        self.catalog_settings = absolute(settings_element(index_html).context("no settings panel in index.html")?);
        Ok(self)
    }

    /// From the most recent paper that has a full settings panel.
    pub fn load(site_dir: &Path, reader: &ReaderIndex) -> anyhow::Result<Self> {
        let mut last_error = None;
        for unit in reader.units().iter().filter(|u| u.kind == "calendar" && !u.partial).chain(reader.units()) {
            let path = site_dir.join("papers").join(format!("{}.html", unit.unit));
            let Ok(html) = std::fs::read_to_string(&path) else { continue };
            match Self::parse(&html) {
                Ok(chrome) if chrome.settings.contains("data-settings=\"reading\"") => {
                    let index = site_dir.join("index.html");
                    let index = std::fs::read_to_string(&index).with_context(|| format!("reading {}", index.display()))?;
                    return chrome.with_catalog(&index);
                }
                Ok(_) => {}
                Err(e) => last_error = Some(e.context(path.display().to_string())),
            }
        }
        Err(last_error.unwrap_or_else(|| anyhow::anyhow!("no reader paper with a settings panel in {}", site_dir.display())))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn takes_the_reader_furniture() {
        let html = r#"<html><head><link href="../assets/site.css?v=1" rel="stylesheet"/><noscript><link rel="stylesheet" href="../assets/t.css"></noscript></head>
<body><details id="settings" class="settings"><summary>s</summary><details><summary>x</summary></details><a href="../index.html">i</a></details>
<div class="paper editorial" lang="ja" style="--body-pt:12.8"></div>
<script defer="" id="theme-data" src="../assets/theme-data.js?v=2"></script><script defer="" src="../assets/app.js?v=3"></script></body></html>"#;
        let c = ReaderChrome::parse(html).unwrap();
        assert!(c.styles.contains(r#"href="/assets/site.css?v=1""#) && c.styles.contains("<noscript>"));
        assert!(c.settings.ends_with("</details></details>") || c.settings.ends_with("</a></details>"));
        assert!(c.settings.contains(r#"href="/index.html""#));
        assert_eq!(c.scripts.matches("<script").count(), 2);
        assert!(c.scripts.contains(r#"src="/assets/app.js?v=3""#));
        assert_eq!(c.paper_style, "--body-pt:12.8");

        let index = r#"<header class="topbar"><details class="settings" id="settings"><summary>s</summary></details></header>"#;
        let c = c.with_catalog(index).unwrap();
        assert!(c.catalog_settings.starts_with(r#"<details class="settings" id="settings">"#));
    }
}

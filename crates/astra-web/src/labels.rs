//! Localized names for levels, papers and question domains.

use astra_core::reader::ReaderUnit;

use crate::i18n::{tr, tr_with};

/// `N4` -> `N4`; `old-2` -> "Level lama 2" / "Old level 2".
pub fn level(level: &str) -> String {
    match level.strip_prefix("old-") {
        Some(n) => tr_with("level.old", &[("n", n)]),
        None => level.to_owned(),
    }
}

/// "Juli 2010", "Workbook 2018", "Sample resmi 2009", "Set 2011/2012", ...
pub fn unit_title(u: &ReaderUnit) -> String {
    let mut parts = u.unit.split('_').skip(1);
    let base = match (parts.next(), u.year, u.month) {
        (Some("set"), _, _) => {
            let a = parts.next().unwrap_or_default();
            let b = parts.next().unwrap_or_default();
            tr_with("paper.set", &[("a", a), ("b", b)])
        }
        (Some("workbook"), Some(y), _) => tr_with("paper.workbook", &[("year", &y.to_string())]),
        (Some("sample"), Some(y), _) => tr_with("paper.sample", &[("year", &y.to_string())]),
        (_, Some(y), Some(m)) if (1..=12).contains(&m) => format!("{} {y}", tr(MONTHS[usize::from(m) - 1])),
        (_, Some(y), None) => y.to_string(),
        _ => u.unit.clone(),
    };
    if u.partial {
        format!("{base} · {}", tr("paper.partial"))
    } else {
        base
    }
}

const MONTHS: [&str; 12] = [
    "month.01", "month.02", "month.03", "month.04", "month.05", "month.06",
    "month.07", "month.08", "month.09", "month.10", "month.11", "month.12",
];

/// `vocab` / `grammar` / `reading`.
pub fn domain(domain: &str) -> String {
    match domain {
        "vocab" => tr("domain.vocab"),
        "grammar" => tr("domain.grammar"),
        "reading" => tr("domain.reading"),
        other => other.to_owned(),
    }
}

/// Unix milliseconds -> `YYYY-MM-DD` (UTC).
pub fn date(ms: i64) -> String {
    // Howard Hinnant's days-from-civil, inverted.
    let days = ms.div_euclid(86_400_000);
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates() {
        assert_eq!(date(0), "1970-01-01");
        assert_eq!(date(1_795_856_007_000), "2026-11-28");
        assert_eq!(date(951_782_400_000), "2000-02-29");
    }
}

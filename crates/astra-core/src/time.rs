//! Calendar helpers in Indonesian western time (WIB, UTC+7), the community's
//! clock: days for the weekly leaderboard, readable timestamps.

/// WIB offset from UTC, in seconds.
pub const WIB: i64 = 7 * 3600;

/// (year, month, day) for days since 1970-01-01 (Howard Hinnant's civil-from-days).
pub fn civil(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + i64::from(m <= 2), m, d)
}

fn day_string(days: i64) -> String {
    let (y, m, d) = civil(days);
    format!("{y:04}-{m:02}-{d:02}")
}

/// `YYYY-MM-DD` of unix seconds, in WIB.
pub fn wib_day(secs: i64) -> String {
    day_string((secs + WIB).div_euclid(86_400))
}

/// `YYYY-MM-DD` of the Monday that starts the WIB week of unix seconds.
pub fn wib_week_start(secs: i64) -> String {
    let days = (secs + WIB).div_euclid(86_400);
    // 1970-01-01 was a Thursday: Monday = 0.
    let weekday = (days + 3).rem_euclid(7);
    day_string(days - weekday)
}

/// `YYYY-MM-DD HH:MM` of unix seconds, in WIB.
pub fn wib_datetime(secs: i64) -> String {
    let local = secs + WIB;
    let rem = local.rem_euclid(86_400);
    format!("{} {:02}:{:02}", day_string(local.div_euclid(86_400)), rem / 3600, rem % 3600 / 60)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wib_days_and_weeks() {
        // 2026-11-29 02:59:29 UTC = 09:59 WIB, a Sunday.
        let t = 1_795_921_169;
        assert_eq!(wib_datetime(t), "2026-11-29 09:59");
        assert_eq!(wib_day(t), "2026-11-29");
        assert_eq!(wib_week_start(t), "2026-11-23");
        // 2026-11-29 17:30 UTC is already Monday 00:30 WIB.
        let monday = 1_795_973_400;
        assert_eq!(wib_day(monday), "2026-11-30");
        assert_eq!(wib_week_start(monday), "2026-11-30");
        assert_eq!(wib_day(0), "1970-01-01");
    }
}

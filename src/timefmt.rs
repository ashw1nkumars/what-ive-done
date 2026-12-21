/// UTC date and time, `2026-12-22 15:04:05`.
pub fn datetime(ms: i64) -> String {
    let (y, m, d) = civil(ms.div_euclid(86_400_000));
    format!(
        "{y:04}-{m:02}-{d:02} {}",
        clock(ms).split('.').next().unwrap()
    )
}

/// UTC time of day with milliseconds, `15:04:05.123`.
pub fn clock(ms: i64) -> String {
    let day_ms = ms.rem_euclid(86_400_000);
    let (h, m, s, milli) = (
        day_ms / 3_600_000,
        day_ms / 60_000 % 60,
        day_ms / 1000 % 60,
        day_ms % 1000,
    );
    format!("{h:02}:{m:02}:{s:02}.{milli:03}")
}

/// Short human duration: `87ms`, `4.2s`, `3m05s`.
pub fn duration(ms: i64) -> String {
    match ms {
        ..=999 => format!("{ms}ms"),
        1000..=59_999 => format!("{:.1}s", ms as f64 / 1000.0),
        _ => format!("{}m{:02}s", ms / 60_000, ms / 1000 % 60),
    }
}

/// Days since 1970-01-01 to a (year, month, day) in the proleptic Gregorian calendar.
fn civil(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + i64::from(m <= 2), m, d)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_known_instants() {
        assert_eq!(datetime(0), "1970-01-01 00:00:00");
        assert_eq!(datetime(951_782_400_000), "2000-02-29 00:00:00");
        assert_eq!(datetime(1_798_000_000_123), "2026-12-23 04:26:40");
        assert_eq!(clock(1_798_000_000_123), "04:26:40.123");
    }

    #[test]
    fn formats_durations() {
        assert_eq!(duration(87), "87ms");
        assert_eq!(duration(4_187), "4.2s");
        assert_eq!(duration(185_000), "3m05s");
    }
}

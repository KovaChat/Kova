use gpui::SharedString;
use jiff::{Timestamp, tz::TimeZone};

const TIME_FORMAT_24: &str = "%H:%M";
const TIME_FORMAT_12: &str = "%-I:%M %p";
const DATE_FORMAT: &str = "%-d %B %Y";
const MINUTE_MS: u64 = 60_000;
const HOUR_MS: u64 = 60 * MINUTE_MS;
const DAY_MS: u64 = 24 * HOUR_MS;

pub fn local_time(zone: &str, now: Timestamp, clock_24h: bool) -> Option<SharedString> {
    let zone = TimeZone::get(zone).ok()?;
    let format = if clock_24h {
        TIME_FORMAT_24
    } else {
        TIME_FORMAT_12
    };
    Some(
        now.to_zoned_datetime(zone)
            .strftime(format)
            .to_string()
            .into(),
    )
}

pub fn is_valid_zone(zone: &str) -> bool {
    TimeZone::get(zone.trim()).is_ok()
}

pub fn system_zone() -> Option<String> {
    TimeZone::system().iana_name().map(str::to_owned)
}

pub fn date(timestamp_ms: u64, zone: &TimeZone) -> Option<SharedString> {
    let timestamp = Timestamp::from_millisecond(i64::try_from(timestamp_ms).ok()?).ok()?;
    Some(
        timestamp
            .to_zoned_datetime(zone.clone())
            .strftime(DATE_FORMAT)
            .to_string()
            .into(),
    )
}

pub fn ago(then_ms: u64, now: Timestamp) -> String {
    let now_ms = u64::try_from(now.as_millisecond()).unwrap_or_default();
    let elapsed = now_ms.saturating_sub(then_ms);
    let (count, unit) = if elapsed < MINUTE_MS {
        return "just now".into();
    } else if elapsed < HOUR_MS {
        (elapsed / MINUTE_MS, "minute")
    } else if elapsed < DAY_MS {
        (elapsed / HOUR_MS, "hour")
    } else {
        (elapsed / DAY_MS, "day")
    };
    let plural = if count == 1 { "" } else { "s" };
    format!("{count} {unit}{plural} ago")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(ms: i64) -> Timestamp {
        Timestamp::from_millisecond(ms).unwrap()
    }

    #[test]
    fn local_time_follows_the_zone_and_clock_setting() {
        let noon_utc = at(1_765_281_600_000);
        assert_eq!(
            local_time("Europe/Rome", noon_utc, true).as_deref(),
            Some("13:00")
        );
        assert_eq!(
            local_time("America/New_York", noon_utc, false).as_deref(),
            Some("7:00 AM")
        );
        assert_eq!(local_time("Mars/Olympus", noon_utc, true), None);
        assert!(is_valid_zone(" UTC "));
    }

    #[test]
    fn elapsed_time_reads_naturally() {
        let now = at(10 * DAY_MS as i64);
        let now_ms = 10 * DAY_MS;
        assert_eq!(ago(now_ms - 1_000, now), "just now");
        assert_eq!(ago(now_ms - MINUTE_MS, now), "1 minute ago");
        assert_eq!(ago(now_ms - 3 * HOUR_MS, now), "3 hours ago");
        assert_eq!(ago(now_ms - 2 * DAY_MS, now), "2 days ago");
        assert_eq!(ago(now_ms + MINUTE_MS, now), "just now");
    }

    #[test]
    fn dates_use_the_given_zone() {
        assert_eq!(
            date(1_765_281_600_000, &TimeZone::UTC).as_deref(),
            Some("9 December 2025")
        );
    }
}

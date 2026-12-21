//! Small time helpers (RFC 3339 timestamps and unix seconds).

use chrono::{DateTime, SecondsFormat, Utc};

/// Current time as an RFC 3339 string in UTC.
pub fn now_rfc3339() -> String {
    Utc::now().to_rfc3339_opts(SecondsFormat::Secs, true)
}

/// Current unix time in seconds.
pub fn now_unix() -> i64 {
    Utc::now().timestamp()
}

/// Format unix seconds as RFC 3339.
pub fn unix_to_rfc3339(ts: i64) -> String {
    DateTime::from_timestamp(ts, 0)
        .map(|d| d.to_rfc3339_opts(SecondsFormat::Secs, true))
        .unwrap_or_else(now_rfc3339)
}

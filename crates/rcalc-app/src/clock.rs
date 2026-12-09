//! Wall-clock time as stored in the database: UTC milliseconds since the Unix epoch.

use std::time::{SystemTime, UNIX_EPOCH};

/// Current UTC time in milliseconds since the Unix epoch. Returns 0 if the system clock
/// is set before 1970, and saturates far in the future.
#[must_use]
pub fn now_ms() -> i64 {
    match SystemTime::now().duration_since(UNIX_EPOCH) {
        Ok(elapsed) => i64::try_from(elapsed.as_millis()).unwrap_or(i64::MAX),
        Err(error) => {
            tracing::warn!("system clock is before 1970: {error}");
            0
        }
    }
}

#[cfg(test)]
mod tests {
    use super::now_ms;

    #[test]
    fn is_after_2024_and_does_not_go_backwards() {
        let first = now_ms();
        assert!(
            first > 1_704_067_200_000,
            "expected a date after 2024-01-01, got {first}"
        );
        assert!(now_ms() >= first);
    }
}

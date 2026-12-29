//! Floating local wall-time clock adapter for host manual test clocks.

use std::sync::Arc;

use crate::domain::{Clock, LocalDate, LocalDateTime, LocalTime, SystemClock};

/// Returns a floating local clock derived from the host's manual clock when
/// running under deterministic tests, or the OS [`SystemClock`] otherwise.
pub(crate) fn workspace_clock() -> Arc<dyn Clock> {
    let clock = nsh_core::time::current();
    if clock.is_manual() {
        Arc::new(HostClock(clock))
    } else {
        Arc::new(SystemClock)
    }
}

/// A manual host's wall time represents floating local time, independent of the test machine's zone.
struct HostClock(nsh_core::time::Clock);

impl Clock for HostClock {
    fn now(&self) -> LocalDateTime {
        let seconds = self.0.unix_ms().div_euclid(1_000.0) as i64;
        let now = time::OffsetDateTime::from_unix_timestamp(seconds).expect("valid host wall time");
        LocalDateTime::new(
            LocalDate::new(now.year(), now.month() as u8, now.day()),
            LocalTime::new(now.hour(), now.minute()),
        )
    }
}

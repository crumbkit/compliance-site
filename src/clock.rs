//! The one place where compliance-site reads the clock (BASE-5).
//!
//! clippy.toml refuses every read of the clock outside this module. Code
//! that needs the time takes it from these functions, and a caller that is
//! tested with a fixed time, such as `build --built-at`, takes the time as a
//! value instead.

use std::time::{Duration, Instant};

/// Returns the current time, which `build` and `fetch` write into their
/// documents.
#[expect(
    clippy::disallowed_methods,
    reason = "BASE-5: src/clock.rs is the one module that reads the wall clock"
)]
pub(crate) fn now() -> jiff::Timestamp {
    jiff::Timestamp::now()
}

/// Returns the instant `after` from now, the deadline of a child process
/// that src/spawn.rs starts.
#[expect(
    clippy::disallowed_methods,
    reason = "BASE-5: src/clock.rs is the one module that reads the monotonic clock"
)]
pub(crate) fn deadline(after: Duration) -> Instant {
    Instant::now() + after
}

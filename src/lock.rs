//! The one place where compliance-site takes, and takes the data out of, a
//! lock (BASE-50).

use std::sync::{LockResult, Mutex, MutexGuard, PoisonError};

/// Locks `mutex`, and takes the data of a lock that a panicking thread
/// poisoned.
///
/// compliance-site's one lock guards the results of the Board queries that
/// run at once. Every change to it is one replacement of a slot, so a panic
/// cannot leave the data half-changed.
#[expect(
    clippy::disallowed_methods,
    reason = "BASE-50: src/lock.rs is the one module that takes a lock"
)]
pub(crate) fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    recover(mutex.lock())
}

/// Takes the data out of `mutex`, which no thread holds any longer, and
/// takes the data of a lock that a panicking thread poisoned.
///
/// `at_most` in src/spawn.rs keeps one result for each item in this lock,
/// and each of its threads replaces one result in one step, so a panic
/// cannot leave a result half-written.
#[expect(
    clippy::disallowed_methods,
    reason = "BASE-50: src/lock.rs is the one module that takes the data out of a lock"
)]
pub(crate) fn into_inner<T>(mutex: Mutex<T>) -> T {
    recover(mutex.into_inner())
}

/// Returns the data of a lock, poisoned or not. The comments of [`lock`]
/// and [`into_inner`] say why a panic cannot leave the data of
/// compliance-site's lock half-changed.
#[expect(
    clippy::disallowed_methods,
    reason = "BASE-50: src/lock.rs is the one module that recovers a poisoned lock"
)]
fn recover<T>(result: LockResult<T>) -> T {
    result.unwrap_or_else(PoisonError::into_inner)
}

//! The one place where compliance-site takes a lock (BASE-50).

use std::sync::{LockResult, Mutex, MutexGuard, PoisonError};

/// Locks `mutex`, and takes the data of a lock that a panicking thread
/// poisoned.
///
/// compliance-site's one lock guards the results of the Board queries that
/// run at once. Every change to it is one replacement of a slot, so a panic
/// cannot leave the data half-changed.
pub(crate) fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    recover(mutex.lock())
}

/// Returns the data of a lock, poisoned or not.
fn recover<T>(result: LockResult<T>) -> T {
    result.unwrap_or_else(PoisonError::into_inner)
}

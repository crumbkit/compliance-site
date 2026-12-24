//! A full Git commit id, which every part of flightdeck that reads one
//! checks through [`Commit::new`]: the `--rules-commit` flag, the commit a
//! fetched compliance report names, and the commit a workflow graph was read
//! at. A [`PinCommit`] is the commit of a pinned standard, which an adoption
//! map may write short.

use std::fmt;

/// A full commit id: 40 lowercase hex digits for SHA-1, or 64 for SHA-256.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Commit(String);

impl Commit {
    /// Returns the commit `text`, or `None` when it is not 40 or 64
    /// lowercase hex digits. Git prints commit ids in lowercase, so an
    /// uppercase digit is refused here, never lower-cased.
    #[must_use]
    pub fn new(text: &str) -> Option<Self> {
        (matches!(text.len(), 40 | 64)
            && text
                .bytes()
                .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte)))
        .then(|| Self(text.to_owned()))
    }

    /// Returns the commit id as text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Returns the commit id as owned text.
    #[must_use]
    pub fn into_string(self) -> String {
        self.0
    }
}

impl fmt::Display for Commit {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

/// The commit of a pinned standard as a report names it: 7 to 64 lowercase
/// hex digits, so a short commit stays short.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct PinCommit(String);

impl PinCommit {
    /// Returns the commit `text`, or `None` when it is not 7 to 64 lowercase
    /// hex digits.
    pub(crate) fn new(text: &str) -> Option<Self> {
        ((7..=64).contains(&text.len())
            && text
                .bytes()
                .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte)))
        .then(|| Self(text.to_owned()))
    }

    /// Whether `commit` is the commit that this one names, in full or by its
    /// first digits.
    pub(crate) fn names(&self, commit: &Commit) -> bool {
        commit.as_str().starts_with(&self.0)
    }
}

impl fmt::Display for PinCommit {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

#[cfg(test)]
mod tests;

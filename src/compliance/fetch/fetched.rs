//! What one fetch did: a row per repository, and the sources of pinned
//! standards that the config does not name.

use super::FetchRow;

/// What one fetch did.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Fetched {
    /// One row per repository, failed ones first and the rest in the config's
    /// order.
    pub rows: Vec<FetchRow>,
    /// Each source of a pinned standard that the config does not name, by
    /// name. The fetch asked GitHub nothing about them.
    pub unnamed_sources: Vec<String>,
}

impl Fetched {
    /// Returns the line that names each source that the config does not, or
    /// `None` when it names every one.
    #[must_use]
    pub fn note(&self) -> Option<String> {
        (!self.unnamed_sources.is_empty()).then(|| {
            format!(
                "note: the fetch asked GitHub nothing about these sources of pinned standards, because the config does not name them: {}. A compliance-site/config/v3 file names a source in [standards] sources.",
                self.unnamed_sources.join(", ")
            )
        })
    }
}

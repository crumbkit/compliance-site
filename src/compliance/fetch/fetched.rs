//! What one fetch did: a row per repository, and the sources of pinned
//! standards that the config does not name.

use std::fmt;

use crumbkit::Shown;
use crumbkit::schemars::{JsonSchema, Schema, SchemaGenerator};
use crumbkit::serde::{Serialize as _, Serializer};

use super::FetchRow;
use super::record::FetchedRun;

/// The number of a run that the fetch looked for on GitHub, or that there is
/// no such run. JSON holds the number or null. A text cell holds the number
/// or `none`: crumbkit's table leaves out a column whose cells are all null,
/// and the text would then not say that no run uploaded a report. The row of
/// a copied report or a failed fetch holds no `RunNumber`, and stays null.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RunNumber(Option<u64>);

impl RunNumber {
    /// The number of `run`, or that the fetch found none.
    pub(super) fn of(run: Option<&FetchedRun>) -> Self {
        Self(run.map(|run| run.run_number))
    }
}

impl fmt::Display for RunNumber {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.0 {
            Some(number) => write!(f, "{number}"),
            None => f.write_str("none"),
        }
    }
}

impl Shown for RunNumber {
    fn json<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.0.serialize(serializer)
    }

    fn schema(generator: &mut SchemaGenerator) -> Schema {
        u64::json_schema(generator)
    }
}

crumbkit::shown!(RunNumber);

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

//! The repositories that `compliance-site fetch` may ask GitHub about for a
//! pinned standard's newest version. A config names one with `[imposed] from`,
//! in every version of the config, or as an entry of `[standards] sources`,
//! which `compliance-site/config/v3` adds. A `[[repositories]]` entry names no
//! source.

use schemars::JsonSchema;
use serde::Deserialize;
use toml::Spanned;

use super::{Config, ConfigProblem, RepositoryName, line_of};

#[cfg(test)]
mod tests;

/// The sources of pinned standards, as a person writes them.
#[derive(Debug, Default, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(rename = "Standards")]
pub(super) struct StandardsFile {
    /// Each repository, `owner/repo`, whose releases and commits
    /// `compliance-site fetch` reads when a report pins a standard from it.
    /// It also reads `[imposed] from`, and asks GitHub about no other source.
    #[serde(default)]
    #[schemars(with = "Vec<String>")]
    sources: Vec<Spanned<String>>,
}

/// Reads the `[standards]` table of `text`, which `file` holds when the config
/// has one.
///
/// # Errors
///
/// Returns an invalid config at the entry's line when an entry is not
/// `owner/repo` or repeats another one in any case of its letters.
pub(super) fn read(
    text: &str,
    file: Option<StandardsFile>,
) -> Result<Vec<RepositoryName>, ConfigProblem> {
    let mut read: Vec<RepositoryName> = Vec::new();
    for spanned in file.unwrap_or_default().sources {
        let refused = |why: &str| {
            ConfigProblem::invalid(
                Some(line_of(text, spanned.span().start)),
                format!("[standards] sources names {:?}{why}", spanned.get_ref()),
            )
        };
        let source = RepositoryName::parse(spanned.get_ref())
            .ok_or_else(|| refused(", which is not a name of the form owner/repo"))?;
        if read.iter().any(|other| other.matches(spanned.get_ref())) {
            return Err(refused(" twice"));
        }
        read.push(source);
    }
    Ok(read)
}

impl Config {
    /// Whether the config names `source`, in any case of its letters, as the
    /// imposed set's repository or in `[standards] sources`.
    pub(crate) fn names_source(&self, source: &RepositoryName) -> bool {
        source.matches(&self.imposed.from)
            || self
                .standard_sources
                .iter()
                .any(|named| source.matches(&named.to_string()))
    }
}

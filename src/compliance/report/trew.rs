//! What trew's report holds and Board's `rules/report/v3` does not: the
//! results that a rule without a check gives, and the standards that the
//! repository adopts.
//!
//! trew 0.9 adds the list `standards`, the version and commit of each
//! standard the repository adopts. A report without the list says nothing of
//! them, and an empty list says that the repository adopts none.

use serde::Deserialize;

use super::{Report, RuleResult, RuleRow, RuleSource};
use crate::commit::PinCommit;
use crate::compliance::RepositoryName;

impl Report {
    /// Returns the imposed rule `id`, which the report holds also when no
    /// check is bound to it, or `None`.
    pub(crate) fn imposed_rule(&self, id: &str) -> Option<&RuleRow> {
        self.rules
            .iter()
            .find(|rule| rule.source == RuleSource::Imposed && rule.id == id)
    }
}

/// The version of one standard that a repository's adoption map names. One
/// standard has two entries when two of the repository's maps differ.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct PinnedStandard {
    /// The standard, such as `rust-standards`.
    pub(crate) standard: String,
    /// The repository that publishes the standard, `owner/repo`, or null.
    pub(crate) source: Option<String>,
    /// The version the map names, such as `0.1.0` or `draft`, or null.
    pub(crate) version: Option<String>,
    /// The commit the map or its index names, which may be short, or null.
    pub(crate) commit: Option<String>,
}

impl PinnedStandard {
    /// Returns the repository to ask GitHub about and the commit pinned in
    /// it, or `None` when the entry lacks one or names none that GitHub
    /// could hold.
    pub(crate) fn askable(&self) -> Option<(RepositoryName, PinCommit)> {
        let source = RepositoryName::parse(self.source.as_deref()?)?;
        let commit = PinCommit::new(self.commit.as_deref()?)?;
        Some((source, commit))
    }
}

/// Returns a `rules/report/v3` report with each result that only trew's
/// report writes read as unknown, and with no list of standards, because v3
/// has neither.
pub(super) fn without_trews_results(mut report: Report) -> Report {
    for rule in &mut report.rules {
        if matches!(
            rule.result,
            RuleResult::NotReported | RuleResult::OptedOut | RuleResult::NotApplicable
        ) {
            rule.result = RuleResult::Unknown;
        }
    }
    report.standards = None;
    report
}

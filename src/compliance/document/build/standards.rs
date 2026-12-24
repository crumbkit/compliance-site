//! The pinned standards of the document: each repository's pins from its
//! report, joined with what the last fetch learned of the newest versions.
//!
//! A pin is looked up in the record by its source, its version and its
//! commit. When the record is missing or cannot be read, or holds no answer
//! for a pin that GitHub could be asked about, the pin's `behind` is null and
//! the document has one warning for all of them. A pin that names no source
//! or no commit has a null `behind` and no warning, because no fetch can
//! answer it, and so has a pin whose version is no release of its source.

use std::collections::BTreeSet;

use super::super::super::fetch::standards::{PinRead, StandardSource};
use super::super::super::report::{PinnedStandard, Report};
use super::super::{BuildWarning, NEWEST_UNKNOWN, StandardPin, StandardVersion};
use super::StandardsRead;

/// The pinned standards as the document holds them.
pub(super) struct Standards {
    /// Each repository's pins, in the order of its columns; `None` for one
    /// whose report does not say or cannot be read.
    pub(super) pins: Vec<Option<Vec<StandardPin>>>,
    /// Each pinned standard with its newest version.
    pub(super) versions: Vec<StandardVersion>,
    /// The one warning, when a newest version is unknown that a fetch could
    /// give.
    pub(super) warning: Option<BuildWarning>,
}

impl Standards {
    /// Joins the pins of `reports`, the readable reports of the repositories
    /// `names`, with `record`.
    pub(super) fn of(
        names: &[String],
        reports: &[Option<&Report>],
        record: &StandardsRead,
    ) -> Self {
        let mut unanswered = BTreeSet::new();
        let mut asking = Vec::new();
        let mut versions = BTreeSet::new();
        let mut pins = Vec::with_capacity(reports.len());
        for (name, report) in names.iter().zip(reports) {
            let listed = report.and_then(|report| report.standards.as_ref());
            let mut waits = false;
            pins.push(listed.map(|listed| {
                let mut listed: Vec<&PinnedStandard> = listed.iter().collect();
                listed.sort();
                listed
                    .into_iter()
                    .map(|pinned| {
                        versions.insert((pinned.standard.clone(), pinned.source.clone()));
                        let answer = answer_of(record, pinned);
                        if let (None | Some(PinRead { code: Some(_), .. }), Some((source, _))) =
                            (answer, pinned.askable())
                        {
                            unanswered.insert(source.to_string());
                            waits = true;
                        }
                        StandardPin {
                            standard: pinned.standard.clone(),
                            source: pinned.source.clone(),
                            version: pinned.version.clone(),
                            commit: pinned.commit.clone(),
                            behind: answer.and_then(|pin| pin.behind),
                        }
                    })
                    .collect()
            }));
            if waits {
                asking.push(name.clone());
            }
        }
        Self {
            pins,
            versions: versions
                .into_iter()
                .map(|(standard, source)| StandardVersion {
                    newest: source
                        .as_deref()
                        .and_then(|source| source_in(record, source))
                        .and_then(|read| read.newest.clone()),
                    standard,
                    source,
                })
                .collect(),
            warning: (!unanswered.is_empty()).then(|| warning(&unanswered, asking, record)),
        }
    }
}

/// Returns what `record` holds of `source`, which GitHub reads in any case of
/// ASCII letters.
fn source_in<'a>(record: &'a StandardsRead, source: &str) -> Option<&'a StandardSource> {
    match record {
        StandardsRead::Read(record) => record
            .sources
            .iter()
            .find(|read| read.source.eq_ignore_ascii_case(source)),
        StandardsRead::Missing | StandardsRead::Invalid(_) => None,
    }
}

/// Returns what `record` holds of `pinned`, or `None` when it holds nothing
/// of the pin or no newest version of its source.
fn answer_of<'a>(record: &'a StandardsRead, pinned: &PinnedStandard) -> Option<&'a PinRead> {
    let read = source_in(record, pinned.source.as_deref()?)?;
    read.newest.as_ref()?;
    read.pins.iter().find(|pin| {
        pin.version == pinned.version && Some(pin.commit.as_str()) == pinned.commit.as_deref()
    })
}

/// Returns the warning that `record` does not say how the pins of `sources`
/// in the reports of `repositories` compare with the newest versions.
fn warning(
    sources: &BTreeSet<String>,
    repositories: Vec<String>,
    record: &StandardsRead,
) -> BuildWarning {
    let why = match record {
        StandardsRead::Missing => "the reports directory holds no standards.fetch.json".to_owned(),
        StandardsRead::Invalid(message) => format!("{message}, in standards.fetch.json"),
        StandardsRead::Read(_) => "the last fetch got no answer from GitHub for them".to_owned(),
    };
    let sources: Vec<&str> = sources.iter().map(String::as_str).collect();
    BuildWarning {
        code: NEWEST_UNKNOWN.to_owned(),
        rule: None,
        field: None,
        reports: repositories,
        message: format!(
            "compliance-site cannot tell whether the pinned versions of {} are the newest, because {why}; run compliance-site fetch again",
            sources.join(", ")
        ),
    }
}

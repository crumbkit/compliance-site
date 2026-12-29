//! The pinned standards of the document: each repository's pins from its
//! report, joined with what the last fetch learned of the newest versions.
//!
//! A pin is looked up in the record by its source, its version and its
//! commit. An entry of the record whose source the config does not name reads as
//! a missing one. When the record is missing or cannot be read, or does not say
//! how a pin with a source and a commit compares with the newest version, the
//! pin's `behind` is null and the document has one warning for all of them, which
//! is the same whatever the reason. A pin that names no source or no commit has a
//! null `behind` and no warning, because no fetch can compare it, and so has a
//! pin whose version is no release of its source.

use std::collections::BTreeSet;

use super::super::super::config::{Config, RepositoryName};
use super::super::super::fetch::standards::{NewestBy, StandardSource, StandardsRecord};
use super::super::super::report::{PinnedStandard, Report};
use super::super::{BuildWarning, NEWEST_UNKNOWN, StandardPin, StandardVersion};

/// The pinned standards as the document holds them.
pub(super) struct Standards {
    /// Each repository's pins, in the order of its columns; `None` for one
    /// whose report does not say or cannot be read.
    pub(super) pins: Vec<Option<Vec<StandardPin>>>,
    /// Each pinned standard with its newest version.
    pub(super) versions: Vec<StandardVersion>,
    /// The one warning, when it is not known how a pin with a source and a
    /// commit compares with the newest version.
    pub(super) warning: Option<BuildWarning>,
}

impl Standards {
    /// Joins the pins of `reports`, the readable reports of the repositories
    /// `names`, with the entries of `record` whose source `config` names.
    pub(super) fn of(
        config: &Config,
        names: &[String],
        reports: &[Option<&Report>],
        record: Option<&StandardsRecord>,
    ) -> Self {
        let read: Vec<&StandardSource> = record
            .iter()
            .flat_map(|record| &record.sources)
            .filter(|read| {
                RepositoryName::parse(&read.source).is_some_and(|name| config.names_source(&name))
            })
            .collect();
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
                        let answer = answer_of(&read, pinned);
                        if let (None, Some((source, _))) = (answer, pinned.askable()) {
                            unanswered.insert(source.to_string());
                            waits = true;
                        }
                        StandardPin {
                            standard: pinned.standard.clone(),
                            source: pinned.source.clone(),
                            version: pinned.version.clone(),
                            commit: pinned.commit.clone(),
                            behind: answer.flatten(),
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
                        .and_then(|source| source_in(&read, source))
                        .and_then(|read| read.newest.clone()),
                    standard,
                    source,
                })
                .collect(),
            warning: (!unanswered.is_empty()).then(|| warning(&unanswered, asking)),
        }
    }
}

/// Returns what the entries `read` hold of `source`, which GitHub reads in any
/// case of ASCII letters.
fn source_in<'a>(read: &[&'a StandardSource], source: &str) -> Option<&'a StandardSource> {
    read.iter()
        .find(|read| read.source.eq_ignore_ascii_case(source))
        .copied()
}

/// Returns how far `entries` say `pinned` is behind, where the inner
/// `None` means that its version is no release of its source, or `None` when no
/// entry compares the pin with a newest version. A source without
/// releases compares commits, so a pin of it with no count was not compared.
fn answer_of(entries: &[&StandardSource], pinned: &PinnedStandard) -> Option<Option<u64>> {
    let read = source_in(entries, pinned.source.as_deref()?)?;
    let newest = read.newest.as_ref()?;
    let pin = read.pins.iter().find(|pin| {
        pin.version == pinned.version && Some(pin.commit.as_str()) == pinned.commit.as_deref()
    })?;
    (pin.behind.is_some() || newest.by == NewestBy::Release).then_some(pin.behind)
}

/// Returns the warning that it is not known how the pins of `sources` in the
/// reports of `repositories` compare with the newest versions. It gives no
/// reason, so a document says the same of a source that the config does not
/// name and of one that GitHub refuses.
fn warning(sources: &BTreeSet<String>, repositories: Vec<String>) -> BuildWarning {
    let sources: Vec<&str> = sources.iter().map(String::as_str).collect();
    BuildWarning {
        code: NEWEST_UNKNOWN.to_owned(),
        rule: None,
        field: None,
        reports: repositories,
        message: format!(
            "compliance-site does not know whether the pinned versions of {} are the newest",
            sources.join(", ")
        ),
    }
}

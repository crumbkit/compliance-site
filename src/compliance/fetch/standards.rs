//! The `compliance-site/standards/v1` record that `compliance-site fetch`
//! writes as `<reports>/standards.fetch.json`, beside the owners'
//! directories: the newest version of each standard that a report pins, and
//! how far each pin is behind it. Each fetch replaces it, and the build reads
//! it, so the build itself asks GitHub nothing.
//!
//! [`asked`] reads the pins from the reports in place after the fetch. It asks
//! GitHub once about each source that the config names, as `[imposed] from` or
//! in `[standards] sources`, and sends no request about any other.
//! [`questions`] says how the newest version is found and what a pin is
//! compared with.
//!
//! A pin with no source or no commit asks GitHub nothing. When the newest
//! version of a source is not known, the record holds null in its place and
//! does not say why, and the fetch goes on and succeeds. The fetch itself
//! names each source that the config does not.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use crumbkit::Document;
use crumbkit::help::FileFormat;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::super::config::{Config, Repository};
use super::super::report::{self, Unread};
use super::{Failed, record, recover_and_sweep, write_file};
use crate::commit::PinCommit;
use crate::compliance::{ComplianceError, RepositoryName};
use crate::spawn::Program;

mod questions;

use self::questions::source_of;

/// The id that the record holds in `schema`.
pub(crate) const SCHEMA: &str = "compliance-site/standards/v1";

/// The record's name in the reports directory. An owner's name holds no dot,
/// so it is never an owner's directory.
pub(crate) const FILE: &str = "standards.fetch.json";

/// The record that `compliance-site fetch` writes in the reports directory,
/// which `compliance build` reads.
pub(crate) const COMPLIANCE_STANDARDS_RECORD: FileFormat = FileFormat::new(Document::<
    StandardsRecord,
>::new(
    "compliance-site",
    "standards",
    1,
    "The record standards.fetch.json that compliance-site fetch wrote beside the reports: the newest version of each standard that a report pins, and how many releases or commits each pin is behind it.",
));

/// What one fetch learned of the standards that the reports pin.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[schemars(title = "compliance-site/standards/v1")]
pub struct StandardsRecord {
    /// `compliance-site/standards/v1`.
    pub schema: String,
    /// When the fetch ran, in UTC.
    pub fetched_at: String,
    /// Each repository that publishes a pinned standard, by name; empty when
    /// no report pins one.
    pub sources: Vec<StandardSource>,
}

/// One repository that publishes a pinned standard.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct StandardSource {
    /// The repository, `owner/repo`.
    pub source: String,
    /// Its newest version; null when that is not known.
    pub newest: Option<NewestVersion>,
    /// Each version and commit that a report pins, once each.
    pub pins: Vec<PinRead>,
}

/// The newest version of a standard.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct NewestVersion {
    /// Whether `name` is a release or a commit.
    pub by: NewestBy,
    /// The release's version, such as `0.6.19` for the tag `v0.6.19`, or the
    /// full commit.
    pub name: String,
}

/// What a standard's versions are told by.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum NewestBy {
    /// Its published releases.
    Release,
    /// The commits on its branch main, because it has no full release.
    Commit,
}

/// One pinned version of a standard and how far it is behind the newest.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct PinRead {
    /// The version the report names; null when it names none.
    pub version: Option<String>,
    /// The commit the report names, as short as the report gives it.
    pub commit: String,
    /// How many releases, or commits to `profiles/`, came after the pin; null
    /// when that is not known, also for a pin whose version is no release of
    /// its source.
    pub behind: Option<u64>,
}

/// One pin of a source: its version, if the report names one, and its commit.
type Pin = (Option<String>, PinCommit);

/// The pins of each source by its name in lower case, because GitHub names
/// differ only in case for one repository.
type Pins = BTreeMap<String, (RepositoryName, BTreeSet<Pin>)>;

/// Asks GitHub about the pinned standards whose source `config` names, writes
/// the record into `reports`, and returns each source of a pin that `config`
/// does not name, by name. `gh` is as in [`asked`].
///
/// # Errors
///
/// Returns [`ComplianceError::StandardsUnwritable`] when the record cannot be
/// written.
pub(super) fn learned(
    reports: &Path,
    config: &Config,
    fetched_at: &str,
    gh: impl FnOnce() -> Option<Program>,
) -> Result<Vec<String>, ComplianceError> {
    let asked = asked(reports, config, fetched_at, gh);
    // A killed fetch may have left a temporary file of the record.
    recover_and_sweep(reports)
        .and_then(|()| write(reports, &asked.record))
        .map_err(|failed| ComplianceError::StandardsUnwritable {
            message: failed.message,
        })?;
    Ok(asked.unnamed)
}

/// What the fetch learned of the pinned standards.
struct Asked {
    /// The record to write.
    record: StandardsRecord,
    /// Each source of a pin that the config does not name, by name, about
    /// which GitHub was asked nothing.
    unnamed: Vec<String>,
}

/// Returns what GitHub says of each standard that the reports in `reports` of
/// `config`'s repositories pin, for the sources that `config` names. `gh`
/// starts the program, and is called only when one of those is pinned.
fn asked(
    reports: &Path,
    config: &Config,
    fetched_at: &str,
    gh: impl FnOnce() -> Option<Program>,
) -> Asked {
    let pins = pins_of(reports, &config.repositories);
    let unnamed: Vec<String> = pins
        .values()
        .filter(|(source, _)| !config.names_source(source))
        .map(|(source, _)| source.to_string())
        .collect();
    let gh = if unnamed.len() == pins.len() {
        None
    } else {
        gh()
    };
    let sources = pins
        .values()
        .map(|(source, pins)| {
            gh.as_ref()
                .filter(|_| config.names_source(source))
                .and_then(|gh| source_of(gh, source, pins).ok())
                .unwrap_or_else(|| unknown(source, pins))
        })
        .collect();
    Asked {
        record: StandardsRecord {
            schema: SCHEMA.to_owned(),
            fetched_at: fetched_at.to_owned(),
            sources,
        },
        unnamed,
    }
}

/// Writes `record` into `reports` through a temporary file, over the one of
/// an earlier fetch.
fn write(reports: &Path, record: &StandardsRecord) -> Result<(), Failed> {
    // serde_json fails only on a map key that is not a string, and the
    // record's keys are all strings.
    let mut bytes = serde_json::to_vec_pretty(record).unwrap_or_default();
    bytes.push(b'\n');
    write_file(reports, &reports.join(FILE), &bytes)
}

/// Reads the record in `reports`, or `None` when no fetch wrote one.
///
/// # Errors
///
/// Returns [`Unread::Invalid`] when the file cannot be read, is larger than
/// the build reads, or is not a [`StandardsRecord`].
pub(crate) fn read(reports: &Path) -> Result<Option<StandardsRecord>, Unread> {
    let Some(bytes) = record::bytes_of(&reports.join(FILE), "the standards record")? else {
        return Ok(None);
    };
    let record: StandardsRecord = record::typed(&bytes, "the standards record")?;
    if record.schema == SCHEMA {
        Ok(Some(record))
    } else {
        Err(Unread::Invalid {
            field: Some("schema".to_owned()),
            message: format!(
                "the standards record's schema is {}, and compliance-site reads {SCHEMA}",
                record.schema
            ),
        })
    }
}

/// Returns the pins that GitHub can be asked about in each repository's
/// report. A report that is missing or cannot be read pins nothing; the build
/// says what is wrong with it.
fn pins_of(reports: &Path, repositories: &[Repository]) -> Pins {
    let mut pins = Pins::new();
    for repository in repositories {
        let path = reports
            .join(repository.name.owner())
            .join(format!("{}.json", repository.name.repo()));
        let Ok(report) = report::read(&path, &repository.name.to_string()) else {
            continue;
        };
        for pinned in report.standards.into_iter().flatten() {
            if let Some((source, commit)) = pinned.askable() {
                pins.entry(source.to_string().to_ascii_lowercase())
                    .or_insert_with(|| (source, BTreeSet::new()))
                    .1
                    .insert((pinned.version, commit));
            }
        }
    }
    pins
}

/// Returns `source` with its newest version unknown.
fn unknown(source: &RepositoryName, pins: &BTreeSet<Pin>) -> StandardSource {
    StandardSource {
        source: source.to_string(),
        newest: None,
        pins: pins
            .iter()
            .map(|(version, commit)| PinRead {
                version: version.clone(),
                commit: commit.to_string(),
                behind: None,
            })
            .collect(),
    }
}

#[cfg(test)]
mod tests;

//! The `compliance-site/standards/v1` record that `compliance-site fetch`
//! writes as `<reports>/standards.fetch.json`, beside the owners'
//! directories: the newest version of each standard that a report pins, and
//! how far each pin is behind it. Each fetch replaces it, and the build reads
//! it, so the build itself asks GitHub nothing.
//!
//! [`asked`] reads the pins from the reports in place after the fetch. It asks
//! GitHub once about each source that the config names, as `[imposed] from` or
//! in `[standards] sources`, and sends no request about any other:
//!
//! - A source with releases is judged by them. Its newest version is the full
//!   release that was published last. A pin is the release whose tag is the
//!   pin's version, with or without a leading `v`, and it is behind by the
//!   number of full releases published after it. A draft is never read. A
//!   prerelease is never the newest version and is not counted, because its
//!   publisher asks nobody to take it yet, but a pin may name one.
//! - A source with no full release is judged by its commits. Its newest
//!   version is the newest commit on main, and a pin is behind by the number
//!   of commits since it that touch `profiles/`, where a standard keeps its
//!   rules, leaving out merges. The pin's version name plays no part, so
//!   `draft` and `0.1.0` at one commit are the same pin.
//!
//! A pin with no source or no commit asks GitHub nothing. When the newest
//! version of a source is not known, the record holds null in its place and
//! does not say why, and the fetch goes on and succeeds. The fetch itself
//! names each source that the config does not.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use jiff::Timestamp;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::super::config::{Config, Repository};
use super::super::report::{self, Unread};
use super::{COMPARE_FAILED, Failed, GH_FAILED, ask, parsed, record, write_file};
use crate::commit::{Commit, PinCommit};
use crate::compliance::RepositoryName;
use crate::spawn::{GhQuery, Program};

/// The id that the record holds in `schema`.
pub(crate) const SCHEMA: &str = "compliance-site/standards/v1";

/// The record's name in the reports directory. An owner's name holds no dot,
/// so it is never an owner's directory.
pub(crate) const FILE: &str = "standards.fetch.json";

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

/// What the fetch learned of the pinned standards.
pub(super) struct Asked {
    /// The record to write.
    pub(super) record: StandardsRecord,
    /// Each source of a pin that the config does not name, by name, about
    /// which GitHub was asked nothing.
    pub(super) unnamed: Vec<String>,
}

/// Returns what GitHub says of each standard that the reports in `reports` of
/// `config`'s repositories pin, for the sources that `config` names. `gh`
/// starts the program, and is called only when one of those is pinned.
pub(super) fn asked(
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
pub(super) fn write(reports: &Path, record: &StandardsRecord) -> Result<(), Failed> {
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

/// One release as gh prints it.
#[derive(Deserialize)]
struct ReleaseJson {
    tag_name: String,
    published_at: Timestamp,
    prerelease: bool,
}

/// One page of GitHub's comparison of two commits.
#[derive(Deserialize)]
struct ComparedJson {
    status: String,
    total_commits: usize,
    commits: Vec<String>,
}

/// Asks GitHub for the newest version of `source` and compares `pins` with
/// it.
///
/// # Errors
///
/// Returns the failure when GitHub does not say what the newest version is.
fn source_of(
    gh: &Program,
    source: &RepositoryName,
    pins: &BTreeSet<Pin>,
) -> Result<StandardSource, Failed> {
    let releases: Vec<ReleaseJson> = lines(
        &ask(gh, &GhQuery::Releases { repository: source })?,
        "a list of releases",
    )?;
    let (newest, pins) = match releases
        .iter()
        .filter(|release| !release.prerelease)
        .max_by_key(|release| release.published_at)
    {
        Some(newest) => (
            NewestVersion {
                by: NewestBy::Release,
                name: version_of(&newest.tag_name).to_owned(),
            },
            pins.iter()
                .map(|(version, commit)| PinRead {
                    version: version.clone(),
                    commit: commit.to_string(),
                    behind: version
                        .as_deref()
                        .and_then(|version| releases_after(version, &releases)),
                })
                .collect(),
        ),
        None => {
            let head = ask(gh, &GhQuery::MainCommit { repository: source })?;
            let head = Commit::new(String::from_utf8_lossy(&head).trim())
                .ok_or_else(|| Failed::new(GH_FAILED, "gh printed no commit of main"))?;
            let pins = by_commits(gh, source, pins, &head);
            (
                NewestVersion {
                    by: NewestBy::Commit,
                    name: head.into_string(),
                },
                pins,
            )
        }
    };
    Ok(StandardSource {
        source: source.to_string(),
        newest: Some(newest),
        pins,
    })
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

/// Returns the version that `tag` names: the tag without the `v` that many
/// repositories start a version's tag with.
fn version_of(tag: &str) -> &str {
    tag.strip_prefix('v')
        .filter(|rest| rest.starts_with(|first: char| first.is_ascii_digit()))
        .unwrap_or(tag)
}

/// Returns how many full releases were published after the one that
/// `version` names, or `None` when it names none of `releases`.
fn releases_after(version: &str, releases: &[ReleaseJson]) -> Option<u64> {
    let pinned = releases
        .iter()
        .find(|release| version_of(&release.tag_name) == version_of(version))?;
    let after = releases
        .iter()
        .filter(|release| !release.prerelease && release.published_at > pinned.published_at)
        .count();
    u64::try_from(after).ok()
}

/// Compares `pins` with `head`, the newest commit of `source`. Pins of one
/// commit are compared once.
fn by_commits(
    gh: &Program,
    source: &RepositoryName,
    pins: &BTreeSet<Pin>,
    head: &Commit,
) -> Vec<PinRead> {
    // GitHub's list of the commits that touch profiles/ is the same for every
    // pin, so it is asked for once, by the first pin that is not the newest
    // commit.
    let mut touching: Option<Result<BTreeSet<String>, Failed>> = None;
    let mut counted: BTreeMap<&PinCommit, Option<u64>> = BTreeMap::new();
    for (_, commit) in pins {
        counted.entry(commit).or_insert_with(|| {
            if commit.names(head) {
                return Some(0);
            }
            let touching = touching
                .get_or_insert_with(|| profile_commits(gh, source, head))
                .as_ref()
                .ok()?;
            let after = commits_after(gh, source, commit, head).ok()?;
            u64::try_from(after.intersection(touching).count()).ok()
        });
    }
    pins.iter()
        .map(|(version, commit)| PinRead {
            version: version.clone(),
            commit: commit.to_string(),
            behind: counted.get(commit).copied().flatten(),
        })
        .collect()
}

/// Returns every commit up to `head` that touches `profiles/` and is no
/// merge.
fn profile_commits(
    gh: &Program,
    source: &RepositoryName,
    head: &Commit,
) -> Result<BTreeSet<String>, Failed> {
    let printed = ask(
        gh,
        &GhQuery::ProfileCommits {
            repository: source,
            head,
        },
    )?;
    Ok(String::from_utf8_lossy(&printed)
        .lines()
        .map(str::to_owned)
        .collect())
}

/// Returns every commit that `head` holds and `base` does not.
///
/// # Errors
///
/// Returns a failure when GitHub refuses, when `base` is not a commit that
/// `head` holds, so nothing says how far it is behind, and when the pages
/// hold another number of commits than GitHub counts.
fn commits_after(
    gh: &Program,
    source: &RepositoryName,
    base: &PinCommit,
    head: &Commit,
) -> Result<BTreeSet<String>, Failed> {
    let pages: Vec<ComparedJson> = lines(
        &ask(
            gh,
            &GhQuery::CommitsAfter {
                repository: source,
                base,
                head,
            },
        )?,
        "a comparison",
    )?;
    let total = pages.first().map(|page| page.total_commits);
    let on_main = pages
        .iter()
        .all(|page| matches!(page.status.as_str(), "ahead" | "identical"));
    let commits: BTreeSet<String> = pages.into_iter().flat_map(|page| page.commits).collect();
    if on_main && total == Some(commits.len()) {
        Ok(commits)
    } else {
        Err(Failed::new(
            COMPARE_FAILED,
            format!("{base} is not a commit of main, or a page of its comparison is missing"),
        ))
    }
}

/// Parses `printed`, one JSON value of `T` a line that holds `what`.
fn lines<T: for<'de> Deserialize<'de>>(printed: &[u8], what: &str) -> Result<Vec<T>, Failed> {
    printed
        .split(|byte| *byte == b'\n')
        .filter(|line| !line.trim_ascii().is_empty())
        .map(|line| parsed(line, what))
        .collect()
}

#[cfg(test)]
mod tests;

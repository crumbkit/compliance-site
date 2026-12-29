//! What the fetch asks GitHub about the source of a pinned standard, and how
//! far each pin is behind the answer:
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

use std::collections::{BTreeMap, BTreeSet};

use jiff::Timestamp;
use serde::Deserialize;

use super::super::{COMPARE_FAILED, Failed, GH_FAILED, ask, parsed};
use super::{NewestBy, NewestVersion, Pin, PinRead, StandardSource};
use crate::commit::{Commit, PinCommit};
use crate::compliance::RepositoryName;
use crate::spawn::{GhQuery, Program};

/// One release as gh prints it.
#[derive(Deserialize)]
pub(super) struct ReleaseJson {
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
pub(super) fn source_of(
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

/// Returns the version that `tag` names: the tag without the `v` that many
/// repositories start a version's tag with.
pub(super) fn version_of(tag: &str) -> &str {
    tag.strip_prefix('v')
        .filter(|rest| rest.starts_with(|first: char| first.is_ascii_digit()))
        .unwrap_or(tag)
}

/// Returns how many full releases were published after the one that
/// `version` names, or `None` when it names none of `releases`.
pub(super) fn releases_after(version: &str, releases: &[ReleaseJson]) -> Option<u64> {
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
pub(super) fn lines<T: for<'de> Deserialize<'de>>(
    printed: &[u8],
    what: &str,
) -> Result<Vec<T>, Failed> {
    printed
        .split(|byte| *byte == b'\n')
        .filter(|line| !line.trim_ascii().is_empty())
        .map(|line| parsed(line, what))
        .collect()
}

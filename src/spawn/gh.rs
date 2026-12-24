//! The operation that reads GitHub for `compliance-site fetch`: it
//! runs `gh api` to list a workflow's runs and a run's artifacts, to compare
//! two commits and to read a standard's releases and commits, and `gh run
//! download` to fetch one artifact. It states the five items of PROC-2:
//!
//! - Program: `gh` found on the `PATH` that flightdeck inherited. The person
//!   who installed gh is trusted to supply its bytes.
//! - Arguments: the fixed argument vector of each [`GhQuery`], with no
//!   shell. A query takes only typed values, each checked where it was
//!   read: a [`RepositoryName`] and a [`WorkflowName`], [`ArtifactName`]
//!   and [`BranchName`] from the config, a run's id as a `u64` from gh's
//!   JSON, a [`Commit`] of 40 or 64 lowercase hex digits from the
//!   downloaded report or from gh, the [`RepositoryName`] and the
//!   [`PinCommit`] of 7 to 64 lowercase hex digits of a standard that a
//!   report pins, and the temporary directory the fetch made. Each
//!   value that a person wrote reaches gh inside one word that starts with a
//!   flag or a path, such as `--name=<artifact>`, `branch=<branch>` after
//!   `-f`, or `repos/<owner>/<repo>/…`, so none can be read as a flag.
//! - Environment: the child inherits flightdeck's environment, so gh reads
//!   its own token from `GH_TOKEN` or its login. flightdeck never reads,
//!   prints or passes a token. It adds `GH_PROMPT_DISABLED=1`, so gh never
//!   waits for an answer, and `GH_NO_UPDATE_NOTIFIER=1`, so gh asks no
//!   server for its own updates.
//! - Streams and deadline: standard input is closed. Standard output is kept
//!   up to [`STDOUT_LIMIT`] bytes, and standard error keeps its last
//!   [`STDERR_LIMIT`] bytes. Each query has its own deadline:
//!   [`GH_TIME_LIMIT`] for a query of the API, and [`GH_DOWNLOAD_LIMIT`]
//!   for a download, which covers the wait for the child and every read
//!   from its pipes. The queries run one after another.
//! - End: as for `describe`, crumbkit-process starts each child in a process
//!   group of its own on Unix, or in a job object on Windows, and stops the
//!   whole group or ends the job when the child exits or its deadline
//!   passes, and only then reaps it. A query of the API only reads. A
//!   download writes only into a `.fetch-*` temporary directory in the
//!   owner's directory, so a stopped child leaves no partial report. The
//!   fetch removes that directory when it ends, and a later fetch removes
//!   one that a killed fetch left.

use std::ffi::OsString;
use std::path::PathBuf;
use std::time::Duration;

use crumbkit_process::{Capture, Outcome, OverLimit, RunOptions};

use super::{Exit, Finished, Program, STDERR_LIMIT, STDOUT_LIMIT, SpawnError, Stdout};
use crate::commit::{Commit, PinCommit};
use crate::compliance::RepositoryName;

/// The time limit of each query of GitHub's API.
///
/// RUST-10: one fixed limit covers every query. It handles a network that
/// hangs, and it misses a slow GitHub that answers after a minute. A
/// configured limit replaces it when a runner needs one.
pub const GH_TIME_LIMIT: Duration = Duration::from_secs(60);

/// The time limit of one artifact's download, which holds a report of at
/// most 16 MiB.
pub const GH_DOWNLOAD_LIMIT: Duration = Duration::from_secs(300);

/// How many of a workflow's newest runs the fetch lists to find the newest
/// one that holds the artifact.
pub const RUNS_LISTED: u32 = 10;

/// How gh prints each published release of a page: one JSON object a line,
/// with no draft, which only a person who may write to the repository sees.
const RELEASES_JQ: &str = ".[] | select(.draft | not) | {tag_name, published_at, prerelease}";

/// How gh prints each commit of a page that is not a merge.
const PROFILE_COMMITS_JQ: &str = ".[] | select((.parents | length) < 2) | .sha";

/// How gh prints a page of a comparison: one JSON object, with the number of
/// commits on all its pages.
const COMMITS_AFTER_JQ: &str = "{status, total_commits, commits: [.commits[].sha]}";

/// A workflow's file name, such as `ci.yml`: 1 to 255 letters, digits,
/// dots, dashes and underscores that does not start with a dash.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct WorkflowName(String);

/// An artifact's name, such as `rules-report`, by the rule of a
/// [`WorkflowName`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ArtifactName(String);

/// A branch, such as `main` or `release/1.0`: 1 to 255 characters with no
/// space or control character that does not start with a dash, as Git
/// allows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct BranchName(String);

impl WorkflowName {
    /// Returns the name `text`, or `None` when it breaks the rule.
    #[must_use]
    pub(crate) fn new(text: &str) -> Option<Self> {
        plain_name(text).then(|| Self(text.to_owned()))
    }

    /// Returns the name as text.
    #[must_use]
    pub(crate) fn as_str(&self) -> &str {
        &self.0
    }
}

impl ArtifactName {
    /// Returns the name `text`, or `None` when it breaks the rule.
    #[must_use]
    pub(crate) fn new(text: &str) -> Option<Self> {
        plain_name(text).then(|| Self(text.to_owned()))
    }

    /// Returns the name as text.
    #[must_use]
    pub(crate) fn as_str(&self) -> &str {
        &self.0
    }
}

impl BranchName {
    /// Returns the branch `text`, or `None` when it breaks the rule.
    #[must_use]
    pub(crate) fn new(text: &str) -> Option<Self> {
        (!text.is_empty()
            && text.len() <= 255
            && !text.starts_with('-')
            && !text.chars().any(|c| c.is_control() || c == ' '))
        .then(|| Self(text.to_owned()))
    }

    /// Returns the branch as text.
    #[must_use]
    pub(crate) fn as_str(&self) -> &str {
        &self.0
    }
}

/// Whether `text` may name a workflow file or an artifact.
fn plain_name(text: &str) -> bool {
    !text.is_empty()
        && text.len() <= 255
        && !text.starts_with('-')
        && text
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
}

/// One query of GitHub that the fetch runs through gh.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum GhQuery<'a> {
    /// `gh --version`, which shows that gh starts.
    Version,
    /// The newest finished runs of `workflow` on `branch`, newest first.
    Runs {
        /// The repository, `owner/repo`.
        repository: &'a RepositoryName,
        /// The workflow's file name, such as `ci.yml`.
        workflow: &'a WorkflowName,
        /// The branch, such as `main`.
        branch: &'a BranchName,
    },
    /// The artifacts of one run that are named `artifact`.
    Artifacts {
        /// The repository, `owner/repo`.
        repository: &'a RepositoryName,
        /// The run's id, from gh's JSON.
        run_id: u64,
        /// The artifact's name.
        artifact: &'a ArtifactName,
    },
    /// The download of one run's artifact into `dir`.
    Download {
        /// The repository, `owner/repo`.
        repository: &'a RepositoryName,
        /// The run's id, from gh's JSON.
        run_id: u64,
        /// The artifact's name.
        artifact: &'a ArtifactName,
        /// The temporary directory the fetch made in the owner's directory,
        /// which the artifact's files are unpacked into.
        dir: PathBuf,
    },
    /// How many commits `branch` is ahead of the commit `base`.
    Compare {
        /// The repository, `owner/repo`.
        repository: &'a RepositoryName,
        /// The earlier commit, from the downloaded report.
        base: &'a Commit,
        /// The branch, such as `main`.
        branch: &'a BranchName,
    },
    /// Every published release of `repository`, prereleases with them.
    Releases {
        /// The repository that publishes a standard.
        repository: &'a RepositoryName,
    },
    /// The newest commit on `repository`'s branch main.
    MainCommit {
        /// The repository that publishes a standard.
        repository: &'a RepositoryName,
    },
    /// Every commit up to `head` that touches `profiles/`, but no merge.
    ProfileCommits {
        /// The repository that publishes a standard.
        repository: &'a RepositoryName,
        /// The newest commit on main, from gh.
        head: &'a Commit,
    },
    /// Every commit that `head` holds and `base` does not, merges with them.
    CommitsAfter {
        /// The repository that publishes a standard.
        repository: &'a RepositoryName,
        /// The pinned commit, from a report.
        base: &'a PinCommit,
        /// The newest commit on main, from gh.
        head: &'a Commit,
    },
}

impl GhQuery<'_> {
    /// Returns the query's argument vector after the program.
    #[must_use]
    pub(crate) fn words(&self) -> Vec<OsString> {
        let words: Vec<String> = match self {
            Self::Version => vec!["--version".to_owned()],
            Self::Runs {
                repository,
                workflow,
                branch,
            } => vec![
                "api".to_owned(),
                "--method".to_owned(),
                "GET".to_owned(),
                format!(
                    "repos/{repository}/actions/workflows/{}/runs",
                    workflow.as_str()
                ),
                "-f".to_owned(),
                format!("branch={}", branch.as_str()),
                "-f".to_owned(),
                "status=completed".to_owned(),
                "-f".to_owned(),
                format!("per_page={RUNS_LISTED}"),
            ],
            Self::Artifacts {
                repository,
                run_id,
                artifact,
            } => vec![
                "api".to_owned(),
                "--method".to_owned(),
                "GET".to_owned(),
                format!("repos/{repository}/actions/runs/{run_id}/artifacts"),
                "-f".to_owned(),
                format!("name={}", artifact.as_str()),
            ],
            Self::Download {
                repository,
                run_id,
                artifact,
                dir,
            } => {
                let mut dir_word = OsString::from("--dir=");
                dir_word.push(dir);
                return vec![
                    "run".into(),
                    "download".into(),
                    run_id.to_string().into(),
                    format!("--repo={repository}").into(),
                    format!("--name={}", artifact.as_str()).into(),
                    dir_word,
                ];
            }
            Self::Compare {
                repository,
                base,
                branch,
            } => vec![
                "api".to_owned(),
                format!(
                    "repos/{repository}/compare/{base}...{}",
                    percent_encoded(branch.as_str())
                ),
                "--jq".to_owned(),
                ".ahead_by".to_owned(),
            ],
            Self::Releases { repository } => every_page(
                format!("repos/{repository}/releases?per_page=100"),
                RELEASES_JQ,
            ),
            Self::MainCommit { repository } => vec![
                "api".to_owned(),
                format!("repos/{repository}/commits/main"),
                "--jq".to_owned(),
                ".sha".to_owned(),
            ],
            Self::ProfileCommits { repository, head } => every_page(
                format!("repos/{repository}/commits?sha={head}&path=profiles&per_page=100"),
                PROFILE_COMMITS_JQ,
            ),
            Self::CommitsAfter {
                repository,
                base,
                head,
            } => every_page(
                format!("repos/{repository}/compare/{base}...{head}?per_page=100"),
                COMMITS_AFTER_JQ,
            ),
        };
        words.into_iter().map(OsString::from).collect()
    }

    /// Returns the query's time limit.
    const fn limit(&self) -> Duration {
        match self {
            Self::Download { .. } => GH_DOWNLOAD_LIMIT,
            Self::Version
            | Self::Runs { .. }
            | Self::Artifacts { .. }
            | Self::Compare { .. }
            | Self::Releases { .. }
            | Self::MainCommit { .. }
            | Self::ProfileCommits { .. }
            | Self::CommitsAfter { .. } => GH_TIME_LIMIT,
        }
    }
}

/// Returns the words of a query of `path` that follows each page GitHub
/// links and applies `jq` to each page on its own.
fn every_page(path: String, jq: &str) -> Vec<String> {
    vec![
        "api".to_owned(),
        "--paginate".to_owned(),
        path,
        "--jq".to_owned(),
        jq.to_owned(),
    ]
}

/// Returns `text` with every byte other than a letter, a digit, `-`, `.`,
/// `_` and `~` written as `%XX`, so a branch such as `release/1.0` stays one
/// segment of a path.
fn percent_encoded(text: &str) -> String {
    text.bytes()
        .map(|byte| {
            if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~') {
                char::from(byte).to_string()
            } else {
                format!("%{byte:02X}")
            }
        })
        .collect()
}

/// Returns `gh`, found on `PATH`, with the variables every query adds.
#[must_use]
pub(crate) fn gh(program: Program) -> Program {
    program
        .env("GH_PROMPT_DISABLED", "1")
        .env("GH_NO_UPDATE_NOTIFIER", "1")
}

/// Runs `query` against `program`, waits for it until its deadline, and
/// returns what it printed and how it ended.
///
/// # Errors
///
/// Returns [`SpawnError::Start`] when the program does not exist or cannot
/// be started, and [`SpawnError::Run`] when waiting for it or reading its
/// output fails. The child is stopped and reaped on every path.
pub(crate) fn run_gh(program: &Program, query: &GhQuery<'_>) -> Result<Finished, SpawnError> {
    let settings = RunOptions::new()
        .stdout(Capture::whole(STDOUT_LIMIT).over(OverLimit::Sink))
        .stderr(Capture::tail(STDERR_LIMIT))
        .deadline(crate::clock::deadline(query.limit()));
    let finished = crumbkit_process::run(program.command(&query.words()), &settings)?;
    let exit = match finished.outcome() {
        Outcome::TimedOut => Exit::TimedOut,
        _ => Exit::of(finished.status()),
    };
    let (stdout, stderr) = finished.into_output();
    Ok(Finished {
        exit,
        stdout: if stdout.over_limit() {
            Stdout::OverLimit
        } else {
            Stdout::Whole(stdout.into_bytes())
        },
        stderr: stderr.into_bytes(),
    })
}

#[cfg(test)]
mod tests;

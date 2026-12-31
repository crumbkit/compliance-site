//! The `compliance-site/fetch/v1` record that `compliance-site fetch` writes
//! beside a repository's report as `<owner>/<repo>.fetch.json`, which the
//! build reads. It says what the fetch learned of the repository's GitHub
//! runs.
//!
//! The record names runs by their number, address, commit and time. It holds
//! no token and no person: GitHub's run records name the actor who started a
//! run, and the fetch drops that field.

use std::io::Read as _;
use std::path::Path;

use jiff::Timestamp;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::commit::Commit;
use crate::compliance::RepositoryName;
use crate::compliance::report::Unread;

/// The id that a record of GitHub runs holds in `schema`.
pub(crate) const SCHEMA: &str = "compliance-site/fetch/v1";

/// The ids that an earlier compliance-site wrote in a record's `schema`, each
/// with the version that wrote it. No release wrote the last one.
const EARLIER_SCHEMAS: &[(&str, &str)] = &[
    ("flightdeck/compliance-fetch/v1", "compliance-site 0.1.0"),
    (
        "flightdeck/compliance-board-fetch/v1",
        "compliance-site 0.1.0",
    ),
    (
        "compliance-site/board-fetch/v1",
        "an earlier compliance-site",
    ),
];

/// The start of every run's address that a record may hold: a page on
/// GitHub, which the pages link to.
pub(crate) const RUN_URL_PREFIX: &str = "https://github.com/";

/// The most bytes of a record that the build reads. A record is under a
/// kilobyte.
const RECORD_LIMIT: u64 = 1024 * 1024;

/// What one fetch learned of a repository's runs on its branch.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[schemars(title = "compliance-site/fetch/v1")]
pub struct FetchRecord {
    /// `compliance-site/fetch/v1`.
    pub schema: String,
    /// The repository, `owner/repo`.
    pub repository: String,
    /// When the fetch ran, in UTC.
    #[schemars(with = "String")]
    pub fetched_at: Timestamp,
    /// The workflow file whose runs the fetch listed, such as `ci.yml`.
    pub workflow: String,
    /// The branch whose runs the fetch listed, such as `main`.
    pub branch: String,
    /// The artifact that holds the report, such as `rules-report`.
    pub artifact: String,
    /// The newest finished run of the workflow on the branch; null when the
    /// workflow has none.
    pub newest_run: Option<FetchedRun>,
    /// The run that the report beside the record came from, which is the
    /// newest run or an earlier one; null when no listed run holds the
    /// artifact, and then no report is beside the record.
    pub report_run: Option<FetchedRun>,
    /// Commits on the branch since the report's commit, as GitHub's compare
    /// counts them; null when there is no report or they could not be
    /// counted.
    pub commits_since: Option<u64>,
    /// Why a report's `commits_since` is null:
    /// `compliance-site::compliance::no_commit` for a report that names no
    /// commit, or `compliance-site::compliance::compare_failed` when GitHub
    /// refused the compare. Null otherwise.
    pub commits_since_code: Option<String>,
}

/// One finished run of a repository's workflow.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct FetchedRun {
    /// The run's id.
    pub run_id: u64,
    /// The run's number in its workflow.
    pub run_number: u64,
    /// The commit the run checked out.
    #[schemars(with = "String")]
    pub commit: Commit,
    /// The branch the run ran on.
    pub branch: String,
    /// When the run started, in UTC.
    #[schemars(with = "String")]
    pub started_at: Timestamp,
    /// The run's page on GitHub.
    pub url: String,
    /// Whether the run holds the report's artifact, unexpired.
    pub uploaded: bool,
}

/// Returns `at` without its fraction of a second, as the record names a
/// fetch's time.
pub(crate) fn whole_seconds(at: Timestamp) -> Timestamp {
    Timestamp::from_second(at.as_second()).unwrap_or(at)
}

/// Reads the record of the repository `expected` at `path`, or `None` when
/// no file is there.
///
/// # Errors
///
/// Returns [`Unread::Invalid`] when the file cannot be read, is larger than
/// the build reads, or [`parse`] refuses it.
pub(crate) fn read(path: &Path, expected: &RepositoryName) -> Result<Option<FetchRecord>, Unread> {
    bytes_of(path, "the fetch record")?
        .map(|bytes| parse(&bytes, expected))
        .transpose()
}

/// Reads the bytes of the record at `path`, which a refusal calls `what`, or
/// `None` when no file is there.
///
/// # Errors
///
/// Returns [`Unread::Invalid`] when the file cannot be read or is larger than
/// the build reads.
pub(super) fn bytes_of(path: &Path, what: &str) -> Result<Option<Vec<u8>>, Unread> {
    let invalid = |message: String| Unread::Invalid {
        field: None,
        message,
    };
    let file = match crate::files::open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => {
            return Err(invalid(format!("{what} cannot be read: {error}")));
        }
    };
    let mut bytes = Vec::new();
    file.take(RECORD_LIMIT + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| invalid(format!("{what} cannot be read: {error}")))?;
    if u64::try_from(bytes.len()).unwrap_or(u64::MAX) > RECORD_LIMIT {
        return Err(invalid(format!(
            "{what} is larger than {RECORD_LIMIT} bytes"
        )));
    }
    Ok(Some(bytes))
}

/// The part of a record that says which kind it is.
#[derive(Deserialize)]
struct Head {
    schema: Option<String>,
}

/// Reads the record of the repository `expected` from `bytes`. A record
/// that names it in another case of ASCII letters is its record, as GitHub
/// reads names.
///
/// # Errors
///
/// Returns [`Unread::Invalid`], whose message starts "the fetch record",
/// when the bytes are not JSON, a field is missing or of the wrong type, a
/// time cannot be read as a date and time with a UTC offset, a run's
/// `commit` is not a full commit, `schema` names another id, the record
/// names another repository, or a run's `url` does not start with
/// [`RUN_URL_PREFIX`].
pub(crate) fn parse(bytes: &[u8], expected: &RepositoryName) -> Result<FetchRecord, Unread> {
    let head: Option<Head> = serde_json::from_slice(bytes).ok();
    // A record without a readable `schema` fails below at the field that is
    // missing or of the wrong type.
    if let Some(other) = head.and_then(|head| head.schema)
        && other != SCHEMA
    {
        return Err(unknown_schema(&other));
    }
    let record: FetchRecord = typed(bytes, "the fetch record")?;
    if !expected.matches(&record.repository) {
        return Err(Unread::Invalid {
            field: Some("repository".to_owned()),
            message: format!(
                "the fetch record is of {}, and its path is that of {expected}",
                record.repository
            ),
        });
    }
    for (field, run) in [
        ("newest_run.url", record.newest_run.as_ref()),
        ("report_run.url", record.report_run.as_ref()),
    ] {
        if let Some(run) = run
            && !run.url.starts_with(RUN_URL_PREFIX)
        {
            return Err(Unread::Invalid {
                field: Some(field.to_owned()),
                message: format!(
                    "the fetch record's {field} is {:?}, which is not a page under {RUN_URL_PREFIX}",
                    run.url
                ),
            });
        }
    }
    Ok(record)
}

/// Refuses a record whose `schema` is `other`. A record that an earlier
/// compliance-site wrote names the fetch that replaces or removes it.
fn unknown_schema(other: &str) -> Unread {
    let writer = EARLIER_SCHEMAS
        .iter()
        .find(|(schema, _)| *schema == other)
        .map(|(_, writer)| *writer);
    let message = match writer {
        Some(writer) => format!(
            "the fetch record's schema is {other}, which {writer} wrote; compliance-site reads {SCHEMA}, so run compliance-site fetch again"
        ),
        None => format!("the fetch record's schema is {other}, and compliance-site reads {SCHEMA}"),
    };
    Unread::Invalid {
        field: Some("schema".to_owned()),
        message,
    }
}

/// Reads `bytes` as `T`, or says which field of the record, which the refusal
/// calls `what`, is wrong.
pub(super) fn typed<T: for<'de> Deserialize<'de>>(bytes: &[u8], what: &str) -> Result<T, Unread> {
    let mut deserializer = serde_json::Deserializer::from_slice(bytes);
    serde_path_to_error::deserialize(&mut deserializer).map_err(|error| {
        let path = error.path().to_string();
        Unread::Invalid {
            field: (path != ".").then_some(path),
            message: format!("{what} is invalid: {}", error.into_inner()),
        }
    })
}

#[cfg(test)]
mod tests;

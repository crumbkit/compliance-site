//! Which of a run's artifacts holds its report, and the report inside that
//! artifact's zip.
//!
//! A run that was rerun holds one artifact of the name for each attempt
//! that uploaded one, and GitHub gives no attempt number with them. The
//! fetch reads the newest by `created_at`, because an artifact's id does not
//! grow with its age. Two of the name created in the same second cannot be
//! told apart, so the fetch refuses them rather than guess.

use std::cmp::Ordering;
use std::io::{Cursor, Read as _};

use serde::Deserialize;

use super::{ARTIFACT_UNEXPECTED, Failed, GH_FAILED, REPORT_LIMIT};

/// One artifact as gh prints it from a run's list of artifacts.
#[derive(Debug, Deserialize)]
pub(super) struct Listed {
    /// The artifact's id, by which the fetch downloads it.
    id: u64,
    /// The artifact's name.
    name: String,
    /// Whether GitHub has removed the artifact's files.
    expired: bool,
    /// When the artifact was created.
    created_at: jiff::Timestamp,
}

/// Returns the artifacts gh printed from every page of a run's list, one
/// JSON object a line.
///
/// # Errors
///
/// Returns a [`GH_FAILED`] failure when a line is not such an object.
pub(super) fn listed(bytes: &[u8]) -> Result<Vec<Listed>, Failed> {
    String::from_utf8_lossy(bytes)
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| {
            serde_json::from_str(line).map_err(|error| {
                Failed::new(
                    GH_FAILED,
                    format!(
                        "gh printed a list of artifacts that compliance-site cannot read: {error}"
                    ),
                )
            })
        })
        .collect()
}

/// Returns the id of the newest unexpired artifact named `name` among the
/// artifacts of run `run_id`, or `None` when there is no such artifact.
///
/// # Errors
///
/// Returns an [`ARTIFACT_UNEXPECTED`] failure when two of the newest were
/// created at the same time.
pub(super) fn newest(listed: &[Listed], name: &str, run_id: u64) -> Result<Option<u64>, Failed> {
    let mut held = listed
        .iter()
        .filter(|artifact| artifact.name == name && !artifact.expired);
    let Some(mut newest) = held.next() else {
        return Ok(None);
    };
    let mut tied: Option<&Listed> = None;
    for artifact in held {
        match artifact.created_at.cmp(&newest.created_at) {
            Ordering::Greater => {
                newest = artifact;
                tied = None;
            }
            Ordering::Equal => tied = Some(artifact),
            Ordering::Less => {}
        }
    }
    if let Some(other) = tied {
        let (first, second) = if other.id < newest.id {
            (other.id, newest.id)
        } else {
            (newest.id, other.id)
        };
        return Err(Failed::new(
            ARTIFACT_UNEXPECTED,
            format!(
                "run {run_id} holds artifacts {first} and {second} named {name}, both created at {}, so the fetch cannot tell which is newer",
                newest.created_at
            ),
        ));
    }
    Ok(Some(newest.id))
}

/// Returns the one file in `zip`, the artifact `name` of run `run_id`, read
/// to at most [`REPORT_LIMIT`] bytes.
///
/// # Errors
///
/// Returns an [`ARTIFACT_UNEXPECTED`] failure when `zip` is not a zip that
/// can be read, holds other than one entry, holds a directory, or its file
/// is larger than the limit.
pub(super) fn report_in(zip: &[u8], name: &str, run_id: u64) -> Result<Vec<u8>, Failed> {
    let unexpected = |message: String| Failed::new(ARTIFACT_UNEXPECTED, message);
    let unreadable = |error: &dyn std::fmt::Display| {
        unexpected(format!(
            "the artifact {name} of run {run_id} cannot be unpacked: {error}"
        ))
    };
    let mut archive = zip::ZipArchive::new(Cursor::new(zip)).map_err(|error| unreadable(&error))?;
    if archive.len() != 1 {
        return Err(unexpected(format!(
            "the artifact {name} of run {run_id} holds {} files, and the fetch reads one report",
            archive.len()
        )));
    }
    let file = archive.by_index(0).map_err(|error| unreadable(&error))?;
    let nested = file
        .name()
        .map_err(|error| unreadable(&error))?
        .contains(['/', '\\']);
    if file.is_dir() || nested {
        return Err(unexpected(format!(
            "the artifact {name} of run {run_id} holds a directory, and the fetch reads one report"
        )));
    }
    let mut bytes = Vec::new();
    file.take(REPORT_LIMIT + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| unreadable(&error))?;
    if u64::try_from(bytes.len()).unwrap_or(u64::MAX) > REPORT_LIMIT {
        return Err(unexpected(format!(
            "the artifact {name} of run {run_id} holds a file larger than {REPORT_LIMIT} bytes"
        )));
    }
    Ok(bytes)
}

#[cfg(test)]
mod tests;

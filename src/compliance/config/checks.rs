//! The read of one written source into a [`Source`]: each key its kind
//! needs is present and keeps its rule, and a config record's `path` stays
//! under the directory compliance-site started in. A refusal names the bad
//! key's line, or the `kind` line when a key is missing.

use std::path::{Component, Path, PathBuf};

use toml::Spanned;

use super::{ConfigProblem, Origin, Source, SourceFile, SourceKind, line_of};
use crate::spawn::{ArtifactName, BranchName, WorkflowName};

#[cfg(test)]
mod tests;

/// Reads `file`, a source of `text` that `place` names, such as `[source]`
/// or `the source of repository owner/app`, in a config from `origin`.
///
/// # Errors
///
/// Returns an invalid config at the `kind` line when a key the kind needs
/// is missing, and at the key's line when its value breaks its rule or a
/// config record's path is absolute or holds `..`.
pub(super) fn source(
    text: &str,
    file: &SourceFile,
    place: &str,
    origin: Origin,
) -> Result<Source, ConfigProblem> {
    let at = |spanned_start: usize, message: String| {
        ConfigProblem::invalid(Some(line_of(text, spanned_start)), message)
    };
    let kind_start = file.kind.span().start;
    match file.kind.get_ref() {
        SourceKind::GithubArtifact => {
            let missing = |key: &str| {
                at(
                    kind_start,
                    format!(
                        "{place} has kind github-artifact and names no {key}; a github-artifact source names its workflow, artifact and branch"
                    ),
                )
            };
            let plain = |value: &Spanned<String>, key: &str, article: &str| {
                at(
                    value.span().start,
                    format!(
                        "{place} names the {key} {:?}, and {article} {key} is 1 to 255 letters, digits, dots, dashes and underscores that does not start with a dash",
                        value.get_ref()
                    ),
                )
            };
            let workflow = file.workflow.as_ref().ok_or_else(|| missing("workflow"))?;
            let workflow = WorkflowName::new(workflow.get_ref())
                .ok_or_else(|| plain(workflow, "workflow", "a"))?;
            let artifact = file.artifact.as_ref().ok_or_else(|| missing("artifact"))?;
            let artifact = ArtifactName::new(artifact.get_ref())
                .ok_or_else(|| plain(artifact, "artifact", "an"))?;
            let branch = file.branch.as_ref().ok_or_else(|| missing("branch"))?;
            let branch = BranchName::new(branch.get_ref()).ok_or_else(|| {
                at(
                    branch.span().start,
                    format!(
                        "{place} names the branch {:?}, and a branch is 1 to 255 characters with no space or control character that does not start with a dash",
                        branch.get_ref()
                    ),
                )
            })?;
            Ok(Source::GithubArtifact {
                workflow,
                artifact,
                branch,
            })
        }
        SourceKind::Path => {
            let path = file.path.as_ref().ok_or_else(|| {
                at(
                    kind_start,
                    format!("{place} has kind path and names no path"),
                )
            })?;
            let value = path.get_ref();
            if origin == Origin::Record && escapes(value) {
                return Err(at(
                    path.span().start,
                    format!(
                        "a config record's path is {value:?}, which is absolute or holds .., and a record's path names a place under the directory compliance-site started in"
                    ),
                ));
            }
            Ok(Source::Path {
                path: PathBuf::from(value),
            })
        }
        SourceKind::Url => Ok(Source::Url),
    }
}

/// Whether `value` is absolute or climbs out with `..`.
fn escapes(value: &str) -> bool {
    Path::new(value)
        .components()
        .any(|part| !matches!(part, Component::Normal(_) | Component::CurDir))
}

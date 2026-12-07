//! The check of a repository's source that the config's origin calls for: a
//! config record's `path` stays under the directory compliance-site started
//! in.

use std::path::{Component, Path};

use super::{Origin, Source, SourceKind};

#[cfg(test)]
mod tests;

/// Returns what is wrong with `source` in a config from `origin`, or
/// `None` when it can be used.
pub(super) fn problem(source: &Source, origin: Origin) -> Option<String> {
    if origin == Origin::Record
        && source.kind == SourceKind::Path
        && let Some(value) = source.path.as_deref()
        && escapes(value)
    {
        return Some(format!(
            "a config record's path is {value:?}, which is absolute or holds .., and a record's path names a place under the directory compliance-site started in"
        ));
    }
    None
}

/// Whether `value` is absolute or climbs out with `..`.
fn escapes(value: &str) -> bool {
    Path::new(value)
        .components()
        .any(|part| !matches!(part, Component::Normal(_) | Component::CurDir))
}

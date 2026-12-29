//! The lenient read of a config, which runs before the typed one. It reads
//! only `schema` and the `kind` of each source and passes over everything
//! else, so a config that an earlier compliance-site accepted gets a refusal
//! that says what to write instead, and not the typed read's list of the
//! keys and kinds it knows.

use toml::Spanned;
use toml::de::{DeTable, DeValue};

use super::{ConfigProblem, ProblemKind, SCHEMA_V1, SCHEMA_V2, SCHEMA_V3, Version, line_of};

#[cfg(test)]
mod tests;

/// The id that compliance-site 0.1.0 read a config by. A config that names it
/// is refused with a hint that names [`SCHEMA_V1`], which has the same keys.
const SCHEMA_0_1_0: &str = "flightdeck/compliance-config/v1";

/// The source kind that compliance-site 0.1.0 read by running Board.
const BOARD_KIND: &str = "board";

/// Returns the version that `text`'s `schema` names. A text that is not
/// TOML, or whose `schema` is missing or no text, gives [`Version::V1`], and
/// the typed read refuses it with its own line.
///
/// # Errors
///
/// Returns the refusal of `text` when its `schema` names another id, or else
/// when the kind of `[source]` or of a repository's source is `board`.
pub(super) fn version(text: &str) -> Result<Version, ConfigProblem> {
    let Ok(config) = DeTable::parse(text) else {
        return Ok(Version::V1);
    };
    let config = config.get_ref();
    let line = |value: &Spanned<DeValue<'_>>| line_of(text, value.span().start);
    let schema = config
        .get("schema")
        .and_then(|schema| Some((schema, schema.get_ref().as_str()?)));
    let version = match schema {
        Some((_, SCHEMA_V3)) => Version::V3,
        Some((_, SCHEMA_V2)) => Version::V2,
        Some((_, SCHEMA_V1)) | None => Version::V1,
        Some((schema, found)) => {
            let line = line(schema);
            return Err(ConfigProblem {
                kind: if found == SCHEMA_0_1_0 {
                    ProblemKind::OldSchema { line }
                } else {
                    ProblemKind::Invalid
                },
                line: Some(line),
                message: format!(
                    "schema is {found}, and compliance-site reads {SCHEMA_V1}, {SCHEMA_V2} and {SCHEMA_V3}"
                ),
            });
        }
    };
    let repositories = config
        .get("repositories")
        .and_then(|repositories| repositories.get_ref().as_array());
    let line = config
        .get("source")
        .into_iter()
        .chain(
            repositories
                .into_iter()
                .flat_map(|repositories| repositories.iter())
                .filter_map(|repository| repository.get_ref().get("source")),
        )
        .filter_map(|source| source.get_ref().get("kind"))
        .find(|kind| kind.get_ref().as_str() == Some(BOARD_KIND))
        .map(line);
    let Some(line) = line else {
        return Ok(version);
    };
    Err(ConfigProblem {
        kind: ProblemKind::BoardSource { line },
        line: Some(line),
        message: format!(
            "the source's kind is {BOARD_KIND}, which compliance-site no longer reads"
        ),
    })
}

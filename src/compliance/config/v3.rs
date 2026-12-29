//! The `compliance-site/config/v3` file as a person writes it, and its
//! `[matrix]` table as the build reads it. A v1 or v2 file is read into the
//! same type, with no row and no source of a pinned standard.

use schemars::JsonSchema;
use serde::Deserialize;
use toml::Spanned;

use super::rollup::{LeftOutFile, RollUpFileV3};
use super::rows::{self, RowFile};
use super::sources::StandardsFile;
use super::{
    Audits, Build, ConfigFileV2, ConfigProblem, Imposed, ImposedFile, Matrix, OneRow,
    RepositoryFileV2, SourceFile, Written, line_of,
};

/// The id of a config that may name rows of the matrix itself.
pub(crate) const SCHEMA_V3: &str = "compliance-site/config/v3";

/// A `compliance-site/config/v3` file, as a person writes it.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(title = "compliance-site/config/v3")]
pub(crate) struct ConfigFileV3 {
    /// `compliance-site/config/v3`.
    // [`lenient::problem`] checks the id before this type is read.
    #[serde(rename = "schema")]
    pub(super) _schema: String,
    /// The name of the set of repositories the page covers, such as
    /// `platform`, which the page's heading and its coverage card use.
    pub(super) title: String,
    /// The most whole days since a report or a suite's run before it reads
    /// stale, 7 when left out.
    #[serde(default)]
    #[schemars(with = "Option<u32>", range(min = 1))]
    pub(super) stale_after_days: Option<Spanned<u32>>,
    /// Where each repository's report comes from, unless the repository
    /// names its own source. `compliance-site fetch` reads it, and
    /// the build reads only its `every_hours`.
    #[serde(default)]
    pub(super) source: Option<SourceFile>,
    /// Where the suites' runs come from, which the build checks and does
    /// not read.
    #[serde(default, rename = "audits")]
    pub(super) _audits: Option<Audits>,
    /// How often the controls job builds the pages.
    #[serde(default)]
    pub(super) build: Option<Build>,
    /// The imposed rule set that every repository's rules are compared
    /// with.
    pub(super) imposed: ImposedFile,
    /// Each repository whose report the build reads, in the order the
    /// pages show them.
    #[schemars(with = "Vec<RepositoryFileV2>")]
    pub(super) repositories: Vec<Spanned<RepositoryFileV2>>,
    /// How the Compliance page's matrix draws groups of rules, and the rows
    /// that the config itself names; each group's rule draws in a row of its
    /// own when left out.
    #[serde(default)]
    pub(super) matrix: Option<MatrixFileV3>,
    /// The lines of the summary's roll-ups by language and by configuration.
    #[serde(default)]
    pub(super) rollup: RollUpFileV3,
    /// The repositories the page leaves out, each with the reason, and how
    /// many private ones it leaves out without naming them.
    #[serde(default)]
    #[schemars(with = "Vec<LeftOutFile>")]
    pub(super) left_out: Vec<Spanned<LeftOutFile>>,
    /// The repositories that `compliance-site fetch` asks GitHub about for the
    /// newest version of a pinned standard, besides `[imposed] from`.
    #[serde(default)]
    pub(super) standards: Option<StandardsFile>,
}

impl From<ConfigFileV2> for ConfigFileV3 {
    /// The same config with no row and no source of its own.
    fn from(file: ConfigFileV2) -> Self {
        Self {
            _schema: file._schema,
            title: file.title,
            stale_after_days: file.stale_after_days,
            source: file.source,
            _audits: file._audits,
            build: file.build,
            imposed: file.imposed,
            repositories: file.repositories,
            matrix: file.matrix.map(|matrix| MatrixFileV3 {
                one_row: matrix.one_row,
                written: matrix.written,
                row: Vec::new(),
            }),
            rollup: file.rollup.into(),
            left_out: file.left_out,
            standards: None,
        }
    }
}

/// How the matrix draws groups of rules, and the rows a v3 config names, as a
/// person writes it.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct MatrixFileV3 {
    /// The paths of the groups whose members draw as one row, such as
    /// `/rules/groups/toolchains`, in the order the matrix lists them. A
    /// report must carry each group, and no rule may be in two of them.
    #[serde(default)]
    #[schemars(with = "Vec<String>")]
    one_row: Vec<Spanned<String>>,
    /// `per-rule`, the default, draws each written rule in a row of its
    /// own; `per-group` draws the written rules of each group as one row.
    #[serde(default)]
    #[schemars(with = "Option<Written>")]
    written: Option<Spanned<String>>,
    /// Each row of rules that the config picks by path, from any group, in
    /// the order the page lists them.
    #[serde(default)]
    #[schemars(with = "Vec<RowFile>")]
    row: Vec<Spanned<RowFile>>,
}

/// Reads the `[matrix]` table of `text`.
///
/// # Errors
///
/// Returns an invalid config at the key's line when `written` is neither
/// `per-rule` nor `per-group`, and as [`rows::read`] does.
pub(super) fn matrix_of(
    text: &str,
    matrix: MatrixFileV3,
    imposed: &Imposed,
) -> Result<Matrix, ConfigProblem> {
    let written = match matrix.written {
        None => Written::PerRule,
        Some(word) => match word.get_ref().as_str() {
            "per-rule" => Written::PerRule,
            "per-group" => Written::PerGroup,
            other => {
                return Err(ConfigProblem::invalid(
                    Some(line_of(text, word.span().start)),
                    format!("[matrix] written is {other}, and it must be per-rule or per-group"),
                ));
            }
        },
    };
    let one_row = matrix
        .one_row
        .into_iter()
        .map(|group| OneRow {
            line: line_of(text, group.span().start),
            group: group.into_inner(),
        })
        .collect();
    Ok(Matrix {
        one_row,
        written,
        rows: rows::read(text, matrix.row, imposed)?,
    })
}

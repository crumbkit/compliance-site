//! What a v3 config's roll-ups hold besides a v2 one's: a line of
//! `[[rollup.concern]]` that counts a row of the matrix by its title. A v2
//! config's lines are read into the same types, and count no row.

use schemars::JsonSchema;
use serde::Deserialize;
use toml::Spanned;

use super::super::rows::NamedRow;
use super::super::{ConfigProblem, line_of};
use super::{LanguageFile, Lines, RollUpFile};

/// The lines of the roll-ups by language and by configuration concern of a v3
/// config.
#[derive(Debug, Default, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(in crate::compliance::config) struct RollUpFileV3 {
    /// Each language, in the order the page lists them.
    #[serde(default)]
    #[schemars(with = "Vec<LanguageFile>")]
    pub(super) language: Vec<Spanned<LanguageFile>>,
    /// Each configuration concern, in the order the page lists them.
    #[serde(default)]
    #[schemars(with = "Vec<ConcernFileV3>")]
    pub(super) concern: Vec<Spanned<ConcernFileV3>>,
}

impl From<RollUpFile> for RollUpFileV3 {
    /// The same lines, none of which counts a row.
    fn from(file: RollUpFile) -> Self {
        Self {
            language: file.language,
            concern: file
                .concern
                .into_iter()
                .map(|spanned| {
                    let span = spanned.span();
                    let concern = spanned.into_inner();
                    Spanned::new(
                        span,
                        ConcernFileV3 {
                            name: concern.name,
                            detail: concern.detail,
                            groups: concern.groups,
                            adoption: concern.adoption,
                            row: None,
                            not_measured: concern.not_measured,
                        },
                    )
                })
                .collect(),
        }
    }
}

/// One configuration concern of a v3 config. It names one of `groups`,
/// `adoption`, `row` and `not_measured`.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(rename = "Concern")]
pub(super) struct ConcernFileV3 {
    /// The concern, such as `Toolchain pins`.
    name: String,
    /// What measures it, for people, such as `the Language version group`.
    #[serde(default)]
    detail: Option<String>,
    /// The paths of the groups whose rules and suites the line counts.
    #[serde(default)]
    #[schemars(with = "Option<Vec<String>>")]
    groups: Option<Vec<Spanned<String>>>,
    /// `true` for the line that judges each repository's report itself: a
    /// repository is compliant with a current report that does not differ
    /// from the imposed set.
    #[serde(default)]
    adoption: bool,
    /// The title of the `[[matrix.row]]` whose rules the line counts.
    #[serde(default)]
    row: Option<String>,
    /// Why no report measures the concern, as a sentence.
    #[serde(default)]
    not_measured: Option<String>,
}

/// The keys of which a line names one.
#[derive(Default)]
pub(super) struct Counted {
    pub(super) groups: Option<Vec<Spanned<String>>>,
    pub(super) adoption: bool,
    pub(super) row: Option<String>,
    pub(super) not_measured: Option<String>,
}

/// Reads the `[[rollup.language]]` tables of `text`.
///
/// # Errors
///
/// As [`Lines::add`].
pub(super) fn languages(
    text: &str,
    file: Vec<Spanned<LanguageFile>>,
) -> Result<Lines<'_>, ConfigProblem> {
    let mut languages = Lines::new(text, "[[rollup.language]]", "groups or not_measured");
    for spanned in file {
        let at = spanned.span().start;
        let language = spanned.into_inner();
        languages.add(
            at,
            language.name,
            language.detail,
            Counted {
                groups: language.groups,
                not_measured: language.not_measured,
                ..Counted::default()
            },
        )?;
    }
    Ok(languages)
}

/// Reads the `[[rollup.concern]]` tables of `text`. `rows` are the rows a v3
/// config names, and `None` for a v2 config, which has none.
///
/// # Errors
///
/// As [`Lines::add`], and an invalid config at the table's line when it names
/// a row that no `[[matrix.row]]` has the title of.
pub(super) fn concerns<'a>(
    text: &'a str,
    file: Vec<Spanned<ConcernFileV3>>,
    rows: Option<&[NamedRow]>,
) -> Result<Lines<'a>, ConfigProblem> {
    let mut concerns = Lines::new(
        text,
        "[[rollup.concern]]",
        if rows.is_some() {
            "groups, adoption = true, row or not_measured"
        } else {
            "groups, adoption = true or not_measured"
        },
    );
    for spanned in file {
        let at = spanned.span().start;
        let concern = spanned.into_inner();
        if let Some(row) = &concern.row
            && !rows
                .unwrap_or_default()
                .iter()
                .any(|named| named.title == *row)
        {
            return Err(ConfigProblem::invalid(
                Some(line_of(text, at)),
                format!(
                    "[[rollup.concern]] {:?} counts the row {row:?}, and no [[matrix.row]] has that title",
                    concern.name
                ),
            ));
        }
        concerns.add(
            at,
            concern.name,
            concern.detail,
            Counted {
                groups: concern.groups,
                adoption: concern.adoption,
                row: concern.row,
                not_measured: concern.not_measured,
            },
        )?;
    }
    Ok(concerns)
}

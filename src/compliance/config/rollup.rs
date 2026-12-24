//! What `compliance-site/config/v2` adds to v1: the roll-ups of the page's
//! summary and the repositories that the page leaves out. A v3 config has the
//! same tables, and a concern of it can also count a `[[matrix.row]]`. They are
//! read here into a [`RollUpPlan`], and a refusal names the bad line.

use std::collections::BTreeSet;

use schemars::JsonSchema;
use serde::de::IgnoredAny;
use serde::{Deserialize, Serialize};
use toml::Spanned;
use toml::de::{DeTable, DeValue};

use super::rows::NamedRow;
use super::{ConfigProblem, RepositoryName, line_of};

#[cfg(test)]
mod tests;

/// What a repository is, which puts it on a line of the By tool or service
/// roll-up.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Deserialize, Serialize, JsonSchema,
)]
#[serde(rename_all = "kebab-case")]
pub enum Kind {
    /// A command-line tool.
    CommandLineTool,
    /// A program that runs as a service.
    Service,
    /// A library that other programs build in.
    Library,
    /// A set of standards that other repositories adopt.
    Standard,
}

impl Kind {
    /// Every kind, in the order the roll-up lists them.
    pub(crate) const ALL: [Self; 4] = [
        Self::CommandLineTool,
        Self::Service,
        Self::Library,
        Self::Standard,
    ];
}

/// The lines of the roll-ups by language and by configuration concern.
#[derive(Debug, Default, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct RollUpFile {
    /// Each language, in the order the page lists them.
    #[serde(default)]
    #[schemars(with = "Vec<LanguageFile>")]
    language: Vec<Spanned<LanguageFile>>,
    /// Each configuration concern, in the order the page lists them.
    #[serde(default)]
    #[schemars(with = "Vec<ConcernFile>")]
    concern: Vec<Spanned<ConcernFile>>,
}

/// One language. It names `groups` or `not_measured`, and not both.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(rename = "Language")]
struct LanguageFile {
    /// The language, such as `Rust`.
    name: String,
    /// What measures it, for people, such as `rust-standards`.
    #[serde(default)]
    detail: Option<String>,
    /// The paths of the groups whose rules and suites the line counts, such
    /// as `/rules/groups/rust-standards`.
    #[serde(default)]
    #[schemars(with = "Option<Vec<String>>")]
    groups: Option<Vec<Spanned<String>>>,
    /// Why no report measures the language, as a sentence.
    #[serde(default)]
    not_measured: Option<String>,
}

/// One configuration concern. It names one of `groups`, `adoption` and
/// `not_measured`.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(rename = "Concern")]
struct ConcernFile {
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
    /// Why no report measures the concern, as a sentence.
    #[serde(default)]
    not_measured: Option<String>,
}

/// The lines of the roll-ups by language and by configuration concern of a v3
/// config.
#[derive(Debug, Default, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct RollUpFileV3 {
    /// Each language, in the order the page lists them.
    #[serde(default)]
    #[schemars(with = "Vec<LanguageFile>")]
    language: Vec<Spanned<LanguageFile>>,
    /// Each configuration concern, in the order the page lists them.
    #[serde(default)]
    #[schemars(with = "Vec<ConcernFileV3>")]
    concern: Vec<Spanned<ConcernFileV3>>,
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
struct ConcernFileV3 {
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

/// Repositories that the page leaves out: `repositories` and their `reason`,
/// or `private` alone.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(rename = "LeftOut")]
pub(super) struct LeftOutFile {
    /// Each repository's name, `owner/repo`.
    #[serde(default)]
    #[schemars(with = "Option<Vec<String>>")]
    repositories: Option<Vec<Spanned<String>>>,
    /// Why the page leaves them out, as a sentence.
    #[serde(default)]
    reason: Option<String>,
    /// How many private repositories the page leaves out without naming
    /// them. One entry at most has it.
    // [`private_of`] reads the number before this type is read.
    #[serde(default)]
    #[schemars(with = "Option<u64>", range(min = 1, max = MAX_PRIVATE))]
    private: Option<IgnoredAny>,
}

/// The roll-ups and the left-out list of a v2 config, once read.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct RollUpPlan {
    /// The lines by language, in the config's order.
    pub(crate) languages: Vec<PlanLine>,
    /// The lines by configuration concern, in the config's order.
    pub(crate) concerns: Vec<PlanLine>,
    /// The repositories the page leaves out by name, in the config's order.
    pub(crate) left_out: Vec<LeftOut>,
    /// How many private repositories the page leaves out without naming
    /// them, or `None` when no entry says.
    pub(crate) left_out_private: Option<u64>,
}

/// One line of a roll-up, as the config names it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PlanLine {
    /// The line's name.
    pub(crate) name: String,
    /// What measures it, for people.
    pub(crate) detail: Option<String>,
    /// What the line counts.
    pub(crate) measure: Measure,
}

/// What a line counts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Measure {
    /// The checks of these groups.
    Groups(Vec<PlanGroup>),
    /// Each repository's report: whether it is current and does not differ
    /// from the imposed set.
    Adoption,
    /// The rules of the `[[matrix.row]]` with this title.
    Row(String),
    /// Nothing, for this reason.
    Nothing(String),
}

/// A group that a line counts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PlanGroup {
    /// The group's path.
    pub(crate) id: String,
    /// The line of the config that names it, from 1.
    pub(crate) line: usize,
}

/// Repositories that the page leaves out for one reason.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub struct LeftOut {
    /// The repositories' names, in the config's order.
    pub repositories: Vec<String>,
    /// Why the page leaves them out, as the config gives it.
    pub reason: String,
}

/// Reads the `[rollup]` and `[[left_out]]` tables of `text`, whose page
/// covers the repositories `covered`, in lower case. `rows` are the rows a v3
/// config names, and `None` for a v2 config, which has none. `left_out_private`
/// is what [`private_of`] read of the same text.
///
/// # Errors
///
/// Returns an invalid config at the table's line when a line has no name,
/// repeats another line's name, does not name exactly one thing to count, or
/// names a row that no `[[matrix.row]]` has the title of, and when a left-out entry that is not private has no reason or
/// names no repository;
/// and at the repository's line when a left-out repository is not
/// `owner/repo`, is named twice or is one the page covers.
pub(super) fn plan(
    text: &str,
    file: RollUpFileV3,
    rows: Option<&[NamedRow]>,
    left_out: Vec<Spanned<LeftOutFile>>,
    left_out_private: Option<u64>,
    covered: &BTreeSet<String>,
) -> Result<RollUpPlan, ConfigProblem> {
    let mut languages = Lines::new(text, "[[rollup.language]]", "groups or not_measured");
    for spanned in file.language {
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
    let mut concerns = Lines::new(
        text,
        "[[rollup.concern]]",
        if rows.is_some() {
            "groups, adoption = true, row or not_measured"
        } else {
            "groups, adoption = true or not_measured"
        },
    );
    for spanned in file.concern {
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
    Ok(RollUpPlan {
        languages: languages.read,
        concerns: concerns.read,
        left_out: left_out_of(text, left_out, covered)?,
        left_out_private,
    })
}

/// The keys of which a line names one.
#[derive(Default)]
struct Counted {
    groups: Option<Vec<Spanned<String>>>,
    adoption: bool,
    row: Option<String>,
    not_measured: Option<String>,
}

/// The lines of one roll-up as they are read.
struct Lines<'a> {
    text: &'a str,
    /// The table's name, for a refusal.
    table: &'static str,
    /// The keys of which a line names one, for a refusal.
    keys: &'static str,
    read: Vec<PlanLine>,
}

impl<'a> Lines<'a> {
    const fn new(text: &'a str, table: &'static str, keys: &'static str) -> Self {
        Self {
            text,
            table,
            keys,
            read: Vec::new(),
        }
    }

    /// Reads the line whose table starts at the byte `at`.
    fn add(
        &mut self,
        at: usize,
        name: String,
        detail: Option<String>,
        counted: Counted,
    ) -> Result<(), ConfigProblem> {
        let table = self.table;
        let refused =
            |message: String| ConfigProblem::invalid(Some(line_of(self.text, at)), message);
        if name.trim().is_empty() {
            return Err(refused(format!("a {table} has an empty name")));
        }
        if self.read.iter().any(|line| line.name == name) {
            return Err(refused(format!("two {table} tables are named {name:?}")));
        }
        let Counted {
            groups,
            adoption,
            row,
            not_measured,
        } = counted;
        let measure = match (groups, adoption, row, not_measured) {
            (Some(groups), false, None, None) if !groups.is_empty() => Measure::Groups(
                groups
                    .into_iter()
                    .map(|group| PlanGroup {
                        line: line_of(self.text, group.span().start),
                        id: group.into_inner(),
                    })
                    .collect(),
            ),
            (Some(_), false, None, None) => {
                return Err(refused(format!("{table} {name:?} names no group")));
            }
            (None, true, None, None) => Measure::Adoption,
            (None, false, Some(row), None) => Measure::Row(row),
            (None, false, None, Some(reason)) if !reason.trim().is_empty() => {
                Measure::Nothing(reason)
            }
            (None, false, None, Some(_)) => {
                return Err(refused(format!(
                    "{table} {name:?} has an empty not_measured, which says why nothing measures it"
                )));
            }
            _ => {
                return Err(refused(format!(
                    "{table} {name:?} must name exactly one of {}",
                    self.keys
                )));
            }
        };
        self.read.push(PlanLine {
            name,
            detail,
            measure,
        });
        Ok(())
    }
}

/// The keys that a `[[left_out]]` may hold.
const LEFT_OUT_KEYS: [&str; 3] = ["private", "repositories", "reason"];

/// The largest `private` that the built page reads exactly, which is
/// JavaScript's `Number.MAX_SAFE_INTEGER`.
const MAX_PRIVATE: u64 = 9_007_199_254_740_991;

/// Reads the number of the `[[left_out]]` table of `text` that has
/// `private`, or `None` when no table has it. A text that is not TOML also
/// gives `None`, and the typed read refuses it.
///
/// It runs before the typed read, whose refusals print the key or value
/// they refuse. A key or a value of a `[[left_out]]` may be a private
/// repository's name, also when a key such as `private` is misspelled, so no
/// refusal of this function prints any key or value of the entry.
///
/// # Errors
///
/// Returns an invalid config at its line when `left_out` is not an array
/// or one of its items is not a table, at the table's line when a table has a key
/// other than `private`, `repositories` and `reason`, when a table has
/// `private` and any other key, when `private` is not a whole number from 1
/// to 9007199254740991, and when an earlier table has `private` too.
pub(super) fn private_of(text: &str) -> Result<Option<u64>, ConfigProblem> {
    let Ok(config) = DeTable::parse(text) else {
        return Ok(None);
    };
    let Some(left_out) = config.get_ref().get("left_out") else {
        return Ok(None);
    };
    let Some(entries) = left_out.get_ref().as_array() else {
        return Err(ConfigProblem::invalid(
            Some(line_of(text, left_out.span().start)),
            "left_out is not a list of tables; write each as a [[left_out]] table, because this refusal prints none of its text"
                .to_owned(),
        ));
    };
    let mut read = None;
    for spanned in entries.iter() {
        let entry = spanned.get_ref();
        let refused = |message: String| {
            ConfigProblem::invalid(Some(line_of(text, spanned.span().start)), message)
        };
        if entry.as_table().is_none() {
            return Err(refused(
                "an item of left_out is not a table; write each as a [[left_out]] table, because this refusal prints none of the item"
                    .to_owned(),
            ));
        }
        let unknown = entry.as_table().is_some_and(|table| {
            table
                .keys()
                .any(|key| !LEFT_OUT_KEYS.contains(&key.get_ref().as_ref()))
        });
        let Some(private) = entry.get("private") else {
            if unknown {
                return Err(refused(
                    "a [[left_out]] has a key that is not private, repositories or reason; check the spelling of each key, because this refusal prints none of the entry's keys or values"
                        .to_owned(),
                ));
            }
            continue;
        };
        let named = entry.get("repositories").is_some();
        let keys = match (named, entry.get("reason").is_some()) {
            (true, true) => Some("private, repositories and reason"),
            (true, false) => Some("private and repositories"),
            (false, true) => Some("private and reason"),
            (false, false) => unknown.then_some("private and another key"),
        };
        if let Some(keys) = keys {
            return Err(refused(format!(
                "a [[left_out]] has {keys}, which cannot be together; keep only private for repositories that the page must not name, or remove private and give repositories and reason"
            )));
        }
        let number = whole_number(private.get_ref())
            .filter(|number| (1..=MAX_PRIVATE).contains(number))
            .ok_or_else(|| {
                refused(format!(
                    "the private of a [[left_out]] must be a whole number from 1 to {MAX_PRIVATE}, which says how many private repositories the page leaves out"
                ))
            })?;
        if read.replace(number).is_some() {
            return Err(refused(
                "two [[left_out]] tables have private, and only one may; add their numbers together in one of them"
                    .to_owned(),
            ));
        }
    }
    Ok(read)
}

/// Returns `value` when it is a whole number that is not negative.
fn whole_number(value: &DeValue<'_>) -> Option<u64> {
    let number = value.as_integer()?;
    u64::from_str_radix(number.as_str(), number.radix()).ok()
}

/// Reads the `[[left_out]]` tables that name their repositories, as
/// [`plan`] says.
fn left_out_of(
    text: &str,
    entries: Vec<Spanned<LeftOutFile>>,
    covered: &BTreeSet<String>,
) -> Result<Vec<LeftOut>, ConfigProblem> {
    let mut seen = BTreeSet::new();
    entries
        .into_iter()
        .filter(|spanned| spanned.get_ref().private.is_none())
        .map(|spanned| {
            let start = spanned.span().start;
            let refused = |at: usize, message: String| {
                ConfigProblem::invalid(Some(line_of(text, at)), message)
            };
            let entry = spanned.into_inner();
            let Some(repositories) = entry.repositories else {
                return Err(refused(
                    start,
                    "a [[left_out]] has neither private nor repositories; give repositories and reason, or only private for repositories that the page must not name"
                        .to_owned(),
                ));
            };
            let Some(reason) = entry.reason else {
                return Err(refused(
                    start,
                    "a [[left_out]] names repositories and no reason; add a reason, which the page shows"
                        .to_owned(),
                ));
            };
            if reason.trim().is_empty() {
                return Err(refused(
                    start,
                    "a [[left_out]] has an empty reason".to_owned(),
                ));
            }
            if repositories.is_empty() {
                return Err(refused(
                    start,
                    "a [[left_out]] names no repository".to_owned(),
                ));
            }
            let repositories = repositories
                .into_iter()
                .map(|repository| {
                    let at = repository.span().start;
                    let name = RepositoryName::parse(repository.get_ref()).ok_or_else(|| {
                        refused(
                            at,
                            format!(
                                "left-out repository {:?} is not a name of the form owner/repo",
                                repository.get_ref()
                            ),
                        )
                    })?;
                    // GitHub names differ only in case for one repository.
                    let lower = name.to_string().to_ascii_lowercase();
                    if covered.contains(&lower) {
                        return Err(refused(
                            at,
                            format!("repository {name} is left out and is in [[repositories]] too"),
                        ));
                    }
                    if !seen.insert(lower) {
                        return Err(refused(at, format!("repository {name} is left out twice")));
                    }
                    Ok(name.to_string())
                })
                .collect::<Result<Vec<_>, _>>()?;
            Ok(LeftOut {
                repositories,
                reason,
            })
        })
        .collect()
}

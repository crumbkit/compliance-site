//! What `compliance-site/config/v3` adds to v2: the rows of the matrix that
//! the config names itself. A `[[matrix.row]]` has a title and picks its
//! rules by path, each with a sentence that says what the rule asks for, so a
//! row can hold rules of several standards and groups. A line of
//! `[[rollup.concern]]` can count such a row.

use schemars::JsonSchema;
use serde::Deserialize;
use toml::Spanned;

use super::{ConfigProblem, Imposed, line_of};
use crate::compliance::report::RuleSource;

#[cfg(test)]
mod tests;

/// One row of the matrix, as a person writes it.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(rename = "MatrixRow")]
pub(super) struct RowFile {
    /// The row's title, such as `Wire types and schemas`, which no other row
    /// has.
    title: String,
    /// The rules the row stands for, in the order the page lists them.
    #[schemars(with = "Vec<RowRuleFile>", length(min = 1))]
    rules: Vec<Spanned<RowRuleFile>>,
}

/// One rule of a row, as a person writes it.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(rename = "RowRule")]
struct RowRuleFile {
    /// The rule's full path, such as `/rules/rust-standards/SVC-3`.
    path: String,
    /// What the rule asks for, as one sentence for people.
    sentence: String,
}

/// A row of the matrix that the config names.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct NamedRow {
    /// The row's title.
    pub(crate) title: String,
    /// The rules the row stands for, in the config's order.
    pub(crate) rules: Vec<NamedRule>,
}

/// One rule of a [`NamedRow`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct NamedRule {
    /// The rule's path.
    pub(crate) path: String,
    /// What it asks for, for people.
    pub(crate) sentence: String,
}

/// Reads the `[[matrix.row]]` tables of `text`, a config whose imposed set is
/// `imposed`.
///
/// # Errors
///
/// Returns an invalid config at the row's line when its title is empty or
/// another row's, or it names no rule, and at the rule's line when a rule has
/// no full path or no sentence, is named twice in the row, or is in trial,
/// because no count holds a rule in trial.
pub(super) fn read(
    text: &str,
    rows: Vec<Spanned<RowFile>>,
    imposed: &Imposed,
) -> Result<Vec<NamedRow>, ConfigProblem> {
    let mut read: Vec<NamedRow> = Vec::with_capacity(rows.len());
    for spanned in rows {
        let refused =
            |at: usize, message: String| ConfigProblem::invalid(Some(line_of(text, at)), message);
        let start = spanned.span().start;
        let RowFile { title, rules } = spanned.into_inner();
        if title.trim().is_empty() {
            return Err(refused(
                start,
                "a [[matrix.row]] has an empty title".to_owned(),
            ));
        }
        if read.iter().any(|row| row.title == title) {
            return Err(refused(
                start,
                format!("two [[matrix.row]] tables have the title {title:?}"),
            ));
        }
        if rules.is_empty() {
            return Err(refused(
                start,
                format!("[[matrix.row]] {title:?} names no rule"),
            ));
        }
        let mut named: Vec<NamedRule> = Vec::with_capacity(rules.len());
        for spanned in rules {
            let at = spanned.span().start;
            let RowRuleFile { path, sentence } = spanned.into_inner();
            let problem = if !path.starts_with('/') {
                "which is not a full path, such as /rules/rust-standards/SVC-3"
            } else if sentence.trim().is_empty() {
                "whose sentence is empty"
            } else if named.iter().any(|rule| rule.path == path) {
                "twice"
            } else if imposed.in_trial(&path, Some(RuleSource::Imposed)) {
                "which is in trial, and no count holds a rule in trial"
            } else {
                named.push(NamedRule { path, sentence });
                continue;
            };
            return Err(refused(
                at,
                format!("[[matrix.row]] {title:?} names the rule {path:?} {problem}"),
            ));
        }
        read.push(NamedRow {
            title,
            rules: named,
        });
    }
    Ok(read)
}

//! What the build does with a rule's checker: the section its kind places
//! the rule in, and a warning for each value of a rule that Board's v3
//! schema does not list, such as a checker kind or a quote, a `kind` or a
//! `show`. A report that gives a rule an unknown checker kind describes its
//! row as written, and the first report that holds a rule describes its
//! row. The build still succeeds; each warning names the rule, the
//! repository whose report gave the value, the field, the value and what
//! that report alone would do with the rule.

use super::super::super::report::checker::{CheckKind, Checker};
use super::super::super::report::{Report, Target};
use super::super::{BuildWarning, Section, VALUE_UNKNOWN};

/// Returns the section of a rule whose checker is `checker`, which applies
/// to `targets`. A pattern rule that reaches no file, only a body such as a
/// pull request's, is one the report lists as written, and so is a rule
/// whose checker kind the build does not know.
pub(super) fn section_of(checker: Option<&Checker>, targets: &[Target]) -> Section {
    match checker.map(|checker| &checker.check) {
        Some(CheckKind::Budget | CheckKind::Version) => Section::Measured,
        Some(CheckKind::Pattern | CheckKind::Tree | CheckKind::Exists | CheckKind::Contains)
            if targets.contains(&Target::File) =>
        {
            Section::Measured
        }
        Some(CheckKind::Zero) => Section::Zero,
        Some(
            CheckKind::Pattern
            | CheckKind::Tree
            | CheckKind::Exists
            | CheckKind::Contains
            | CheckKind::Judged
            | CheckKind::Unknown(_),
        )
        | None => Section::Written,
    }
}

/// Returns a warning for each value of each rule of `reports` that the build
/// does not know, in the order of `reports` and their rules.
pub(super) fn warnings(reports: &[&Report]) -> Vec<BuildWarning> {
    let mut warnings = Vec::new();
    for report in reports {
        let repository = &report.repository.name;
        for rule in &report.rules {
            for (field, value) in rule.unknown_values() {
                warnings.push(BuildWarning {
                    code: VALUE_UNKNOWN.to_owned(),
                    rule: Some(rule.id.clone()),
                    field: None,
                    reports: vec![repository.clone()],
                    message: format!(
                        "the report of {repository} gives the rule {} the {} {value}, which this build does not know; {}",
                        rule.id,
                        field.path(),
                        field.consequence()
                    ),
                });
            }
        }
    }
    warnings
}

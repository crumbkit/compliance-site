//! What the build reads of rules that no row holds: the states of a named
//! row's rules, a warning for each such rule that no report holds, and the
//! rules of a report that have no result.

use std::collections::BTreeSet;

use jiff::Timestamp;

use super::super::super::config::Config;
use super::super::super::joined::{self, NamedMatrixRow};
use super::super::super::report::{Report, RuleResult, RuleRow};
use super::super::super::state::{self, CellState};
use super::super::{BuildWarning, RULE_UNKNOWN, seconds_between};
use super::{Column, Read, RowKey};

/// Returns the state of `rule`, which `report` holds, at `built_at` with a
/// window of `window_s` seconds.
pub(super) fn state_in(
    report: &Report,
    rule: &RuleRow,
    built_at: Timestamp,
    window_s: u64,
) -> CellState {
    let found = state::of_result(rule.result);
    if seconds_between(report.generated, built_at) > window_s {
        state::in_stale_report(found)
    } else {
        found
    }
}

/// Returns the rows that `config` names, with the state of each rule in each
/// of `columns`.
pub(super) fn rows(
    config: &Config,
    columns: &[Column<'_>],
    built_at: Timestamp,
    window_s: u64,
) -> Vec<NamedMatrixRow> {
    joined::named(&config.matrix, |id| {
        columns
            .iter()
            .map(|column| named_rule_state(id, *column, built_at, window_s))
            .collect()
    })
}

/// Returns the state of the imposed rule `id` in `column`, as its cell would
/// read it if some report bound the rule.
fn named_rule_state(id: &str, column: Column<'_>, built_at: Timestamp, window_s: u64) -> CellState {
    match column {
        Column::Read(report) => report.imposed_rule(id).map_or(CellState::Absent, |rule| {
            state_in(report, rule, built_at, window_s)
        }),
        Column::Superseded(report) if report.imposed_rule(id).is_none() => CellState::Absent,
        Column::Superseded(_) | Column::Missing | Column::Older { .. } | Column::Invalid { .. } => {
            CellState::NotReadable
        }
    }
}

/// Returns a warning for each rule of a named row that no report holds, such
/// as a path spelled wrong. While a report is missing or cannot be read there
/// is none, because that report may hold the rule.
pub(super) fn unknown_rules(config: &Config, reads: &[Read]) -> Vec<BuildWarning> {
    let Ok(reports) = reads
        .iter()
        .map(|read| read.report.as_ref())
        .collect::<Result<Vec<&Report>, _>>()
    else {
        return Vec::new();
    };
    config
        .matrix
        .rows
        .iter()
        .flat_map(|row| row.rules.iter().map(move |rule| (row, rule)))
        .filter(|(_, rule)| {
            reports
                .iter()
                .all(|report| report.imposed_rule(&rule.path).is_none())
        })
        .map(|(row, rule)| BuildWarning {
            code: RULE_UNKNOWN.to_owned(),
            rule: Some(rule.path.clone()),
            field: None,
            reports: Vec::new(),
            message: format!(
                "the row {:?} names the rule {}, which no report holds; check its path in the config",
                row.title, rule.path
            ),
        })
        .collect()
}

/// Returns the rules of `report` that are `not_reported` there and in
/// `unreported`, the rules without a row, each once in the order of their ids.
pub(super) fn without_result(report: &Report, unreported: &BTreeSet<RowKey>) -> Vec<String> {
    report
        .rules
        .iter()
        .filter(|rule| rule.result == RuleResult::NotReported)
        .filter(|rule| unreported.contains(&(rule.id.clone(), Some(rule.source))))
        .map(|rule| rule.id.clone())
        .collect::<BTreeSet<String>>()
        .into_iter()
        .collect()
}

//! The groups of rules, such as `rust` and `server`, and the state each
//! rolls up to in each repository.
//!
//! A group's members are the imposed rows whose `groups` name it, which
//! the build has merged from every report's rules, so a rule such as
//! `rust-server` counts in both `rust` and `server`, and the suite rows
//! whose `groups` name it, from each report's `suites[].groups`. A
//! failing suite run turns its group failing, and a suite with no run turns
//! it stale. A rule the repository does not report, opts out of or
//! declares not applicable takes no part in the state, as in trew's own
//! report, and the report still counts it. A group whose members reach a
//! repository only as such rules reads `not_reached` there, as trew reads
//! it: a member's cell says so, or, for a rule no report measures and so no
//! row holds, the group's counts in the repository's report. A
//! repository's own
//! rules are left out, even its copy of an imposed rule, which Board never
//! measures: drift sits beside a state and never changes one. The build
//! recomputes each roll-up from the cells, worst first, because a
//! cell turns stale only at the build's time. It keeps the counts each
//! report gave the group.
//!
//! A trial member stays in `members` and takes no part in the state, so a
//! cell whose reaching members are all in trial reads absent. A group with
//! a trial member gives each of its cells `trial_counts`, the states of its
//! trial members' cells there.

use std::collections::BTreeMap;

use schemars::JsonSchema;
use serde::Serialize;

use super::document::{Row, Section, StateCounts};
use super::report::{Report, ResultCounts, RuleSource, SuiteCounts};
use super::state::CellState;

/// One group of rules and its roll-up in each repository.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub struct Group {
    /// The group's path, such as `/rules/groups/rust`.
    pub id: String,
    /// The group's name for people, or its path when no report names it.
    pub title: String,
    /// The ids of the imposed rules and the suites in the group, by path.
    pub members: Vec<String>,
    /// The group's roll-up in each repository, in the order of the
    /// document's `repositories`.
    pub cells: Vec<GroupCell>,
}

/// What one group reads in one repository, worst first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum GroupState {
    /// A member is failing.
    Failing,
    /// A member is stale.
    Stale,
    /// A member cannot be judged.
    NotReadable,
    /// The measured members are current.
    Current,
    /// The members that reach the repository are written rules.
    Written,
    /// The members reach the repository, and none is measured there: each
    /// is not reported, opted out or not applicable.
    NotReached,
    /// No member reaches the repository, or only members in trial do.
    Absent,
}

impl GroupState {
    /// Returns the group state a member's `state` gives, or `None` for a
    /// state that takes no part in a group's: not reported, opted out, not
    /// applicable and absent.
    const fn of_member(state: CellState) -> Option<Self> {
        match state {
            CellState::Failing => Some(Self::Failing),
            CellState::Stale => Some(Self::Stale),
            CellState::NotReadable => Some(Self::NotReadable),
            CellState::Current => Some(Self::Current),
            CellState::Written => Some(Self::Written),
            CellState::NotReported
            | CellState::OptedOut
            | CellState::NotApplicable
            | CellState::Absent => None,
        }
    }
}

/// Whether a member's `state` says it reaches the repository unmeasured.
const fn unmeasured(state: CellState) -> bool {
    matches!(
        state,
        CellState::NotReported | CellState::OptedOut | CellState::NotApplicable
    )
}

/// One group's roll-up in one repository.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub struct GroupCell {
    /// The repository's name.
    pub repository: String,
    /// The worst state of the members' cells in this repository, leaving
    /// out the members in trial and the rules the repository does not
    /// report, opts out of or declares not applicable; `not_reached` when
    /// only such rules reach it, and `absent` when no member does or only
    /// members in trial do.
    pub state: GroupState,
    /// How many of the group's members found each result, as the
    /// repository's report counted them; null when the report holds no
    /// such group.
    pub counts: Option<ResultCounts>,
    /// How many of the group's member suites passed, failed and had no run,
    /// as the repository's report counted them; null when the report holds
    /// no such group.
    pub suites: Option<SuiteCounts>,
    /// How many of the group's trial members' cells in this repository read
    /// each state; absent when no member of the group is in trial.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub trial_counts: Option<StateCounts>,
}

/// Returns each group that `reports` name, by path, with its roll-up over
/// the cells of `rows` in each of `repositories`. `reports` holds the
/// readable report of each repository, or `None`, in the same order.
pub(crate) fn roll_up(
    repositories: &[String],
    reports: &[Option<&Report>],
    rows: &[Row],
) -> Vec<Group> {
    let mut titles: BTreeMap<&str, &str> = BTreeMap::new();
    // Each group's imposed rows and suite rows by path. Rows are keyed by
    // path and source, so a path has one imposed row, and a suite's path
    // is never a rule's.
    let mut members: BTreeMap<&str, BTreeMap<&str, &Row>> = BTreeMap::new();
    for report in reports.iter().flatten() {
        for group in &report.groups {
            titles.entry(&group.id).or_insert(&group.title);
            members.entry(&group.id).or_default();
        }
    }
    for row in rows
        .iter()
        .filter(|row| row.source == Some(RuleSource::Imposed) || row.section == Section::Suite)
    {
        for group in &row.groups {
            members.entry(group).or_default().insert(&row.id, row);
        }
    }
    members
        .into_iter()
        .map(|(id, rules)| {
            let cells = repositories
                .iter()
                .zip(reports)
                .enumerate()
                .map(|(column, (repository, report))| {
                    let counted: Vec<CellState> = rules
                        .values()
                        .filter(|row| !row.trial)
                        .filter_map(|row| row.cells.get(column))
                        .map(|cell| cell.state)
                        .collect();
                    let trial_counts = rules.values().any(|row| row.trial).then(|| {
                        let mut counts = StateCounts::default();
                        for cell in rules
                            .values()
                            .filter(|row| row.trial)
                            .filter_map(|row| row.cells.get(column))
                        {
                            counts.add(cell.state);
                        }
                        counts
                    });
                    let row =
                        report.and_then(|report| report.groups.iter().find(|group| group.id == id));
                    let state = counted
                        .iter()
                        .filter_map(|state| GroupState::of_member(*state))
                        .min()
                        .unwrap_or_else(|| {
                            if counted.iter().any(|state| unmeasured(*state))
                                || row.is_some_and(|group| {
                                    hidden(group.counts.into(), rules.values(), column)
                                })
                            {
                                GroupState::NotReached
                            } else {
                                GroupState::Absent
                            }
                        });
                    GroupCell {
                        repository: repository.clone(),
                        state,
                        trial_counts,
                        counts: row.map(|group| group.counts.into()),
                        suites: row.map(|group| group.suites),
                    }
                })
                .collect();
            Group {
                id: id.to_owned(),
                title: titles.get(id).map_or(id, |title| *title).to_owned(),
                members: rules.into_keys().map(str::to_owned).collect(),
                cells,
            }
        })
        .collect()
}

/// Whether the repository's report counts more of the group's rules as not
/// reported, opted out or not applicable than the group's rows hold there:
/// the rest are rules no report measures, which draw no row.
fn hidden<'a>(
    counts: ResultCounts,
    rows: impl Iterator<Item = &'a &'a Row>,
    column: usize,
) -> bool {
    let drawn = rows
        .filter_map(|row| row.cells.get(column))
        .filter(|cell| unmeasured(cell.state))
        .count();
    let counted = counts.not_reported + counts.opted_out + counts.not_applicable;
    usize::try_from(counted).map_or(true, |counted| counted > drawn)
}

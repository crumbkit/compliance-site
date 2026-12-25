//! The summary's roll-ups: how each repository stands on each line of the
//! config's `[rollup]` tables and on the line of its kind.
//!
//! A repository's state on a line is the worst of the cells the line counts
//! there. A failing cell and one that cannot be read make it failing, a
//! stale one and a not reported one make it stale, and a repository whose
//! counted cells are current apart from at least one opted-out rule is
//! opted out. A cell that reads written, not applicable or absent takes no
//! part, so a repository with no other cell is not counted on the line.
//! Rows in trial are left out, as from every count.
//!
//! A repository with no readable report is failing on the line of its kind
//! and on each concern. A language counts it only where a report from a run
//! older than its newest one held a rule of the language, because without a
//! report nothing says which languages it uses.
//!
//! A concern that counts a `[[matrix.row]]` reads the row's rules as the row
//! does, so a rule with no check bound makes a repository stale on it.
//!
//! The adoption line judges the report itself: a current report that does
//! not differ from the imposed set is compliant, an old one and one that
//! read another commit of the set are stale, and one with any other
//! difference is failing.
//!
//! [`check`] refuses a config whose line names a group that no report
//! carries, before anything is built.

use std::collections::BTreeSet;

use schemars::JsonSchema;
use serde::Serialize;

pub use super::config::rollup::{Kind, LeftOut};
use super::config::rollup::{Measure, PlanLine, RollUpPlan};
use super::config::{ConfigProblem, ProblemKind, Repository};
use super::document::{ReportState, RepositoryColumn, Row, Section};
use super::joined::{self, NamedMatrixRow};
use super::report::{Report, RuleSource};
use super::state::CellState;

/// The summary's roll-ups, each by its lines in the order the page lists
/// them.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub struct RollUps {
    /// By language, in the config's order.
    pub languages: Vec<RollUpLine>,
    /// By kind of repository, leaving out a kind that no repository has.
    pub kinds: Vec<KindLine>,
    /// By configuration concern, in the config's order.
    pub concerns: Vec<RollUpLine>,
}

/// One language or one configuration concern.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub struct RollUpLine {
    /// The line's name, from the config.
    pub name: String,
    /// What measures it, for people, from the config; null when the config
    /// says nothing.
    pub detail: Option<String>,
    /// What the line counts.
    pub measure: LineMeasure,
    /// The paths of the groups whose rules and suites the line counts; empty
    /// unless `measure` is `groups`.
    pub groups: Vec<String>,
    /// The title of the row in `named_rows` whose rules the line counts;
    /// absent unless `measure` is `row`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub row: Option<String>,
    /// Why nothing measures the line, from the config; null unless `measure`
    /// is `nothing`.
    pub reason: Option<String>,
    /// Each repository's state on the line, in the order of the document's
    /// `repositories`; empty when `measure` is `nothing`.
    pub cells: Vec<LineCell>,
}

/// What a line of a roll-up counts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum LineMeasure {
    /// The rules and suites of the line's groups.
    Groups,
    /// Each repository's report: whether it is current and does not differ
    /// from the imposed set.
    Adoption,
    /// The rules of the line's `row`.
    Row,
    /// Nothing, for the line's `reason`.
    Nothing,
}

/// One kind of repository. The line counts every rule and suite of each
/// repository of the kind.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub struct KindLine {
    /// The kind.
    pub kind: Kind,
    /// Each repository's state on the line, in the order of the document's
    /// `repositories`; `not_counted` for a repository of another kind.
    pub cells: Vec<LineCell>,
}

/// A repository's state on one line.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub struct LineCell {
    /// The repository's name.
    pub repository: String,
    /// Its state on the line.
    pub state: LineState,
}

/// What a repository reads on a line, worst first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum LineState {
    /// A check fails or cannot be read, or the repository has no report.
    Failing,
    /// No check fails, and one is stale or not reported.
    Stale,
    /// Every check is current except rules the repository opted out of.
    OptedOut,
    /// Every check is current.
    Compliant,
    /// The line counts no check of the repository.
    NotCounted,
}

impl LineState {
    /// Returns the state a cell of `state` gives, or `None` for one that
    /// takes no part.
    const fn of_cell(state: CellState) -> Option<Self> {
        match state {
            CellState::Failing | CellState::NotReadable => Some(Self::Failing),
            CellState::Stale | CellState::NotReported => Some(Self::Stale),
            CellState::OptedOut => Some(Self::OptedOut),
            CellState::Current => Some(Self::Compliant),
            CellState::Written | CellState::NotApplicable | CellState::Absent => None,
        }
    }

    /// Returns the worst state that `cells` give.
    fn of_cells(cells: impl IntoIterator<Item = CellState>) -> Self {
        cells
            .into_iter()
            .filter_map(Self::of_cell)
            .min()
            .unwrap_or(Self::NotCounted)
    }
}

/// Where a repository's report comes from: the artifact of a workflow's
/// newest run on a branch.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub struct ReportSource {
    /// The workflow's file name, such as `ci.yml`.
    pub workflow: String,
    /// The artifact's name, such as `compliance`.
    pub artifact: String,
    /// The branch, such as `main`.
    pub branch: String,
}

/// Checks the groups that the lines of `plan` name against `reports`, the
/// reports the build read. `whole` says every repository's report was read;
/// otherwise the one that is missing may carry the group, and no group is
/// refused.
///
/// # Errors
///
/// Returns a [`ProblemKind::GroupUnknown`] problem at the group's line when
/// no report carries it.
pub(crate) fn check(
    plan: &RollUpPlan,
    reports: &[&Report],
    whole: bool,
) -> Result<(), ConfigProblem> {
    if !whole {
        return Ok(());
    }
    let carried = joined::carried(reports);
    let lines = plan
        .languages
        .iter()
        .map(|line| ("[[rollup.language]]", line))
        .chain(
            plan.concerns
                .iter()
                .map(|line| ("[[rollup.concern]]", line)),
        );
    for (table, line) in lines {
        let Measure::Groups(groups) = &line.measure else {
            continue;
        };
        if let Some(group) = groups
            .iter()
            .find(|group| !carried.contains(group.id.as_str()))
        {
            return Err(ConfigProblem {
                kind: ProblemKind::GroupUnknown {
                    group: group.id.clone(),
                },
                line: Some(group.line),
                message: format!(
                    "{table} {:?} names {}, which no report carries",
                    line.name, group.id
                ),
            });
        }
    }
    Ok(())
}

/// What a roll-up reads of one repository beside its cells.
#[derive(Clone, Copy)]
struct Place<'a> {
    /// The repository's place in each row's cells.
    index: usize,
    column: &'a RepositoryColumn,
    kind: Option<Kind>,
    /// Whether the report beside the repository's fetch record came from a
    /// run older than its newest one, so its cells still say which rules the
    /// repository holds.
    superseded: bool,
}

impl Place<'_> {
    /// Whether the build read the repository's report.
    const fn read(&self) -> bool {
        matches!(
            self.column.report,
            ReportState::Current | ReportState::Stale
        )
    }

    /// Returns the states of the repository's cells in `rows`.
    fn states<'r>(&self, rows: &'r [&Row]) -> impl Iterator<Item = CellState> + use<'r> {
        let index = self.index;
        rows.iter()
            .filter_map(move |row| row.cells.get(index))
            .map(|cell| cell.state)
    }

    /// Returns the state the adoption line gives the repository. `trial`
    /// tells a rule in trial, whose drift no count holds.
    fn adoption(&self, trial: &BTreeSet<&str>) -> LineState {
        let drift = match (self.column.report, &self.column.drift) {
            (ReportState::Current | ReportState::Stale, Some(drift)) => drift,
            _ => return LineState::Failing,
        };
        let behind = drift.behind == Some(true);
        if drift.count_outside(|id| trial.contains(id)) > usize::from(behind) {
            LineState::Failing
        } else if behind || self.column.report == ReportState::Stale {
            LineState::Stale
        } else {
            LineState::Compliant
        }
    }
}

/// Returns the roll-ups `plan` asks for over `rows`. `configured`, `columns`
/// and `superseded` describe the repositories in the same order as each
/// row's cells; `superseded` says which hold a report older than their
/// newest run. `named` are the rows that a concern may count.
pub(crate) fn roll_up(
    plan: &RollUpPlan,
    configured: &[Repository],
    columns: &[RepositoryColumn],
    superseded: &[bool],
    rows: &[Row],
    named: &[NamedMatrixRow],
) -> RollUps {
    let places: Vec<Place<'_>> = configured
        .iter()
        .zip(columns)
        .zip(superseded)
        .enumerate()
        .map(|(index, ((repository, column), superseded))| Place {
            index,
            column,
            kind: repository.kind,
            superseded: *superseded,
        })
        .collect();
    let counted: Vec<&Row> = rows.iter().filter(|row| !row.trial).collect();
    let trial: BTreeSet<&str> = rows
        .iter()
        .filter(|row| row.trial)
        .map(|row| row.id.as_str())
        .collect();
    let cells = |state: &dyn Fn(&Place<'_>) -> LineState| -> Vec<LineCell> {
        places
            .iter()
            .map(|place| LineCell {
                repository: place.column.name.clone(),
                state: state(place),
            })
            .collect()
    };
    let line = |line: &PlanLine, unread: &dyn Fn(&Place<'_>) -> Option<LineState>| {
        let groups: Vec<String> = match &line.measure {
            Measure::Groups(groups) => groups.iter().map(|group| group.id.clone()).collect(),
            Measure::Adoption | Measure::Row(_) | Measure::Nothing(_) => Vec::new(),
        };
        let (measure, reason, cells) = match &line.measure {
            Measure::Groups(_) => {
                let members: Vec<&Row> = counted
                    .iter()
                    .copied()
                    .filter(|row| in_groups(row, &groups))
                    .collect();
                let cells = cells(&|place| {
                    unread(place).unwrap_or_else(|| LineState::of_cells(place.states(&members)))
                });
                (LineMeasure::Groups, None, cells)
            }
            Measure::Adoption => (
                LineMeasure::Adoption,
                None,
                cells(&|place| place.adoption(&trial)),
            ),
            Measure::Row(title) => {
                let rules = named
                    .iter()
                    .find(|row| row.title == *title)
                    .map_or(&[][..], |row| row.rules.as_slice());
                let cells = cells(&|place| {
                    unread(place).unwrap_or_else(|| {
                        LineState::of_cells(joined::in_column(rules, place.index))
                    })
                });
                (LineMeasure::Row, None, cells)
            }
            Measure::Nothing(reason) => (LineMeasure::Nothing, Some(reason.clone()), Vec::new()),
        };
        RollUpLine {
            name: line.name.clone(),
            detail: line.detail.clone(),
            measure,
            groups,
            row: match &line.measure {
                Measure::Row(title) => Some(title.clone()),
                Measure::Groups(_) | Measure::Adoption | Measure::Nothing(_) => None,
            },
            reason,
            cells,
        }
    };
    RollUps {
        languages: plan
            .languages
            .iter()
            .map(|each| {
                line(each, &|place| {
                    (!place.read() && !place.superseded).then_some(LineState::NotCounted)
                })
            })
            .collect(),
        kinds: Kind::ALL
            .into_iter()
            .filter(|kind| places.iter().any(|place| place.kind == Some(*kind)))
            .map(|kind| KindLine {
                kind,
                cells: cells(&|place| {
                    if place.kind != Some(kind) {
                        LineState::NotCounted
                    } else if place.read() {
                        LineState::of_cells(place.states(&counted))
                    } else {
                        LineState::Failing
                    }
                }),
            })
            .collect(),
        concerns: plan
            .concerns
            .iter()
            .map(|each| line(each, &|place| (!place.read()).then_some(LineState::Failing)))
            .collect(),
    }
}

/// Whether `row` is a member of one of `groups`: an imposed rule or a suite,
/// as for a group's own roll-up.
fn in_groups(row: &Row, groups: &[String]) -> bool {
    (row.source == Some(RuleSource::Imposed) || row.section == Section::Suite)
        && row.groups.iter().any(|group| groups.contains(group))
}

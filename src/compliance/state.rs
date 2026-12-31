//! The state table of 23 November: what each report result and suite run
//! reads as on the pages.
//!
//! - A budget or version rule reads failing when it is over or behind,
//!   and current when it is within.
//! - A pattern, tree, exists or contains rule reads failing when it is
//!   `matched`, `over`, `unlinked`, `missing` or `lacking`, and current
//!   when it is within.
//! - A zero rule reads current at `zero`, stale at `stale` and `no_run`,
//!   and failing at `not_zero` and `missing_measure`.
//! - A rule this Board does not measure reads written.
//! - A written rule that trew judges from a CI result or a recorded review
//!   reads current at `within`, and stale at `no_run`, when neither is
//!   recorded, and at `stale`, when its review is out of date.
//! - `unmeasured`, an `unreadable` rule and a result this build does not
//!   know read not readable.
//! - trew's `not_reported`, `opted_out` and `not_applicable` read not
//!   reported, opted out and not applicable. Not reported counts like stale
//!   and ranks after it; opted out and not applicable rank after written and
//!   no headline counts them.
//! - A suite reads failing when its newest clean full run failed a case,
//!   stale when it has no such run or the run is older than the config's
//!   `stale_after_days` at the build's time, and current otherwise.
//!
//! Commits since a run never make a check stale, as answered on 23 November:
//! they are shown beside the state.

use schemars::JsonSchema;
use serde::Serialize;

use super::report::{Outcome, RuleResult, SuiteRun};

/// What one cell reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum CellState {
    /// A budget is over, a pin is behind, a pattern matched, a doc is over
    /// its level or unlinked, a file is missing or lacks an expression, a
    /// measure is not 0, or the newest run failed a case.
    Failing,
    /// The report or the suite's newest clean run is older than the
    /// window, no clean run exists, or a written rule has no recorded result
    /// or an out-of-date review.
    Stale,
    /// trew's report lists the rule, of a profile the repository adopts, and
    /// nothing measures, binds or declares it.
    NotReported,
    /// The cell cannot be judged: the report holds a refusal, a result
    /// this build does not know, or a rule the repository holds itself.
    NotReadable,
    /// The rule is met, or the suite's newest clean run passed within the
    /// window.
    Current,
    /// The rule has no checker that a report measures.
    Written,
    /// The repository's standards.toml opts out of the rule, with a reason.
    OptedOut,
    /// The rule does not apply: standards.toml says so with a reason, or the
    /// map adopts no profile of the rule.
    NotApplicable,
    /// The rule or suite does not reach this repository.
    Absent,
}

impl CellState {
    /// Every state, worst first: the order in which a group's roll-up
    /// picks the state of its members.
    pub const WORST_FIRST: [Self; 9] = [
        Self::Failing,
        Self::Stale,
        Self::NotReported,
        Self::NotReadable,
        Self::Current,
        Self::Written,
        Self::OptedOut,
        Self::NotApplicable,
        Self::Absent,
    ];

    /// Returns the state's word, as the document spells it.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Failing => "failing",
            Self::Stale => "stale",
            Self::NotReported => "not_reported",
            Self::NotReadable => "not_readable",
            Self::Current => "current",
            Self::Written => "written",
            Self::OptedOut => "opted_out",
            Self::NotApplicable => "not_applicable",
            Self::Absent => "absent",
        }
    }
}

/// Returns the worst of `states`, by [`CellState::WORST_FIRST`], or
/// [`CellState::Absent`] when there are none.
pub(crate) fn worst(states: impl IntoIterator<Item = CellState>) -> CellState {
    // The enum's order is the worst-first order, so the least is the worst.
    states.into_iter().min().unwrap_or(CellState::Absent)
}

/// Returns the state of a rule whose report found `result`.
pub(crate) const fn of_result(result: RuleResult) -> CellState {
    match result {
        RuleResult::Within | RuleResult::Zero => CellState::Current,
        RuleResult::Over
        | RuleResult::Behind
        | RuleResult::NotZero
        | RuleResult::MissingMeasure
        | RuleResult::Matched
        | RuleResult::Unlinked
        | RuleResult::Missing
        | RuleResult::Lacking => CellState::Failing,
        RuleResult::Stale | RuleResult::NoRun => CellState::Stale,
        RuleResult::Written => CellState::Written,
        RuleResult::NotReported => CellState::NotReported,
        RuleResult::OptedOut => CellState::OptedOut,
        RuleResult::NotApplicable => CellState::NotApplicable,
        RuleResult::Unmeasured | RuleResult::Unreadable | RuleResult::Unknown => {
            CellState::NotReadable
        }
    }
}

/// Returns the state of a rule cell whose report is older than the window:
/// a current cell reads stale, and every other state stays, because a
/// failure the report found is still the newest fact, and a declaration or
/// a missing one does not age. A suite cell needs
/// no such step, because its run is never newer than its report, so the
/// run's own age already makes it stale.
pub(crate) const fn in_stale_report(state: CellState) -> CellState {
    match state {
        CellState::Current => CellState::Stale,
        other => other,
    }
}

/// Returns the state of a suite whose newest qualifying run is `run`, with
/// `code` the reason `runs.latest` refused, when the run is `age_s`
/// seconds old at the build's time and the window is `window_s` seconds.
pub(crate) fn of_suite(
    run: Option<&SuiteRun>,
    code: Option<&str>,
    age_s: Option<u64>,
    window_s: u64,
) -> CellState {
    if code.is_some() {
        return CellState::NotReadable;
    }
    let Some(run) = run else {
        return CellState::Stale;
    };
    match (&run.outcome, age_s) {
        (Outcome::Fail, _) => CellState::Failing,
        (Outcome::Pass, Some(age)) if age > window_s => CellState::Stale,
        (Outcome::Pass, Some(_)) => CellState::Current,
        // A passing run whose finish this build cannot read, or an outcome
        // it does not know.
        (Outcome::Pass, None) | (Outcome::Unknown(_), _) => CellState::NotReadable,
    }
}

//! What the build does with a suite's newest run: the run's age at the
//! build's time, and a warning for each value of a run that Board's v3
//! schema does not list, such as an outcome, or a `finished` text that the
//! build cannot read as a time. The build still succeeds; each warning
//! names the suite, the repository whose report gave the value, the field,
//! the value and what the suite's cell shows because of it.

use jiff::Timestamp;

use super::super::super::report::{Finished, Report, SuiteRun};
use super::super::{BuildWarning, VALUE_UNKNOWN, seconds_between};

/// Whole seconds from `run`'s finish to `built_at`, or `None` when there is
/// no run or its finish is not a time the build reads.
pub(super) fn age_s(run: Option<&SuiteRun>, built_at: Timestamp) -> Option<u64> {
    let finished = run?.finished.as_ref().and_then(Finished::at)?;
    Some(seconds_between(finished, built_at))
}

/// Returns a warning for each value of each suite run of `reports` that the
/// build does not know, in the order of `reports` and their suites.
pub(super) fn warnings(reports: &[&Report]) -> Vec<BuildWarning> {
    let mut warnings = Vec::new();
    for report in reports {
        let repository = &report.repository.name;
        for suite in &report.suites {
            let Some(run) = &suite.run else { continue };
            for (field, value) in run.unknown_values() {
                warnings.push(BuildWarning {
                    code: VALUE_UNKNOWN.to_owned(),
                    rule: Some(suite.id.clone()),
                    field: None,
                    reports: vec![repository.clone()],
                    message: format!(
                        "the report of {repository} gives the suite {} the {} {value}, {}",
                        suite.id,
                        field.path(),
                        field.consequence()
                    ),
                });
            }
        }
    }
    warnings
}

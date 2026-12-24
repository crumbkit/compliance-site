//! Builds the [`ComplianceDocument`] from the config, the reports and the
//! fetch records beside them. The parent module holds the document's types
//! and says how rows, columns and cells are drawn.

use std::collections::{BTreeMap, BTreeSet};

use jiff::Timestamp;

use super::super::config::{Config, Repository, Source};
use super::super::drift::{self, Drift};
use super::super::fetch::record::{FetchRecord, FetchedRun};
use super::super::fetch::standards::StandardsRecord;
use super::super::groups;
use super::super::joined::{self, NamedMatrixRow};
use super::super::report::{
    self, Report, RuleResult, RuleRow, RuleSource, SuiteRow, Target, Unread,
};
use super::super::rollup::{self, ReportSource, RollUps};
use super::super::state::{self, CellState};
use super::{
    BranchRun, BuildRun, BuildWarning, Cell, CommitFrom, ComplianceDocument, DAY_S, INVALID_REPORT,
    ImposedSet, NO_REPORT, REPORTS_DISAGREE, RULE_UNKNOWN, ReportCounts, ReportState,
    RepositoryColumn, Row, Section, StateCounts, seconds_between,
};

mod standards;

use self::standards::Standards;

/// What the build is given besides the config and the reports.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Inputs {
    /// When the build runs.
    pub(crate) built_at: Timestamp,
    /// The controls job's run's label, from `--build-run`.
    pub(crate) build_run: Option<String>,
    /// The controls job's run's address, from `--build-url`.
    pub(crate) build_url: Option<String>,
    /// The imposed set's current commit, from `--rules-commit`.
    pub(crate) rules_commit: Option<String>,
    /// The imposed set's branch, from `--rules-branch`.
    pub(crate) rules_branch: Option<String>,
    /// The board path of the config record the build read.
    pub(crate) config: Option<String>,
    /// The record of the pinned standards' newest versions.
    pub(crate) standards: StandardsRead,
}

/// What the build read of `standards.fetch.json`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) enum StandardsRead {
    /// No fetch wrote one.
    #[default]
    Missing,
    /// The record.
    Read(StandardsRecord),
    /// The file is no record that the build reads, for this reason.
    Invalid(String),
}

impl From<Result<Option<StandardsRecord>, Unread>> for StandardsRead {
    fn from(read: Result<Option<StandardsRecord>, Unread>) -> Self {
        match read {
            Ok(Some(record)) => Self::Read(record),
            Err(Unread::Invalid { message, .. }) => Self::Invalid(message),
            // The record's reader never finds an older report.
            Ok(None) | Err(Unread::Missing | Unread::Older { .. }) => Self::Missing,
        }
    }
}

/// What the build read for one repository: its report, and the fetch
/// record beside it.
#[derive(Clone, Debug)]
pub(crate) struct Read {
    /// The report, or why there is none to read.
    pub(crate) report: Result<Report, Unread>,
    /// The record beside the report, `None` when there is none, or why it
    /// cannot be read.
    pub(crate) fetch: Result<Option<FetchRecord>, Unread>,
}

impl From<Result<Report, Unread>> for Read {
    /// A report with no fetch record beside it.
    fn from(report: Result<Report, Unread>) -> Self {
        Self {
            report,
            fetch: Ok(None),
        }
    }
}

/// What a column draws, once its report and fetch record are read together.
#[derive(Clone, Copy, Debug)]
enum Column<'a> {
    /// The report, from the newest run when a fetch record names one.
    Read(&'a Report),
    /// A report from a run older than the newest run, which uploaded none.
    /// Its rules make rows, and its cells read no report.
    Superseded(&'a Report),
    /// No report.
    Missing,
    /// A `rules/report/v1` report, which the column draws as an invalid
    /// report at `$type`.
    Older {
        found: &'a str,
        board_version: Option<&'a str>,
    },
    /// A report or a fetch record the build cannot read.
    Invalid {
        field: Option<&'a str>,
        message: &'a str,
    },
}

impl<'a> Column<'a> {
    /// Reads `read`'s report and fetch record together.
    fn of(read: &'a Read) -> Self {
        let record = match &read.fetch {
            Err(Unread::Invalid { field, message }) => {
                return Self::Invalid {
                    field: field.as_deref(),
                    message,
                };
            }
            // The fetch record's reader never finds an older report.
            Err(Unread::Missing | Unread::Older { .. }) => None,
            Ok(record) => record.as_ref(),
        };
        let report = match &read.report {
            Ok(report) => report,
            Err(Unread::Missing) => return Self::Missing,
            Err(Unread::Older {
                found,
                board_version,
            }) => {
                return Self::Older {
                    found,
                    board_version: board_version.as_deref(),
                };
            }
            Err(Unread::Invalid { field, message }) => {
                return Self::Invalid {
                    field: field.as_deref(),
                    message,
                };
            }
        };
        let Some(record) = record else {
            return Self::Read(report);
        };
        let Some(report_run) = &record.report_run else {
            // The fetch found no report and removes the old one after it
            // writes the record, so a report still here is that old one.
            return Self::Missing;
        };
        if let Some(own) = &report.source_run
            && own.run_id != report_run.run_id
        {
            return Self::Invalid {
                field: Some("report_run.run_id"),
                message: "the fetch record names another run than the report beside it came from; fetch again",
            };
        }
        match &record.newest_run {
            Some(newest) if newest.run_id != report_run.run_id => Self::Superseded(report),
            _ => Self::Read(report),
        }
    }

    /// The report whose cells say something.
    const fn readable(self) -> Option<&'a Report> {
        match self {
            Self::Read(report) => Some(report),
            Self::Superseded(_) | Self::Missing | Self::Older { .. } | Self::Invalid { .. } => None,
        }
    }
}

/// Writes `at` as RFC 3339 text in UTC, to the second.
fn utc(at: Timestamp) -> String {
    format!("{at:.0}")
}

/// The key that rows join on: the path, and the source of a rule, which a
/// suite has none of. The section is no part of it, because two reports may
/// give one rule different checkers, such as a report that read an older
/// commit of the imposed set.
type RowKey = (String, Option<RuleSource>);

/// Returns the section of a rule whose checker is `checker`, which applies
/// to `targets`. A pattern rule that reaches no file, only a body such as a
/// pull request's, is one the report lists as written.
fn section_of(checker: Option<&serde_json::Value>, targets: &[Target]) -> Section {
    match checker
        .and_then(|checker| checker.get("check"))
        .and_then(serde_json::Value::as_str)
    {
        Some("budget" | "version") => Section::Measured,
        Some("pattern" | "tree" | "exists" | "contains") if targets.contains(&Target::File) => {
            Section::Measured
        }
        Some("zero") => Section::Zero,
        _ => Section::Written,
    }
}

/// Returns a row for each rule and suite of `reports`, which come in the
/// order whose first report that holds a rule describes its row.
fn rows_of<'a>(reports: impl Iterator<Item = &'a Report>) -> BTreeMap<RowKey, Row> {
    let mut rows: BTreeMap<RowKey, Row> = BTreeMap::new();
    for report in reports {
        for rule in &report.rules {
            let key = (rule.id.clone(), Some(rule.source));
            let row = rows.entry(key).or_insert_with(|| empty_rule_row(rule));
            if row.paths.is_none() {
                row.paths.clone_from(&rule.paths);
            }
            for group in &rule.groups {
                if !row.groups.contains(group) {
                    row.groups.push(group.clone());
                }
            }
        }
        for suite in &report.suites {
            let row = rows
                .entry((suite.id.clone(), None))
                .or_insert_with(|| empty_suite_row(suite));
            for group in &suite.groups {
                if !row.groups.contains(group) {
                    row.groups.push(group.clone());
                }
            }
        }
    }
    rows
}

/// Removes from `rows` each rule row that no report of `reports` draws, by
/// [`RuleRow::draws`], and returns their keys.
fn undrawn<'a>(
    rows: &mut BTreeMap<RowKey, Row>,
    reports: impl Iterator<Item = &'a Report>,
) -> BTreeSet<RowKey> {
    let drawn: BTreeSet<RowKey> = reports
        .flat_map(|report| &report.rules)
        .filter(|rule| rule.draws())
        .map(|rule| (rule.id.clone(), Some(rule.source)))
        .collect();
    let hidden: BTreeSet<RowKey> = rows
        .keys()
        .filter(|key| key.1.is_some() && !drawn.contains(*key))
        .cloned()
        .collect();
    rows.retain(|key, _| !hidden.contains(key));
    hidden
}

/// Returns the reports in the order in which they describe a rule, in
/// tiers: the `readable` ones that did not read another commit of the
/// imposed set than `rules_commit`, with those that name it ahead of those
/// that name none, then those that did, whose drift reads behind, then the
/// `superseded` ones.
fn tiers_of<'a>(
    readable: &[Option<&'a Report>],
    superseded: impl Iterator<Item = &'a Report>,
    rules_commit: Option<&str>,
) -> [Vec<&'a Report>; 3] {
    let (behind, mut describing): (Vec<&Report>, Vec<&Report>) =
        readable.iter().flatten().copied().partition(|report| {
            drift::behind(report.board.rules_commit.as_deref(), rules_commit) == Some(true)
        });
    // The sort is stable, so each part keeps the config's order.
    describing.sort_by_key(|report| report.board.rules_commit.is_none());
    [describing, behind, superseded.collect()]
}

/// Clears the requirement and the purpose of each row whose rule has more
/// than one requirement in the first of `tiers` that holds it, because one
/// repository's own words do not describe the rule in another. A rule that a
/// report could not read has no requirement to compare.
fn clear_differing(rows: &mut BTreeMap<RowKey, Row>, tiers: &[Vec<&Report>]) {
    for ((id, source), row) in rows {
        let texts: BTreeSet<&str> = tiers
            .iter()
            .map(|tier| {
                tier.iter()
                    .flat_map(|report| &report.rules)
                    .filter(|rule| rule.id == *id && Some(rule.source) == *source)
                    .collect::<Vec<&RuleRow>>()
            })
            .find(|rules| !rules.is_empty())
            .unwrap_or_default()
            .into_iter()
            .filter_map(|rule| rule.requirement.as_deref())
            .collect();
        if texts.len() > 1 {
            row.requirement = None;
            row.purpose = None;
        }
    }
}

/// Builds the document from `config`, what the build read for each of its
/// repositories in the same order, and `inputs`.
pub(crate) fn build(config: &Config, reads: &[Read], inputs: &Inputs) -> ComplianceDocument {
    let window_s = u64::from(config.stale_after_days).saturating_mul(DAY_S);
    let names: Vec<String> = config
        .repositories
        .iter()
        .map(|repository| repository.name.to_string())
        .collect();
    let columns: Vec<Column<'_>> = reads.iter().map(Column::of).collect();
    let readable: Vec<Option<&Report>> = columns.iter().map(|column| column.readable()).collect();
    let (rules_commit, commit_from) = imposed_commit(config, &readable, inputs);
    // The inputs with the imposed set's commit, whether the flag or the
    // newest report named it.
    let resolved = Inputs {
        rules_commit: rules_commit.clone(),
        ..inputs.clone()
    };
    let superseded = columns.iter().filter_map(|column| match column {
        Column::Superseded(report) => Some(*report),
        _ => None,
    });
    let tiers = tiers_of(&readable, superseded, rules_commit.as_deref());
    // Only the reports whose cells the columns draw describe a rule's
    // targets, judged_by and owed_by; a superseded report takes no part.
    let mut by_name: Vec<&Report> = readable.iter().flatten().copied().collect();
    by_name.sort_by_key(|report| report.repository.name.to_ascii_lowercase());
    let mut rows = rows_of(tiers.iter().flatten().copied());
    let unreported = undrawn(&mut rows, tiers.iter().flatten().copied());
    clear_differing(&mut rows, &tiers);
    let mut warnings = described(&mut rows, &by_name);
    let mut rows: Vec<Row> = rows.into_values().collect();
    for row in &mut rows {
        row.trial = config.imposed.in_trial(&row.id, row.source);
    }
    rows.sort_by(|a, b| (a.section, &a.id, &a.source).cmp(&(b.section, &b.id, &b.source)));
    for row in &mut rows {
        row.groups.sort();
        row.cells = names
            .iter()
            .zip(&columns)
            .map(|(name, column)| cell_of(row, name, *column, inputs.built_at, window_s))
            .collect();
    }
    let groups = groups::roll_up(&names, &readable, &rows);
    let joined = joined::join(&config.matrix, &names, &groups, &rows);
    let named_rows = joined::named(&config.matrix, |id| {
        columns
            .iter()
            .map(|column| named_rule_state(id, *column, inputs.built_at, window_s))
            .collect()
    });
    warnings.extend(unknown_rules(config, reads));
    let standards = Standards::of(&names, &readable, &inputs.standards);
    warnings.extend(standards.warning);
    let mut pins = standards.pins.into_iter();
    let mut counts = StateCounts::default();
    let mut trial_counts = rows.iter().any(|row| row.trial).then(StateCounts::default);
    let mut report_counts = ReportCounts::default();
    let repositories: Vec<RepositoryColumn> = config
        .repositories
        .iter()
        .zip(columns.iter().zip(reads))
        .enumerate()
        .map(|(index, (repository, (column, read)))| {
            let column_read = *column;
            let mut column_counts = StateCounts::default();
            for row in &rows {
                let Some(cell) = row.cells.get(index) else {
                    continue;
                };
                match (&mut trial_counts, row.trial) {
                    (Some(trial), true) => trial.add(cell.state),
                    _ => {
                        column_counts.add(cell.state);
                        counts.add(cell.state);
                    }
                }
            }
            let mut column = column_of(
                repository.name.to_string(),
                repository.group.clone(),
                *column,
                config,
                &resolved,
                window_s,
                column_counts,
            );
            column.every_hours = repository.every_hours;
            column.standards = pins.next().flatten();
            if config.rollups.is_some() {
                column.kind = repository.kind;
                column.source = source_of(repository);
            }
            if let Column::Read(report) = column_read {
                column.not_reported = without_result(report, &unreported);
            }
            if let Ok(Some(record)) = &read.fetch {
                add_runs(&mut column, record, inputs.built_at);
            }
            match column.report {
                ReportState::Current => report_counts.current += 1,
                ReportState::Stale => report_counts.stale += 1,
                ReportState::NoReport => report_counts.no_report += 1,
                ReportState::InvalidReport => report_counts.invalid_report += 1,
            }
            column
        })
        .collect();
    let rollups = rolled_up(config, &columns, &repositories, &rows, &named_rows);
    let next_build_at = config.every_hours.and_then(|hours| {
        inputs
            .built_at
            .checked_add(jiff::SignedDuration::from_hours(i64::from(hours)))
            .ok()
            .map(utc)
    });
    let build_run = (inputs.build_run.is_some() || inputs.build_url.is_some()).then(|| BuildRun {
        label: inputs.build_run.clone(),
        url: inputs.build_url.clone(),
    });
    ComplianceDocument {
        title: config.title.clone(),
        built_at: utc(inputs.built_at),
        next_build_at,
        stale_after_days: config.stale_after_days,
        build_run,
        imposed: ImposedSet {
            name: config.imposed.name.clone(),
            from: config.imposed.from.clone(),
            root: config.imposed.root.clone(),
            commit: rules_commit,
            commit_from,
            branch: inputs.rules_branch.clone(),
        },
        counts,
        trial_counts,
        reports: report_counts,
        repositories,
        config: inputs.config.clone(),
        rows,
        groups,
        joined,
        named_rows,
        standards: standards.versions,
        rollups,
        left_out: config
            .rollups
            .as_ref()
            .map_or_else(Vec::new, |plan| plan.left_out.clone()),
        left_out_private: config
            .rollups
            .as_ref()
            .and_then(|plan| plan.left_out_private),
        warnings,
        site: None,
    }
}

/// Returns the rules of `report` that are `not_reported` there and in
/// `unreported`, the rules without a row, each once in the order of their ids.
fn without_result(report: &Report, unreported: &BTreeSet<RowKey>) -> Vec<String> {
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

/// Returns the roll-ups the config asks for over `rows`, or `None` for a
/// config v1 file. `read` and `repositories` are the columns in the config's
/// order.
fn rolled_up(
    config: &Config,
    read: &[Column<'_>],
    repositories: &[RepositoryColumn],
    rows: &[Row],
    named: &[NamedMatrixRow],
) -> Option<RollUps> {
    let plan = config.rollups.as_ref()?;
    let superseded: Vec<bool> = read
        .iter()
        .map(|column| matches!(column, Column::Superseded(_)))
        .collect();
    Some(rollup::roll_up(
        plan,
        &config.repositories,
        repositories,
        &superseded,
        rows,
        named,
    ))
}

/// Returns the workflow artifact that `repository`'s report comes from, or
/// `None` for a source of another kind.
fn source_of(repository: &Repository) -> Option<ReportSource> {
    match &repository.source {
        Some(Source::GithubArtifact {
            workflow,
            artifact,
            branch,
        }) => Some(ReportSource {
            workflow: workflow.as_str().to_owned(),
            artifact: artifact.as_str().to_owned(),
            branch: branch.as_str().to_owned(),
        }),
        Some(Source::Path { .. } | Source::Url) | None => None,
    }
}

/// Returns the imposed set's current commit and where it came from:
/// `--rules-commit` when the build was told it, or else the
/// `board.rules_commit` of the newest of `readable` by `generated` that read
/// the config's imposed set, the same `rules_from` and root, and names a
/// commit. `readable` is in the config's order, and a tie goes to the first.
fn imposed_commit(
    config: &Config,
    readable: &[Option<&Report>],
    inputs: &Inputs,
) -> (Option<String>, Option<CommitFrom>) {
    if let Some(commit) = &inputs.rules_commit {
        return (Some(commit.clone()), Some(CommitFrom::Flag));
    }
    let mut newest: Option<(Timestamp, &str)> = None;
    for report in readable.iter().flatten() {
        let on_set = report.board.rules_from.as_deref() == Some(config.imposed.from.as_str())
            && report.imposed.root == config.imposed.root;
        let Some(commit) = report.board.rules_commit.as_deref() else {
            continue;
        };
        if on_set && newest.is_none_or(|(generated, _)| report.generated > generated) {
            newest = Some((report.generated, commit));
        }
    }
    newest.map_or((None, None), |(_, commit)| {
        (Some(commit.to_owned()), Some(CommitFrom::NewestReport))
    })
}

/// Which report decided each of a row's `targets`, `judged_by` and
/// `owed_by`.
#[derive(Default)]
struct DescribedBy<'a> {
    targets: Option<&'a str>,
    judged_by: Option<&'a str>,
    owed_by: Option<&'a str>,
}

/// Sets each row's `targets`, `judged_by` and `owed_by` from the first of
/// `by_name`, the read reports sorted by repository name, and returns a
/// warning for each later report that holds another value. A null decides
/// as a value does.
fn described(rows: &mut BTreeMap<RowKey, Row>, by_name: &[&Report]) -> Vec<BuildWarning> {
    /// Keeps `value` from `name` in `slot` when no report decided yet, and
    /// returns the repository that decided when `value` differs from what it
    /// kept.
    fn first<'a, T: PartialEq + Clone>(
        slot: &mut Option<T>,
        from: &mut Option<&'a str>,
        value: Option<&T>,
        name: &'a str,
    ) -> Option<&'a str> {
        match *from {
            Some(decided) => (slot.as_ref() != value).then_some(decided),
            None => {
                *slot = value.cloned();
                *from = Some(name);
                None
            }
        }
    }
    let mut sources: BTreeMap<RowKey, DescribedBy<'_>> = BTreeMap::new();
    let mut warnings = Vec::new();
    for report in by_name {
        let name = report.repository.name.as_str();
        for rule in &report.rules {
            let key = (rule.id.clone(), Some(rule.source));
            let Some(row) = rows.get_mut(&key) else {
                continue;
            };
            let from = sources.entry(key).or_default();
            let disagreements = [
                (
                    "targets",
                    first(
                        &mut row.targets,
                        &mut from.targets,
                        Some(&rule.targets),
                        name,
                    ),
                ),
                (
                    "judged_by",
                    first(
                        &mut row.judged_by,
                        &mut from.judged_by,
                        rule.judged_by.as_ref(),
                        name,
                    ),
                ),
                (
                    "owed_by",
                    first(
                        &mut row.owed_by,
                        &mut from.owed_by,
                        rule.owed_by.as_ref(),
                        name,
                    ),
                ),
            ];
            for (field, decided) in disagreements {
                let Some(decided) = decided else { continue };
                warnings.push(BuildWarning {
                    code: REPORTS_DISAGREE.to_owned(),
                    rule: Some(rule.id.clone()),
                    field: Some(field.to_owned()),
                    reports: vec![decided.to_owned(), name.to_owned()],
                    message: format!(
                        "the reports of {decided} and {name} give the rule {} different {field}; {decided}'s, first by repository name, decides",
                        rule.id
                    ),
                });
            }
        }
    }
    warnings
}

/// A rule's row with the first report's description of it and no cells.
fn empty_rule_row(rule: &RuleRow) -> Row {
    Row {
        id: rule.id.clone(),
        section: section_of(rule.checker.as_ref(), &rule.targets),
        source: Some(rule.source),
        trial: false,
        requirement: rule.requirement.clone(),
        purpose: rule.purpose.clone(),
        kind: Some(rule.kind.clone()),
        show: Some(rule.show.clone()),
        checker: rule.checker.clone(),
        groups: Vec::new(),
        cases: None,
        paths: None,
        targets: None,
        judged_by: None,
        owed_by: None,
        cells: Vec::new(),
    }
}

/// A suite's row with the first report's case count and no cells.
fn empty_suite_row(suite: &SuiteRow) -> Row {
    Row {
        id: suite.id.clone(),
        section: Section::Suite,
        source: None,
        trial: false,
        requirement: None,
        purpose: None,
        kind: None,
        show: None,
        checker: None,
        groups: Vec::new(),
        cases: suite.cases,
        paths: None,
        targets: None,
        judged_by: None,
        owed_by: None,
        cells: Vec::new(),
    }
}

/// Returns whether `report` holds the rule or suite of `row`.
fn holds(report: &Report, row: &Row) -> bool {
    if row.section == Section::Suite {
        report.suites.iter().any(|suite| suite.id == row.id)
    } else {
        report
            .rules
            .iter()
            .any(|rule| rule.id == row.id && Some(rule.source) == row.source)
    }
}

/// Returns `row`'s cell in the column of `repository`, which draws
/// `column`, at `built_at` with a window of `window_s` seconds.
fn cell_of(
    row: &Row,
    repository: &str,
    column: Column<'_>,
    built_at: Timestamp,
    window_s: u64,
) -> Cell {
    let report = match column {
        Column::Read(report) => report,
        Column::Superseded(report) if holds(report, row) => {
            return Cell::coded(repository, CellState::NotReadable, Some(NO_REPORT));
        }
        Column::Superseded(_) => return Cell::absent(repository),
        Column::Missing => {
            return Cell::coded(repository, CellState::NotReadable, Some(NO_REPORT));
        }
        Column::Older { .. } | Column::Invalid { .. } => {
            return Cell::coded(repository, CellState::NotReadable, Some(INVALID_REPORT));
        }
    };
    if row.section == Section::Suite {
        let Some(suite) = report.suites.iter().find(|suite| suite.id == row.id) else {
            return Cell::absent(repository);
        };
        let age_s = suite.run.as_ref().and_then(|run| {
            run.finished
                .as_deref()
                .and_then(|finished| finished.parse::<Timestamp>().ok())
                .map(|finished| seconds_between(finished, built_at))
        });
        Cell {
            repository: repository.to_owned(),
            state: state::of_suite(suite.run.as_ref(), suite.code.as_deref(), age_s, window_s),
            code: suite.code.clone(),
            result: None,
            facts: None,
            reason: None,
            link: None,
            declared_by: None,
            run: suite.run.clone(),
            age_s,
        }
    } else {
        let Some(rule) = report
            .rules
            .iter()
            .find(|rule| rule.id == row.id && Some(rule.source) == row.source)
        else {
            return Cell::absent(repository);
        };
        Cell {
            repository: repository.to_owned(),
            state: state_in(report, rule, built_at, window_s),
            code: rule.code.clone(),
            result: Some(rule.result),
            facts: Some(rule.facts()),
            reason: rule.reason.clone(),
            link: rule.link.clone(),
            declared_by: rule.declared_by,
            run: None,
            age_s: None,
        }
    }
}

/// Returns the state of `rule`, which `report` holds, at `built_at` with a
/// window of `window_s` seconds.
fn state_in(report: &Report, rule: &RuleRow, built_at: Timestamp, window_s: u64) -> CellState {
    let found = state::of_result(rule.result);
    if seconds_between(report.generated, built_at) > window_s {
        state::in_stale_report(found)
    } else {
        found
    }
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
fn unknown_rules(config: &Config, reads: &[Read]) -> Vec<BuildWarning> {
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

/// Returns the column of the repository `name`, under `group`, which draws
/// `report`, with `counts` its cells' counts. Its drift reads behind when
/// its report names another commit than `inputs.rules_commit`, the imposed
/// set's.
fn column_of(
    name: String,
    group: Option<String>,
    report: Column<'_>,
    config: &Config,
    inputs: &Inputs,
    window_s: u64,
    counts: StateCounts,
) -> RepositoryColumn {
    let mut column = RepositoryColumn {
        name,
        group,
        report: ReportState::NoReport,
        code: None,
        field: None,
        message: None,
        generated: None,
        age_s: None,
        commit: None,
        committed: None,
        uncommitted: None,
        report_type: None,
        board_version: None,
        rules_from: None,
        rules_commit: None,
        source_run: None,
        drift: None,
        refused: Vec::new(),
        counts,
        not_reported: Vec::new(),
        standards: None,
        newest_run: None,
        report_run: None,
        commits_since: None,
        commits_since_code: None,
        every_hours: None,
        kind: None,
        source: None,
    };
    match report {
        Column::Missing | Column::Superseded(_) => {
            column.code = Some(NO_REPORT.to_owned());
        }
        Column::Older {
            found,
            board_version,
        } => {
            column.report = ReportState::InvalidReport;
            column.code = Some(INVALID_REPORT.to_owned());
            column.field = Some("$type".to_owned());
            column.message = Some(report::older_message(found, board_version));
        }
        Column::Invalid { field, message } => {
            column.report = ReportState::InvalidReport;
            column.code = Some(INVALID_REPORT.to_owned());
            column.field = field.map(str::to_owned);
            column.message = Some(message.to_owned());
        }
        Column::Read(report) => {
            let age_s = seconds_between(report.generated, inputs.built_at);
            column.report = if age_s > window_s {
                ReportState::Stale
            } else {
                ReportState::Current
            };
            column.generated = Some(utc(report.generated));
            column.age_s = Some(age_s);
            column.commit.clone_from(&report.repository.commit);
            column.committed.clone_from(&report.repository.committed);
            column.uncommitted = Some(report.repository.uncommitted);
            column.report_type = Some(report.kind.clone());
            column.board_version = Some(report.board.version.clone());
            column.rules_from.clone_from(&report.board.rules_from);
            column.rules_commit.clone_from(&report.board.rules_commit);
            column.source_run.clone_from(&report.source_run);
            column.drift = Some(Drift::of(
                report,
                &config.imposed,
                inputs.rules_commit.as_deref(),
            ));
            column.refused.clone_from(&report.refused);
        }
    }
    column
}

/// Copies into `column` what the fetch `record` beside its report says of the
/// repository's runs, at the build's time `built_at`.
fn add_runs(column: &mut RepositoryColumn, record: &FetchRecord, built_at: Timestamp) {
    let run = |run: &FetchedRun| BranchRun::of(run, built_at);
    column.newest_run = record.newest_run.as_ref().map(run);
    column.report_run = record.report_run.as_ref().map(run);
    if matches!(column.report, ReportState::Current | ReportState::Stale) {
        column.commits_since = record.commits_since;
        column
            .commits_since_code
            .clone_from(&record.commits_since_code);
    }
}

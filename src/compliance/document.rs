//! The `compliance-site/compliance/v4` document: one column per repository, one
//! row per rule or suite, and each cell's state, built from the reports and
//! the config.
//!
//! An imposed rule under the config's trial folder is a trial row, as
//! answered on 28 November: it is listed with `trial: true`, and neither
//! the document's counts, a column's counts nor a group's state count it.
//! The document's `trial_counts` holds what the trial rows' cells read
//! instead. With no trial row the document is as it was before trial rows,
//! byte for byte.
//!
//! Rows join on a rule's path and source, and on a suite's path. A rule
//! that a report does not hold reads absent in that column. A rule gets a
//! row only when some report measures or binds it, or its standards.toml
//! declares it: a rule that trew's reports call `not_reported`, or
//! `not_applicable` because the map adopts none of its profiles, in every
//! report draws no row. Each column lists its own such not-reported rules
//! in `not_reported`, and no count holds them. A column whose
//! report is missing or invalid reads that code in every cell, and the
//! other columns still render.
//!
//! A fetch record beside a report names the repository's newest run, the
//! run the report came from and the commits since. A report from a run
//! older than the newest one reads `no_report`, with the newest run named:
//! its rules still make rows, and each of its cells reads not readable with
//! the code `compliance-site::compliance::no_report`. A fetch record that found
//! no report leaves a report beside it unread.
//!
//! A rule's `targets`, `judged_by` and `owed_by` come from the first read
//! report by repository name. A superseded report takes no part, and a null
//! decides as a value does. When a later report
//! gives one of them another value, the first still decides, and the
//! document's `warnings` name the rule, the field and both reports. The
//! build still succeeds.
//!
//! A row's `requirement` fits every repository in it. trew writes a
//! repository's own adoption note as a rule's requirement, so when the
//! reports give a rule different ones the row holds none, and the pages name
//! it by its standard and id.
//!
//! Each column lists the standards that its repository pins, and the document
//! lists each pinned standard with its newest version, which `compliance-site
//! fetch` learned ([`super::fetch::standards`]). A pin says how far it is
//! behind and changes no state and no count.
//!
//! A v2 or v3 config adds `rollups` ([`super::rollup`]), `left_out`,
//! `left_out_private`, and each column's `kind` and `source`. A document
//! built from a v1 config holds none of them. A v3 config also adds
//! `named_rows`, the rows it names in `[[matrix.row]]`.

use std::collections::BTreeSet;
use std::fmt;

use jiff::Timestamp;
use schemars::JsonSchema;
use serde::Serialize;

use super::drift::Drift;
use super::fetch::record::FetchedRun;
use super::fetch::standards::NewestVersion;
use super::groups::Group;
use super::joined::{JoinedRow, NamedMatrixRow};
use super::report::{
    DeclaredBy, OwedBy, Refused, RuleFacts, RuleResult, RuleSource, SourceRun, SuiteRun, Target,
};
use super::rollup::{Kind, LeftOut, ReportSource, RollUps};
use super::state::CellState;

mod build;

pub(crate) use build::{Inputs, Read, StandardsRead, build};

/// The code of a column whose repository has no report file.
pub const NO_REPORT: &str = "compliance-site::compliance::no_report";

/// The code of a column whose report file is not a report the build reads.
pub const INVALID_REPORT: &str = "compliance-site::compliance::invalid_report";

/// The code of a warning that two reports give one rule different
/// `targets`, `judged_by` or `owed_by`.
pub const REPORTS_DISAGREE: &str = "compliance-site::compliance::reports_disagree";

/// The code of the one warning that the newest version of a pinned standard,
/// or how far a pin is behind it, is not known.
pub const NEWEST_UNKNOWN: &str = "compliance-site::compliance::newest_unknown";

/// The code of a warning that no report holds a rule of a `[[matrix.row]]`.
pub const RULE_UNKNOWN: &str = "compliance-site::compliance::rule_unknown";

/// The seconds in a day.
const DAY_S: u64 = 24 * 60 * 60;

/// The compliance of every repository the config names, as the pages draw
/// it.
#[derive(Clone, Debug, PartialEq, Serialize, JsonSchema)]
pub struct ComplianceDocument {
    /// The pages' title, from the config.
    pub title: String,
    /// When the build ran, in UTC.
    pub built_at: String,
    /// When the next build runs, from the config's `[build] every_hours`;
    /// null when the config names no interval.
    pub next_build_at: Option<String>,
    /// The most whole days since a report or a suite's run before it reads
    /// stale.
    pub stale_after_days: u32,
    /// The controls job's run that built the document, from `--build-run`
    /// and `--build-url`; null when neither was given.
    pub build_run: Option<BuildRun>,
    /// The imposed rule set that drift is measured against.
    pub imposed: ImposedSet,
    /// How many rule and suite cells read each state, in every column,
    /// leaving out the trial rows' cells.
    pub counts: StateCounts,
    /// How many of the trial rows' cells read each state, in every column;
    /// absent when no row is in trial.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub trial_counts: Option<StateCounts>,
    /// How many repositories' reports read each state.
    pub reports: ReportCounts,
    /// Each repository, in the config's order.
    pub repositories: Vec<RepositoryColumn>,
    /// The board path of the config record the build read, such as
    /// `/projects/compliance/compliance.toml`; absent for a config read
    /// from a file.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub config: Option<String>,
    /// Each rule and suite: measured rules, zero rules, suites and then
    /// written rules, each by path.
    pub rows: Vec<Row>,
    /// Each group of rules and its roll-up, by path.
    pub groups: Vec<Group>,
    /// Each matrix row that stands for several rules, as the config's
    /// `[matrix]` asks: the `one_row` groups in the config's order, then the
    /// written groups by path; absent when the config asks for none. The
    /// members keep their own rows in `rows`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub joined: Vec<JoinedRow>,
    /// Each row that the config names in `[[matrix.row]]`, in its order;
    /// absent when it names none. No count holds them, and the rules that a
    /// report binds keep their own rows in `rows`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub named_rows: Vec<NamedMatrixRow>,
    /// Each standard that a repository pins, by name and then source, with
    /// its newest version.
    pub standards: Vec<StandardVersion>,
    /// The summary's roll-ups by language, kind and configuration concern;
    /// absent for a v1 config, whose page has no summary.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rollups: Option<RollUps>,
    /// The repositories the page leaves out and why, from the config; absent
    /// when the config lists none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub left_out: Vec<LeftOut>,
    /// How many private repositories the page leaves out besides those in
    /// `left_out`, without naming them; absent when the config gives no
    /// number.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub left_out_private: Option<u64>,
    /// Each place where two reports disagree about a rule, in the order the
    /// build met them, then each rule of a named row that no report holds,
    /// then at most one warning that the newest version of a standard is not
    /// known; absent when there is none. A warning leaves the exit code at 0.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub warnings: Vec<BuildWarning>,
    /// The files that `--out` wrote, which only the printed document holds;
    /// absent without `--out` and in `compliance.json`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub site: Option<SiteFiles>,
}

/// Something that the build could not settle from what it read.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub struct BuildWarning {
    /// `compliance-site::compliance::reports_disagree` when two reports give
    /// one rule different values of one field,
    /// `compliance-site::compliance::rule_unknown` when no report holds a rule
    /// of a named row, or `compliance-site::compliance::newest_unknown` when
    /// the newest version of a pinned standard, or how far a pin is behind it,
    /// is not known.
    pub code: String,
    /// The rule's path; null for `newest_unknown`.
    pub rule: Option<String>,
    /// The field the reports disagree on: `targets`, `judged_by` or
    /// `owed_by`; null for any other warning.
    pub field: Option<String>,
    /// The repositories whose reports disagree: first the one that decides,
    /// first by name, then the other. For `newest_unknown`, those that pin
    /// such a standard, in the config's order; empty for `rule_unknown`.
    pub reports: Vec<String>,
    /// What happened, for people.
    pub message: String,
}

/// One standard that a repository pins, and its newest version.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub struct StandardVersion {
    /// The standard, such as `rust-standards`.
    pub standard: String,
    /// The repository that publishes it, as the pins name it; null when they
    /// name none.
    pub source: Option<String>,
    /// Its newest version; null when that is not known, because the pins name
    /// no source or no commit, or GitHub did not give it.
    pub newest: Option<NewestVersion>,
}

/// The version of a standard that a repository's adoption map names.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub struct StandardPin {
    /// The standard, such as `rust-standards`.
    pub standard: String,
    /// The repository that publishes it; null when the report names none.
    pub source: Option<String>,
    /// The version the map names, such as `0.1.0` or `draft`; null when it
    /// names none.
    pub version: Option<String>,
    /// The commit the map or its index names, which may be short; null when
    /// neither names one.
    pub commit: Option<String>,
    /// How many releases, or commits to `profiles/` for a standard without
    /// releases, came after the pin; 0 for the newest version, and null when
    /// that is not known.
    pub behind: Option<u64>,
}

/// The files that `--out` wrote, as the printed document names them.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub struct SiteFiles {
    /// The path of `compliance.json`.
    pub document: String,
    /// The path of `compliance.html`.
    pub page: String,
    /// How many bytes `compliance.html` holds.
    pub page_bytes: u64,
    /// The codes of the warnings about the page, such as
    /// `compliance-site::compliance::over_flare_cap` for a page over Flare's
    /// 4 MiB cap. A warning leaves the exit code at 0.
    pub warnings: Vec<String>,
}

/// The controls job's run that built the document.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub struct BuildRun {
    /// The run's label for people, such as `Build run #412`; null when
    /// only its address was given.
    pub label: Option<String>,
    /// The run's address; null when only its label was given.
    pub url: Option<String>,
}

/// The imposed rule set, as the config names it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub struct ImposedSet {
    /// The set's name for people.
    pub name: String,
    /// The rules board's origin in identity form.
    pub from: String,
    /// The set's root in the rules board.
    pub root: String,
    /// The set's current commit: from `--rules-commit`, or else the
    /// `board.rules_commit` of the newest readable report on the set; null
    /// when the build was not told one and no such report names one.
    pub commit: Option<String>,
    /// Where `commit` came from: `flag` or `newest_report`; null when
    /// `commit` is null.
    pub commit_from: Option<CommitFrom>,
    /// The branch of the set's repository that the build read, from
    /// `--rules-branch`; absent when the build was not told it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub branch: Option<String>,
}

/// Where the imposed set's commit came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum CommitFrom {
    /// The build was told it with `--rules-commit`.
    Flag,
    /// The newest readable report that read the config's imposed set, by
    /// `generated`, named it; a tie goes to the config's first repository.
    NewestReport,
}

/// How many cells read each state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, JsonSchema)]
pub struct StateCounts {
    /// Cells that read failing.
    pub failing: usize,
    /// Cells that read stale.
    pub stale: usize,
    /// Cells that read not reported, which the pages count like stale.
    pub not_reported: usize,
    /// Cells that read not readable.
    pub not_readable: usize,
    /// Cells that read current.
    pub current: usize,
    /// Cells that read written.
    pub written: usize,
    /// Cells that read opted out.
    pub opted_out: usize,
    /// Cells that read not applicable.
    pub not_applicable: usize,
    /// Cells that read absent.
    pub absent: usize,
}

impl StateCounts {
    /// Counts one more cell of `state`.
    pub(crate) fn add(&mut self, state: CellState) {
        let count = match state {
            CellState::Failing => &mut self.failing,
            CellState::Stale => &mut self.stale,
            CellState::NotReported => &mut self.not_reported,
            CellState::NotReadable => &mut self.not_readable,
            CellState::Current => &mut self.current,
            CellState::Written => &mut self.written,
            CellState::OptedOut => &mut self.opted_out,
            CellState::NotApplicable => &mut self.not_applicable,
            CellState::Absent => &mut self.absent,
        };
        *count += 1;
    }
}

/// How many repositories' reports read each state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, JsonSchema)]
pub struct ReportCounts {
    /// Reports no older than the window.
    pub current: usize,
    /// Reports older than the window.
    pub stale: usize,
    /// Repositories with no report file.
    pub no_report: usize,
    /// Report files the build cannot read.
    pub invalid_report: usize,
}

/// What a repository's report reads as.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ReportState {
    /// The report is no older than the window.
    Current,
    /// The report is older than the window, so its current cells read
    /// stale.
    Stale,
    /// No report file is at the repository's path.
    NoReport,
    /// The report file is not a report the build reads.
    InvalidReport,
}

/// One repository's column.
#[derive(Clone, Debug, PartialEq, Serialize, JsonSchema)]
pub struct RepositoryColumn {
    /// The repository's name, as the config gives it.
    pub name: String,
    /// The heading the pages show it under, from the config.
    pub group: Option<String>,
    /// What the repository's report reads as.
    pub report: ReportState,
    /// `compliance-site::compliance::no_report` or
    /// `compliance-site::compliance::invalid_report`; null when the report was
    /// read.
    pub code: Option<String>,
    /// The path of the field that made the report invalid, such as
    /// `rules[0].result`, or `$type` for a `rules/report/v1` or
    /// `rules/report/v2` report or one of another `$type`; null otherwise.
    pub field: Option<String>,
    /// What made the report invalid, which for a `rules/report/v1` or
    /// `rules/report/v2` report names its `$type`, the Board that wrote it,
    /// the version the build reads, `rules/report/v3`, and the first Board
    /// that writes it; null otherwise.
    pub message: Option<String>,
    /// When the report was made; null without a readable report.
    pub generated: Option<String>,
    /// Whole seconds from the report to the build; null without a
    /// readable report.
    pub age_s: Option<u64>,
    /// The commit the report read; null when it read none.
    pub commit: Option<String>,
    /// When that commit was made; null when unknown.
    pub committed: Option<String>,
    /// Whether a tracked file differed from the commit; null without a
    /// readable report.
    pub uncommitted: Option<bool>,
    /// The report's `$type`: `rules/report/v3` or
    /// `trew/compliance-report/v1`; null without a readable report.
    pub report_type: Option<String>,
    /// The Board version that made the report.
    pub board_version: Option<String>,
    /// The rules board's origin the report read.
    pub rules_from: Option<String>,
    /// The rules board's commit the report read.
    pub rules_commit: Option<String>,
    /// The CI run that made the report, copied from the report; null for a
    /// local report.
    pub source_run: Option<SourceRun>,
    /// Where the repository differs from the imposed set; null without a
    /// readable report.
    pub drift: Option<Drift>,
    /// Each refusal and warning the report met, as it lists them.
    pub refused: Vec<Refused>,
    /// How many of the column's rule and suite cells read each state,
    /// leaving out the trial rows' cells.
    pub counts: StateCounts,
    /// The path of each rule of an adopted profile that the report neither
    /// measures nor declares and that no row draws, because no report
    /// measures, binds or declares it, by path. No count holds them. Empty
    /// for a `rules/report/v3` report.
    pub not_reported: Vec<String>,
    /// Each standard the repository pins, by name; a standard is there twice
    /// when two of its maps differ. Empty when the repository adopts none, and
    /// null when the report does not say, as from trew 0.8 or earlier, or
    /// there is no readable report. No state or count depends on them.
    pub standards: Option<Vec<StandardPin>>,
    /// The newest finished run of the repository's workflow on its branch,
    /// from the fetch record; absent without one, or when the workflow has
    /// no run.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub newest_run: Option<BranchRun>,
    /// The run the report beside the fetch record came from; absent without
    /// a fetch record, or when no run held a report.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub report_run: Option<BranchRun>,
    /// Commits on the branch since the report's commit, from the fetch
    /// record; absent when not counted, and for a column that reads no
    /// report.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub commits_since: Option<u64>,
    /// Why a read report's `commits_since` is absent, such as
    /// `compliance-site::compliance::compare_failed`; absent otherwise.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub commits_since_code: Option<String>,
    /// The hours between two runs of the repository's job, from its source
    /// in the config; absent when the config names none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub every_hours: Option<u32>,
    /// What the repository is, from a v2 config; absent for a v1 config.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kind: Option<Kind>,
    /// The workflow artifact that the report comes from, from a v2 config;
    /// absent for a v1 config and for a source of another kind.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source: Option<ReportSource>,
}

/// One finished run of a repository's workflow on its branch, as the fetch
/// record names it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub struct BranchRun {
    /// The run's id.
    pub run_id: u64,
    /// The run's number in its workflow.
    pub run_number: u64,
    /// The commit the run checked out.
    pub commit: String,
    /// The branch the run ran on.
    pub branch: String,
    /// When the run started, in UTC.
    pub started_at: String,
    /// The run's page on GitHub.
    pub url: String,
    /// Whether the run holds the report's artifact.
    pub uploaded: bool,
    /// Whole seconds from the run's start to the build; null when its time
    /// cannot be read.
    pub age_s: Option<u64>,
}

impl BranchRun {
    /// The run `run` of a fetch record, with its age at `built_at`.
    fn of(run: &FetchedRun, built_at: Timestamp) -> Self {
        Self {
            run_id: run.run_id,
            run_number: run.run_number,
            commit: run.commit.clone(),
            branch: run.branch.clone(),
            started_at: run.started_at.clone(),
            url: run.url.clone(),
            uploaded: run.uploaded,
            age_s: run
                .started_at
                .parse::<Timestamp>()
                .ok()
                .map(|started| seconds_between(started, built_at)),
        }
    }
}

/// Which part of the matrix a row sits in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Section {
    /// A budget or version rule, or a pattern, tree, exists or contains rule
    /// that reaches a file, which a report measures.
    Measured,
    /// A zero rule, read from a suite's newest run.
    Zero,
    /// A compliance suite, from its newest clean full run.
    Suite,
    /// A judged or written rule, a pattern rule that reaches only a body,
    /// or one whose checker a report cannot read, which a report lists and
    /// does not measure.
    Written,
}

/// One rule or suite and its cell in each repository.
#[derive(Clone, Debug, PartialEq, Serialize, JsonSchema)]
pub struct Row {
    /// The rule's or the suite's path.
    pub id: String,
    /// The part of the matrix the row sits in.
    pub section: Section,
    /// `imposed` or `repository`, from the report's `rules[].source`; null
    /// for a suite.
    pub source: Option<RuleSource>,
    /// Whether the row is an imposed rule under the config's trial folder,
    /// which no count holds; absent when it is not.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub trial: bool,
    /// What the files must do, from the first report that holds the rule,
    /// taking first the reports on the imposed set's commit; null for a
    /// suite, for a rule that cannot be read, and for a rule that the
    /// reports give different requirements. A report that read another
    /// commit of the set counts only for a rule that no other read report
    /// holds.
    pub requirement: Option<String>,
    /// Why the requirement exists; null as for `requirement`.
    pub purpose: Option<String>,
    /// `standing` or `obligation`; null for a suite.
    pub kind: Option<String>,
    /// When the rule is shown to an agent; null for a suite.
    pub show: Option<String>,
    /// What a program checks, as the first report that holds the rule
    /// gives it, taking first the reports on the imposed set's commit;
    /// null for a suite or a rule without one.
    pub checker: Option<serde_json::Value>,
    /// The paths of the groups the rule or suite is in, in any report.
    pub groups: Vec<String>,
    /// How many cases the suite lists, from the first report that holds
    /// it; null for a rule.
    pub cases: Option<u64>,
    /// The globs of the files the rule applies to, such as `**/*.py`, from
    /// the first report that gives them; absent for a suite and for a rule
    /// no report gives them for.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub paths: Option<Vec<String>>,
    /// What the rule applies to: `file`, `body`, or `unknown` for a value
    /// this build does not know, from the first report by repository name
    /// that gives them; absent for a suite and for a rule no report gives
    /// them for.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub targets: Option<Vec<Target>>,
    /// The suite whose audit judges the rule, from the first report by
    /// repository name that names one; absent otherwise.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub judged_by: Option<String>,
    /// The record that left an obligation owed, with a pull request's number
    /// and page, from the first report by repository name that names one;
    /// absent otherwise.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub owed_by: Option<OwedBy>,
    /// The row's cell in each repository, in the order of the document's
    /// `repositories`.
    pub cells: Vec<Cell>,
}

/// One rule's or suite's cell in one repository.
#[derive(Clone, Debug, PartialEq, Serialize, JsonSchema)]
pub struct Cell {
    /// The repository's name.
    pub repository: String,
    /// What the cell reads.
    pub state: CellState,
    /// Why the cell is not readable: the rule's or the suite's code in the
    /// report, or the column's code; null otherwise.
    pub code: Option<String>,
    /// The rule's `result` as the report gives it; null for a suite or an
    /// absent rule.
    pub result: Option<RuleResult>,
    /// What the rule's checker measured; null for a suite or an absent
    /// rule.
    pub facts: Option<RuleFacts>,
    /// Why the rule is opted out or does not apply, from trew's report;
    /// null for any other cell.
    pub reason: Option<String>,
    /// The decision or issue that the rule's declaration links, as trew's
    /// report gives it; null when it links none, and for any other cell.
    pub link: Option<String>,
    /// What declared the rule opted out or not applicable; null for any
    /// other cell.
    pub declared_by: Option<DeclaredBy>,
    /// The suite's newest qualifying run as the report gives it, with its
    /// commits since; null for a rule or a suite with no run.
    pub run: Option<SuiteRun>,
    /// Whole seconds from the suite's run to the build; null for a rule or
    /// a suite with no run.
    pub age_s: Option<u64>,
}

impl Cell {
    /// The cell of a row that does not reach `repository`.
    fn absent(repository: &str) -> Self {
        Self::coded(repository, CellState::Absent, None)
    }

    /// A cell of `state` and `code`, with no facts.
    fn coded(repository: &str, state: CellState, code: Option<&str>) -> Self {
        Self {
            repository: repository.to_owned(),
            state,
            code: code.map(str::to_owned),
            result: None,
            facts: None,
            reason: None,
            link: None,
            declared_by: None,
            run: None,
            age_s: None,
        }
    }
}

/// Whole seconds from `earlier` to `later`, 0 when `earlier` is later.
fn seconds_between(earlier: Timestamp, later: Timestamp) -> u64 {
    u64::try_from(later.as_second().saturating_sub(earlier.as_second())).unwrap_or(0)
}

impl fmt::Display for ComplianceDocument {
    /// Prints a heading line and one line per repository: its name, its
    /// report's time, and how many of its cells fail and are stale and how
    /// many differences from the imposed set it holds, leaving out a trial
    /// rule's difference as every count does.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(
            f,
            "{}, built {}: {} failing, {} stale, {} of {} repositories without a report",
            self.title,
            self.built_at,
            self.counts.failing,
            self.counts.stale,
            self.reports.no_report + self.reports.invalid_report,
            self.repositories.len(),
        )?;
        let width = self
            .repositories
            .iter()
            .map(|column| column.name.len())
            .max()
            .unwrap_or(0);
        let trial: BTreeSet<&str> = self
            .rows
            .iter()
            .filter(|row| row.trial)
            .map(|row| row.id.as_str())
            .collect();
        for column in &self.repositories {
            let name = &column.name;
            match column.report {
                ReportState::NoReport => writeln!(f, "{name:width$}  no report")?,
                ReportState::InvalidReport => writeln!(
                    f,
                    "{name:width$}  invalid report{}",
                    column
                        .field
                        .as_ref()
                        .map_or_else(String::new, |field| format!(" at {field}"))
                )?,
                ReportState::Current | ReportState::Stale => {
                    let stale = if column.report == ReportState::Stale {
                        " (stale)"
                    } else {
                        ""
                    };
                    writeln!(
                        f,
                        "{name:width$}  report {}{stale}  {} failing  {} stale  {} drift",
                        column.generated.as_deref().unwrap_or("unknown"),
                        column.counts.failing,
                        column.counts.stale,
                        column
                            .drift
                            .as_ref()
                            .map_or(0, |drift| drift.count_outside(|id| trial.contains(id))),
                    )?;
                }
            }
        }
        Ok(())
    }
}

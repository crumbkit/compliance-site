//! The config: the TOML that names the repositories a compliance build
//! reads, the imposed rule set they are compared with, and how old a run may
//! be before it reads stale. `compliance-site/config/v2` adds each
//! repository's kind, the roll-ups of the page's summary and the repositories
//! the page leaves out, and `compliance-site/config/v3` adds the matrix rows
//! that the config names itself ([`rows`]) and the sources of pinned standards
//! ([`sources`]). A v2 file still reads, and so does a
//! `compliance-site/config/v1` file, whose page has no summary.
//!
//! [`Config::parse`] reads the text into the typed config, or returns a
//! [`ConfigProblem`] that names the line of the first thing it refuses. The
//! config holds no token: a source names where a report comes from, and
//! the command that fetches it reads its credential elsewhere.

use std::collections::BTreeSet;
use std::fmt;
use std::path::PathBuf;

use schemars::JsonSchema;
use serde::Deserialize;
use toml::Spanned;

use super::report::RuleSource;
use crate::spawn::{ArtifactName, BranchName, WorkflowName};

mod checks;
mod lenient;
pub(super) mod rollup;
pub(super) mod rows;
pub(super) mod source;
mod sources;

use self::rollup::{Kind, LeftOutFile, RollUpFile, RollUpFileV3, RollUpPlan};
use self::rows::{NamedRow, RowFile};
use self::sources::StandardsFile;

/// The id of a config with no roll-ups.
pub(crate) const SCHEMA_V1: &str = "compliance-site/config/v1";

/// The id of a config whose page has a summary.
pub(crate) const SCHEMA_V2: &str = "compliance-site/config/v2";

/// The id of a config that may name rows of the matrix itself.
pub(crate) const SCHEMA_V3: &str = "compliance-site/config/v3";

/// A config's version, which its `schema` key names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Version {
    /// [`SCHEMA_V1`].
    V1,
    /// [`SCHEMA_V2`].
    V2,
    /// [`SCHEMA_V3`].
    V3,
}

/// The imposed set's root when the config names none.
const DEFAULT_ROOT: &str = "/rules";

/// The trial folder under the imposed set's root when the config names
/// none, as answered on 28 November.
const DEFAULT_TRIAL: &str = "imposed/trial";

/// The age in days after which a run reads stale when the config names
/// none, as answered on 23 November.
const DEFAULT_STALE_AFTER_DAYS: u32 = 7;

/// A `compliance-site/config/v1` file, as a person writes it.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(title = "compliance-site/config/v1")]
pub(crate) struct ConfigFile {
    /// `compliance-site/config/v1`.
    // [`lenient::problem`] checks the id before this type is read.
    #[serde(rename = "schema")]
    _schema: String,
    /// The pages' title, such as `Compliance`.
    title: String,
    /// The most whole days since a report or a suite's run before it reads
    /// stale, 7 when left out.
    #[serde(default)]
    #[schemars(with = "Option<u32>", range(min = 1))]
    stale_after_days: Option<Spanned<u32>>,
    /// Where each repository's report comes from, unless the repository
    /// names its own source. `compliance-site fetch` reads it, and
    /// the build reads only its `every_hours`.
    #[serde(default)]
    source: Option<SourceFile>,
    /// Where the suites' runs come from, which the build checks and does
    /// not read.
    #[serde(default, rename = "audits")]
    _audits: Option<Audits>,
    /// How often the controls job builds the pages.
    #[serde(default)]
    build: Option<Build>,
    /// The imposed rule set that every repository's rules are compared
    /// with.
    imposed: ImposedFile,
    /// Each repository whose report the build reads, in the order the
    /// pages show them.
    #[schemars(with = "Vec<RepositoryFile>")]
    repositories: Vec<Spanned<RepositoryFile>>,
    /// How the Compliance page's matrix draws groups of rules; each group's
    /// rule draws in a row of its own when left out.
    #[serde(default)]
    matrix: Option<MatrixFile>,
}

/// A `compliance-site/config/v2` file, as a person writes it.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(title = "compliance-site/config/v2")]
pub(crate) struct ConfigFileV2 {
    /// `compliance-site/config/v2`.
    // [`lenient::problem`] checks the id before this type is read.
    #[serde(rename = "schema")]
    _schema: String,
    /// The name of the set of repositories the page covers, such as
    /// `platform`, which the page's heading and its coverage card use.
    title: String,
    /// The most whole days since a report or a suite's run before it reads
    /// stale, 7 when left out.
    #[serde(default)]
    #[schemars(with = "Option<u32>", range(min = 1))]
    stale_after_days: Option<Spanned<u32>>,
    /// Where each repository's report comes from, unless the repository
    /// names its own source. `compliance-site fetch` reads it, and
    /// the build reads only its `every_hours`.
    #[serde(default)]
    source: Option<SourceFile>,
    /// Where the suites' runs come from, which the build checks and does
    /// not read.
    #[serde(default, rename = "audits")]
    _audits: Option<Audits>,
    /// How often the controls job builds the pages.
    #[serde(default)]
    build: Option<Build>,
    /// The imposed rule set that every repository's rules are compared
    /// with.
    imposed: ImposedFile,
    /// Each repository whose report the build reads, in the order the
    /// pages show them.
    #[schemars(with = "Vec<RepositoryFileV2>")]
    repositories: Vec<Spanned<RepositoryFileV2>>,
    /// How the Compliance page's matrix draws groups of rules; each group's
    /// rule draws in a row of its own when left out.
    #[serde(default)]
    matrix: Option<MatrixFile>,
    /// The lines of the summary's roll-ups by language and by configuration.
    #[serde(default)]
    rollup: RollUpFile,
    /// The repositories the page leaves out, each with the reason, and how
    /// many private ones it leaves out without naming them.
    #[serde(default)]
    #[schemars(with = "Vec<LeftOutFile>")]
    left_out: Vec<Spanned<LeftOutFile>>,
}

impl From<ConfigFile> for ConfigFileV2 {
    /// The same config with no kind, roll-up or left-out repository.
    fn from(file: ConfigFile) -> Self {
        Self {
            _schema: file._schema,
            title: file.title,
            stale_after_days: file.stale_after_days,
            source: file.source,
            _audits: file._audits,
            build: file.build,
            imposed: file.imposed,
            repositories: file
                .repositories
                .into_iter()
                .map(|repository| {
                    let span = repository.span();
                    let RepositoryFile {
                        name,
                        group,
                        source,
                    } = repository.into_inner();
                    Spanned::new(
                        span,
                        RepositoryFileV2 {
                            name,
                            kind: None,
                            group,
                            source,
                        },
                    )
                })
                .collect(),
            matrix: file.matrix,
            rollup: RollUpFile::default(),
            left_out: Vec::new(),
        }
    }
}

/// A `compliance-site/config/v3` file, as a person writes it.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(title = "compliance-site/config/v3")]
pub(crate) struct ConfigFileV3 {
    /// `compliance-site/config/v3`.
    // [`lenient::problem`] checks the id before this type is read.
    #[serde(rename = "schema")]
    _schema: String,
    /// The name of the set of repositories the page covers, such as
    /// `platform`, which the page's heading and its coverage card use.
    title: String,
    /// The most whole days since a report or a suite's run before it reads
    /// stale, 7 when left out.
    #[serde(default)]
    #[schemars(with = "Option<u32>", range(min = 1))]
    stale_after_days: Option<Spanned<u32>>,
    /// Where each repository's report comes from, unless the repository
    /// names its own source. `compliance-site fetch` reads it, and
    /// the build reads only its `every_hours`.
    #[serde(default)]
    source: Option<SourceFile>,
    /// Where the suites' runs come from, which the build checks and does
    /// not read.
    #[serde(default, rename = "audits")]
    _audits: Option<Audits>,
    /// How often the controls job builds the pages.
    #[serde(default)]
    build: Option<Build>,
    /// The imposed rule set that every repository's rules are compared
    /// with.
    imposed: ImposedFile,
    /// Each repository whose report the build reads, in the order the
    /// pages show them.
    #[schemars(with = "Vec<RepositoryFileV2>")]
    repositories: Vec<Spanned<RepositoryFileV2>>,
    /// How the Compliance page's matrix draws groups of rules, and the rows
    /// that the config itself names; each group's rule draws in a row of its
    /// own when left out.
    #[serde(default)]
    matrix: Option<MatrixFileV3>,
    /// The lines of the summary's roll-ups by language and by configuration.
    #[serde(default)]
    rollup: RollUpFileV3,
    /// The repositories the page leaves out, each with the reason, and how
    /// many private ones it leaves out without naming them.
    #[serde(default)]
    #[schemars(with = "Vec<LeftOutFile>")]
    left_out: Vec<Spanned<LeftOutFile>>,
    /// The repositories that `compliance-site fetch` asks GitHub about for the
    /// newest version of a pinned standard, besides `[imposed] from`.
    #[serde(default)]
    standards: Option<StandardsFile>,
}

impl From<ConfigFileV2> for ConfigFileV3 {
    /// The same config with no row and no source of its own.
    fn from(file: ConfigFileV2) -> Self {
        Self {
            _schema: file._schema,
            title: file.title,
            stale_after_days: file.stale_after_days,
            source: file.source,
            _audits: file._audits,
            build: file.build,
            imposed: file.imposed,
            repositories: file.repositories,
            matrix: file.matrix.map(|matrix| MatrixFileV3 {
                one_row: matrix.one_row,
                written: matrix.written,
                row: Vec::new(),
            }),
            rollup: file.rollup.into(),
            left_out: file.left_out,
            standards: None,
        }
    }
}

/// How the matrix draws groups of rules, as a person writes it.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct MatrixFile {
    /// The paths of the groups whose members draw as one row, such as
    /// `/rules/groups/toolchains`, in the order the matrix lists them. A
    /// report must carry each group, and no rule may be in two of them.
    #[serde(default)]
    #[schemars(with = "Vec<String>")]
    one_row: Vec<Spanned<String>>,
    /// `per-rule`, the default, draws each written rule in a row of its
    /// own; `per-group` draws the written rules of each group as one row.
    #[serde(default)]
    #[schemars(with = "Option<Written>")]
    written: Option<Spanned<String>>,
}

/// How the matrix draws groups of rules, and the rows a v3 config names, as a
/// person writes it.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct MatrixFileV3 {
    /// The paths of the groups whose members draw as one row, such as
    /// `/rules/groups/toolchains`, in the order the matrix lists them. A
    /// report must carry each group, and no rule may be in two of them.
    #[serde(default)]
    #[schemars(with = "Vec<String>")]
    one_row: Vec<Spanned<String>>,
    /// `per-rule`, the default, draws each written rule in a row of its
    /// own; `per-group` draws the written rules of each group as one row.
    #[serde(default)]
    #[schemars(with = "Option<Written>")]
    written: Option<Spanned<String>>,
    /// Each row of rules that the config picks by path, from any group, in
    /// the order the page lists them.
    #[serde(default)]
    #[schemars(with = "Vec<RowFile>")]
    row: Vec<Spanned<RowFile>>,
}

/// How the matrix draws written rules.
#[derive(Clone, Copy, Debug, Default, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum Written {
    /// Each written rule in a row of its own.
    #[default]
    PerRule,
    /// The written rules of each group as one row.
    PerGroup,
}

/// How the matrix draws groups of rules, once read.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Matrix {
    /// The groups whose members draw as one row, in the config's order.
    pub(crate) one_row: Vec<OneRow>,
    /// How the written rules draw.
    pub(crate) written: Written,
    /// The rows the config names, in its order; empty for a v1 or v2 config.
    pub(crate) rows: Vec<NamedRow>,
}

/// A group the config names in `[matrix] one_row`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct OneRow {
    /// The group's path.
    pub(crate) group: String,
    /// The line of the config that names it, from 1.
    pub(crate) line: usize,
}

/// Where a report comes from, which `compliance-site fetch` reads.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(rename = "Source")]
pub(crate) struct SourceFile {
    /// `github-artifact`, `path` or `url`.
    #[schemars(with = "SourceKind")]
    kind: Spanned<SourceKind>,
    /// The workflow file whose newest finished run on the branch holds the
    /// artifact, such as `ci.yml`.
    #[serde(default)]
    #[schemars(with = "Option<String>")]
    workflow: Option<Spanned<String>>,
    /// The artifact's name, such as `rules-report`.
    #[serde(default)]
    #[schemars(with = "Option<String>")]
    artifact: Option<Spanned<String>>,
    /// The branch whose runs count, such as `main`.
    #[serde(default)]
    #[schemars(with = "Option<String>")]
    branch: Option<Spanned<String>>,
    /// The report's path, for the `path` kind, from the config's directory.
    #[serde(default)]
    #[schemars(with = "Option<String>")]
    path: Option<Spanned<String>>,
    /// The report's address, for the `url` kind, which `fetch` does not
    /// read yet.
    // Nothing reads it until the fetch reads a `url` source.
    #[serde(default, rename = "url")]
    #[schemars(with = "Option<String>")]
    _url: Option<Spanned<String>>,
    /// The hours between two runs of the repository's job that makes the
    /// report, such as 24 for a daily job, which the pages word as "runs
    /// daily".
    #[serde(default)]
    #[schemars(with = "Option<u32>", range(min = 1))]
    every_hours: Option<Spanned<u32>>,
}

/// Where a report comes from, once read: only the names its kind uses,
/// each checked at its line of the config.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Source {
    /// The artifact of the newest finished run of a workflow on a branch.
    GithubArtifact {
        /// The workflow's file name, such as `ci.yml`.
        workflow: WorkflowName,
        /// The artifact's name, such as `rules-report`.
        artifact: ArtifactName,
        /// The branch whose runs count, such as `main`.
        branch: BranchName,
    },
    /// A file, from the config's directory, or from the directory
    /// compliance-site started in for a config record.
    Path {
        /// The file's path.
        path: PathBuf,
    },
    /// An address that serves the report, which `fetch` does not read yet.
    Url,
}

/// The kinds of place a report comes from.
#[derive(Clone, Copy, Debug, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum SourceKind {
    /// An artifact of a GitHub Actions run.
    GithubArtifact,
    /// A file.
    Path,
    /// An address that serves the report.
    Url,
}

/// Where the suites' runs come from.
#[derive(Clone, Debug, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(crate) struct Audits {
    /// `board`, for suites in the controls repository's own board, or
    /// `github-artifact`.
    kind: AuditsKind,
    /// The board's directory, for the `board` kind.
    #[serde(default)]
    path: Option<String>,
    /// The artifact's name, for the `github-artifact` kind.
    #[serde(default)]
    artifact: Option<String>,
}

/// The kinds of place the suites' runs come from.
#[derive(Clone, Copy, Debug, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum AuditsKind {
    /// The controls repository's own board.
    Board,
    /// An artifact of a GitHub Actions run.
    GithubArtifact,
}

/// How often the controls job builds the pages.
#[derive(Clone, Debug, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(crate) struct Build {
    /// The hours between two builds, which give the next build's time.
    #[schemars(with = "u32", range(min = 1))]
    every_hours: Spanned<u32>,
}

/// The imposed rule set, as the config names it.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct ImposedFile {
    /// The set's name for people, such as `platform-controls`.
    name: String,
    /// The rules board's origin in identity form, such as
    /// `owner/controls`, which each report's `board.rules_from` must name.
    from: String,
    /// The set's root in the rules board, `/rules` when left out, which
    /// each report's `imposed.root` must name.
    #[serde(default)]
    root: Option<String>,
    /// The folder of rules in trial, which the pages list and leave out of
    /// every count, `<root>/imposed/trial` when left out. It must sit under
    /// `root`.
    #[serde(default)]
    #[schemars(with = "Option<String>")]
    trial: Option<Spanned<String>>,
}

/// One repository, as the config names it.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct RepositoryFile {
    /// The repository's name, `owner/repo`. Its report is
    /// `<reports>/<owner>/<repo>.json`.
    name: String,
    /// The heading the pages show the repository under.
    #[serde(default)]
    group: Option<String>,
    /// Where this repository's report comes from, in place of the
    /// config's `[source]`.
    #[serde(default)]
    source: Option<SourceFile>,
}

/// One repository, as a v2 config names it.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct RepositoryFileV2 {
    /// The repository's name, `owner/repo`. Its report is
    /// `<reports>/<owner>/<repo>.json`.
    name: String,
    /// What the repository is: `command-line-tool`, `service`, `library` or
    /// `standard`, which names its line of the roll-up by tool or service.
    #[schemars(with = "Kind")]
    kind: Option<Kind>,
    /// The heading the pages show the repository under.
    #[serde(default)]
    group: Option<String>,
    /// Where this repository's report comes from, in place of the
    /// config's `[source]`.
    #[serde(default)]
    source: Option<SourceFile>,
}

/// A config the build can use: every default applied and every repository
/// named once.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Config {
    /// The pages' title.
    pub(crate) title: String,
    /// The most whole days before a report or a run reads stale.
    pub(crate) stale_after_days: u32,
    /// The hours between two builds, when the config names them.
    pub(crate) every_hours: Option<u32>,
    /// The imposed rule set.
    pub(crate) imposed: Imposed,
    /// Each repository, in the config's order.
    pub(crate) repositories: Vec<Repository>,
    /// How the matrix draws groups of rules.
    pub(crate) matrix: Matrix,
    /// The summary's roll-ups and the left-out repositories; `None` for a v1
    /// config, whose page has no summary.
    pub(crate) rollups: Option<RollUpPlan>,
    /// The repositories in `[standards] sources`, in the config's order.
    pub(crate) standard_sources: Vec<RepositoryName>,
}

/// The imposed rule set that drift is measured against.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Imposed {
    /// The set's name for people.
    pub(crate) name: String,
    /// The rules board's origin in identity form.
    pub(crate) from: String,
    /// The set's root in the rules board.
    pub(crate) root: String,
    /// The folder of the rules in trial, under `root`, with no trailing
    /// slash.
    pub(crate) trial: String,
}

impl Imposed {
    /// Whether the rule `id` of `source` is in trial: an imposed rule
    /// under the trial folder. A repository's own rule at such a path is
    /// not.
    pub(crate) fn in_trial(&self, id: &str, source: Option<RuleSource>) -> bool {
        source == Some(RuleSource::Imposed)
            && id
                .strip_prefix(self.trial.as_str())
                .is_some_and(|rest| rest.starts_with('/'))
    }
}

/// One repository that the build reads.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Repository {
    /// The repository's name, `owner/repo`.
    pub(crate) name: RepositoryName,
    /// What it is; `None` in a v1 config.
    pub(crate) kind: Option<Kind>,
    /// The heading the pages show it under.
    pub(crate) group: Option<String>,
    /// Where its report comes from: its own source, or else the config's.
    pub(crate) source: Option<Source>,
    /// The hours between two runs of its job, from that source.
    pub(crate) every_hours: Option<u32>,
}

/// A repository's name, `owner/repo`, whose two parts are safe to join
/// onto the reports directory.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct RepositoryName {
    owner: String,
    repo: String,
}

impl RepositoryName {
    /// Returns the name, or `None` when it is not `owner/repo` with an
    /// owner of letters, digits and dashes and a repository of letters,
    /// digits, dots, dashes and underscores that is not `.` or `..`.
    pub(crate) fn parse(text: &str) -> Option<Self> {
        let (owner, repo) = text.split_once('/')?;
        let owner_ok =
            !owner.is_empty() && owner.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
        let repo_ok = !repo.is_empty()
            && repo != "."
            && repo != ".."
            && repo
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'));
        (owner_ok && repo_ok).then(|| Self {
            owner: owner.to_owned(),
            repo: repo.to_owned(),
        })
    }

    /// Returns the owner's part.
    pub(crate) fn owner(&self) -> &str {
        &self.owner
    }

    /// Returns the repository's part.
    pub(crate) fn repo(&self) -> &str {
        &self.repo
    }

    /// Whether `text` names this repository. GitHub names differ only in
    /// the case of ASCII letters for one repository.
    pub(crate) fn matches(&self, text: &str) -> bool {
        text.split_once('/').is_some_and(|(owner, repo)| {
            owner.eq_ignore_ascii_case(&self.owner) && repo.eq_ignore_ascii_case(&self.repo)
        })
    }
}

impl fmt::Display for RepositoryName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}/{}", self.owner, self.repo)
    }
}

/// Where a config's text comes from, which decides what its sources may
/// name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Origin {
    /// A local file, whose sources may name any path.
    File,
    /// A record in a board, which is shared, so its `path` values stay under
    /// the directory compliance-site started in.
    Record,
}

/// Why a config cannot be used, with the line of the text it concerns.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ConfigProblem {
    /// What kind of problem it is.
    pub(crate) kind: ProblemKind,
    /// The line, from 1, or `None` when the problem has no place.
    pub(crate) line: Option<usize>,
    /// What is wrong.
    pub(crate) message: String,
}

/// The kinds of problem a config can have, each with its own code.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ProblemKind {
    /// The config is not TOML, or breaks one of its other rules.
    Invalid,
    /// `schema` at `line` names the id that compliance-site 0.1.0 read.
    OldSchema {
        /// The line of `schema`, from 1.
        line: usize,
    },
    /// The `kind` at `line` of `[source]` or of a repository's source is
    /// `board`, which compliance-site 0.1.0 read.
    BoardSource {
        /// The line of `kind`, from 1.
        line: usize,
    },
    /// `[imposed] trial` is not a folder under `[imposed] root`.
    TrialOutsideRoot,
    /// `[matrix] one_row` names a group that no report carries.
    GroupUnknown,
    /// A rule is in two of the groups `[matrix] one_row` names.
    GroupOverlap,
}

impl ConfigProblem {
    /// An invalid config at `line`.
    const fn invalid(line: Option<usize>, message: String) -> Self {
        Self {
            kind: ProblemKind::Invalid,
            line,
            message,
        }
    }
}

/// Returns the trial folder that `trial` names under `root`, or `<root>/
/// imposed/trial` when it names none.
///
/// # Errors
///
/// Returns a [`ProblemKind::TrialOutsideRoot`] problem at the key's line
/// when the folder is not under `root`, or names `.` or `..`.
fn trial_folder(
    text: &str,
    root: &str,
    trial: Option<&Spanned<String>>,
) -> Result<String, ConfigProblem> {
    // A root of `/` holds every folder, so it is the empty prefix.
    let base = root.trim_end_matches('/');
    let Some(trial) = trial else {
        return Ok(format!("{base}/{DEFAULT_TRIAL}"));
    };
    let folder = trial.get_ref().trim_end_matches('/');
    let under = folder
        .strip_prefix(base)
        .and_then(|rest| rest.strip_prefix('/'))
        .is_some_and(|rest| {
            !rest.is_empty() && rest.split('/').all(|part| !matches!(part, "" | "." | ".."))
        });
    if under {
        Ok(folder.to_owned())
    } else {
        Err(ConfigProblem {
            kind: ProblemKind::TrialOutsideRoot,
            line: Some(line_of(text, trial.span().start)),
            message: format!(
                "[imposed] trial is {}, which is not a folder under the root {root}",
                trial.get_ref()
            ),
        })
    }
}

impl Config {
    /// Reads `text`, a `compliance-site/config/v1`,
    /// `compliance-site/config/v2` or `compliance-site/config/v3` file.
    ///
    /// # Errors
    ///
    /// Returns a [`ConfigProblem`] when the text is not TOML, a key is
    /// unknown or of the wrong type, `schema` names another id, a source's
    /// kind is `board`, a source lacks a key its kind needs or names a
    /// workflow, artifact or branch that breaks its rule, a repository's
    /// name is not `owner/repo`, a repository is named twice, one repository's report is another's fetch record, as for
    /// `owner/app` and `owner/app.fetch`, `[imposed] trial` is not under
    /// `[imposed] root`, or a v2 or v3 config gives a repository no kind or
    /// breaks a rule of [`rollup::plan`], of [`rollup::private_of`], of
    /// [`rows::read`] or of [`sources::read`].
    #[cfg(test)]
    pub(crate) fn parse(text: &str) -> Result<Self, ConfigProblem> {
        Self::parse_from(text, Origin::File)
    }

    /// Reads `text`, a config file or record from `origin`.
    ///
    /// # Errors
    ///
    /// As [`Config::parse`], and also, at the `path` line, when a record's
    /// `path` is absolute or holds `..`.
    pub(crate) fn parse_from(text: &str, origin: Origin) -> Result<Self, ConfigProblem> {
        let version = lenient::version(text)?;
        let (file, left_out_private) = typed(text, version)?;
        let at_least_1 = |value: &Spanned<u32>, key: &str| {
            if *value.get_ref() == 0 {
                Err(ConfigProblem::invalid(
                    Some(line_of(text, value.span().start)),
                    format!("{key} is 0, and it must be at least 1"),
                ))
            } else {
                Ok(*value.get_ref())
            }
        };
        let stale_after_days = file
            .stale_after_days
            .as_ref()
            .map(|days| at_least_1(days, "stale_after_days"))
            .transpose()?
            .unwrap_or(DEFAULT_STALE_AFTER_DAYS);
        let every_hours = file
            .build
            .as_ref()
            .map(|build| at_least_1(&build.every_hours, "[build] every_hours"))
            .transpose()?;
        // `[source]` is checked at its own lines even when every repository
        // names a source of its own.
        let default_source = file
            .source
            .as_ref()
            .map(|source| {
                let every_hours = source
                    .every_hours
                    .as_ref()
                    .map(|hours| at_least_1(hours, "[source] every_hours"))
                    .transpose()?;
                let read = checks::source(text, source, "[source]", origin)?;
                Ok((read, every_hours))
            })
            .transpose()?;
        let mut seen = BTreeSet::new();
        let mut repositories = Vec::with_capacity(file.repositories.len());
        for spanned in file.repositories {
            let line = Some(line_of(text, spanned.span().start));
            let repository = spanned.into_inner();
            let name = RepositoryName::parse(&repository.name).ok_or_else(|| {
                ConfigProblem::invalid(
                    line,
                    format!(
                        "repository {} is not a name of the form owner/repo",
                        repository.name
                    ),
                )
            })?;
            // The fetch removes every file in the owner's directory whose
            // name starts with its temporary prefix, which would be this
            // repository's report and record.
            if name
                .repo()
                .to_ascii_lowercase()
                .starts_with(super::fetch::TEMPORARY_PREFIX)
            {
                return Err(ConfigProblem::invalid(
                    line,
                    format!(
                        "repository {name} starts with {}, the prefix of the fetch's temporary files, which the fetch removes",
                        super::fetch::TEMPORARY_PREFIX
                    ),
                ));
            }
            // GitHub names differ only in case for one repository.
            let lower = name.to_string().to_ascii_lowercase();
            // The report of `<repo>.fetch` would be the fetch record of
            // `<repo>`, at `<owner>/<repo>.fetch.json`.
            let clash = lower
                .strip_suffix(".fetch")
                .filter(|stem| seen.contains(*stem))
                .map(ToOwned::to_owned)
                .or_else(|| {
                    let with = format!("{lower}.fetch");
                    seen.contains(&with).then_some(with)
                });
            if let Some(other) = clash {
                return Err(ConfigProblem::invalid(
                    line,
                    format!(
                        "repository {name} and repository {other} would share one file, because one's report is the other's fetch record"
                    ),
                ));
            }
            if !seen.insert(lower) {
                return Err(ConfigProblem::invalid(
                    line,
                    format!("repository {name} is named twice"),
                ));
            }
            if version != Version::V1 {
                needs_kind(&name, repository.kind, line)?;
            }
            let (source, every_hours) = match &repository.source {
                Some(own) => {
                    let place = format!("the source of repository {name}");
                    let read = checks::source(text, own, &place, origin)?;
                    let every_hours = own
                        .every_hours
                        .as_ref()
                        .map(|hours| at_least_1(hours, "every_hours"))
                        .transpose()?;
                    (Some(read), every_hours)
                }
                None => default_source
                    .clone()
                    .map_or((None, None), |(read, hours)| (Some(read), hours)),
            };
            repositories.push(Repository {
                name,
                kind: repository.kind,
                group: repository.group,
                source,
                every_hours,
            });
        }
        let root = file.imposed.root.unwrap_or_else(|| DEFAULT_ROOT.to_owned());
        let trial = trial_folder(text, &root, file.imposed.trial.as_ref())?;
        let imposed = Imposed {
            name: file.imposed.name,
            from: file.imposed.from,
            root,
            trial,
        };
        let matrix = file
            .matrix
            .map(|matrix| matrix_of(text, matrix, &imposed))
            .transpose()?
            .unwrap_or_default();
        let rollups = match version {
            Version::V1 => None,
            Version::V2 | Version::V3 => Some(rollup::plan(
                text,
                file.rollup,
                (version == Version::V3).then_some(matrix.rows.as_slice()),
                file.left_out,
                left_out_private,
                &seen,
            )?),
        };
        Ok(Self {
            title: file.title,
            stale_after_days,
            every_hours,
            imposed,
            repositories,
            matrix,
            rollups,
            standard_sources: sources::read(text, file.standards)?,
        })
    }
}

/// Reads `text` as a file of `version`, with the number of private
/// repositories it leaves out, which [`rollup::private_of`] reads first.
///
/// # Errors
///
/// As [`rollup::private_of`], and an invalid config when the text is not
/// TOML, or a key is unknown, missing or of the wrong type.
fn typed(text: &str, version: Version) -> Result<(ConfigFileV3, Option<u64>), ConfigProblem> {
    let left_out_private = match version {
        Version::V1 => None,
        Version::V2 | Version::V3 => rollup::private_of(text)?,
    };
    let file = match version {
        Version::V1 => toml::from_str::<ConfigFile>(text)
            .map(|file| ConfigFileV3::from(ConfigFileV2::from(file))),
        Version::V2 => toml::from_str::<ConfigFileV2>(text).map(ConfigFileV3::from),
        Version::V3 => toml::from_str(text),
    }
    .map_err(|error| {
        ConfigProblem::invalid(
            error.span().map(|span| line_of(text, span.start)),
            error.message().trim_end().to_owned(),
        )
    })?;
    Ok((file, left_out_private))
}

/// Checks that a repository of a v2 or v3 config names its kind.
///
/// # Errors
///
/// Returns an invalid config at `line` when `kind` is missing.
fn needs_kind(
    name: &RepositoryName,
    kind: Option<Kind>,
    line: Option<usize>,
) -> Result<(), ConfigProblem> {
    if kind.is_some() {
        return Ok(());
    }
    Err(ConfigProblem::invalid(
        line,
        format!(
            "repository {name} names no kind, which is command-line-tool, service, library or standard"
        ),
    ))
}

/// Reads the `[matrix]` table of `text`.
///
/// # Errors
///
/// Returns an invalid config at the key's line when `written` is neither
/// `per-rule` nor `per-group`, and as [`rows::read`] does.
fn matrix_of(text: &str, matrix: MatrixFileV3, imposed: &Imposed) -> Result<Matrix, ConfigProblem> {
    let written = match matrix.written {
        None => Written::PerRule,
        Some(word) => match word.get_ref().as_str() {
            "per-rule" => Written::PerRule,
            "per-group" => Written::PerGroup,
            other => {
                return Err(ConfigProblem::invalid(
                    Some(line_of(text, word.span().start)),
                    format!("[matrix] written is {other}, and it must be per-rule or per-group"),
                ));
            }
        },
    };
    let one_row = matrix
        .one_row
        .into_iter()
        .map(|group| OneRow {
            line: line_of(text, group.span().start),
            group: group.into_inner(),
        })
        .collect();
    Ok(Matrix {
        one_row,
        written,
        rows: rows::read(text, matrix.row, imposed)?,
    })
}

/// Returns the line, from 1, that holds the byte at `offset` of `text`.
fn line_of(text: &str, offset: usize) -> usize {
    let before = text.get(..offset).unwrap_or(text);
    before.bytes().filter(|byte| *byte == b'\n').count() + 1
}

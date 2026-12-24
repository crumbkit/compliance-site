//! `compliance-site build`: one compliance document from the
//! `rules/report/v3` file that each repository's CI run publishes, and a
//! config that names the repositories and the imposed rule set.
//! `compliance-site fetch` ([`fetch()`]) writes those files from
//! GitHub.
//!
//! [`build`] reads the config, then the report of each repository at
//! `<reports>/<owner>/<repo>.json` and the fetch record beside it, when
//! there is one, and the record of the pinned standards' newest versions, and
//! returns the `compliance-site/compliance/v4` document. A
//! missing or invalid report gives its column a code, and the other columns
//! still render. With `--out`,
//! [`write_out`] writes the document to `<out>/compliance.json` through a
//! temporary file that it renames only once the file is whole, so a failed
//! write leaves the earlier file as it was.
//!
//! The config is a file, or with `--config board:<path>` a record that the
//! build and the fetch read with `board get` from the board that
//! `COMPLIANCE_SITE_BOARD` names, or the personal board. A config read from a
//! file needs no Board, network or token. A config record's `path` sources
//! are read from the directory compliance-site started in, because a record
//! has no directory of its own.

mod config;
mod document;
mod drift;
pub mod fetch;
mod groups;
mod joined;
mod report;
mod rollup;
pub mod site;
mod state;

#[cfg(test)]
mod tests;

use std::fmt;
use std::path::{Path, PathBuf};

use crumbkit::help::FileFormat;
use crumbkit::{Code, Document, Failure, Program, Prose, Recovery, Then};

pub(crate) use self::config::RepositoryName;
pub use self::config::source::{BoardAccess, ConfigSource};
use self::config::source::{problem_error, read_config};
pub use self::document::{
    BuildRun, BuildWarning, Cell, ComplianceDocument, INVALID_REPORT, ImposedSet, NEWEST_UNKNOWN,
    NO_REPORT, REPORTS_DISAGREE, RULE_UNKNOWN, ReportCounts, ReportState, RepositoryColumn, Row,
    Section, SiteFiles, StandardPin, StandardVersion, StateCounts,
};
pub use self::drift::Drift;
pub use self::fetch::record::{FetchRecord, FetchedRun};
pub use self::fetch::standards::{
    NewestBy, NewestVersion, PinRead, StandardSource, StandardsRecord,
};
pub use self::fetch::{FetchRequest, FetchRow, FetchState, Fetched, fetch};
pub use self::groups::{Group, GroupCell, GroupState};
pub use self::joined::{JoinedBy, JoinedCell, JoinedRow, NamedMatrixRow, NamedMatrixRule};
pub use self::report::{
    BrokenLink, Differs, FailedCase, FileOver, Finding, Lack, LevelOver, MeasureValue, Omitted,
    OwedBy, Pin, Refused, ResultCounts, RuleFacts, RuleResult, RuleSource, SourceRun, SuiteRun,
    Target, TooDeep, ZeroRead,
};
pub use self::rollup::{
    Kind, KindLine, LeftOut, LineCell, LineMeasure, LineState, ReportSource, RollUpLine, RollUps,
};
pub use self::state::CellState;

/// The code of a config that cannot be read or used.
pub const CONFIG_INVALID: Code = Code::from_spelling("compliance-site::compliance::config_invalid");

/// The code of a config whose `[imposed] trial` is not a folder under its
/// `[imposed] root`.
pub const TRIAL_OUTSIDE_ROOT: Code =
    Code::from_spelling("compliance-site::compliance::trial_outside_root");

/// The code of a config whose `[matrix] one_row`, or whose line of a
/// roll-up, names a group that no report carries.
pub const GROUP_UNKNOWN: Code = Code::from_spelling("compliance-site::compliance::group_unknown");

/// The code of a config whose `[matrix] one_row` names two groups that share
/// a rule or a suite.
pub const GROUP_OVERLAP: Code = Code::from_spelling("compliance-site::compliance::group_overlap");

/// The code of an `--out` directory that the document cannot be written
/// into.
pub const OUT_FAILED: Code = Code::from_spelling("compliance-site::compliance::out_failed");

/// The code of a binary whose embedded page has no place for the
/// document, so `--out` writes only `compliance.json`.
pub const NO_PAGE: Code = Code::from_spelling("compliance-site::compliance::no_page");

/// The code of a config record that the board does not hold, or that Board
/// refused to read.
pub const NO_CONFIG: Code = Code::from_spelling("compliance-site::compliance::no_config");

/// The code of a config record whose Board cannot be found or started.
pub const NO_BOARD: Code = Code::from_spelling("compliance-site::compliance::no_board");

/// The prefix of `--config` that names a record in the board.
pub const BOARD_CONFIG_PREFIX: &str = "board:";

/// The name of the document that `--out` writes.
pub const OUT_FILE: &str = "compliance.json";

/// The document that `compliance-site build` prints.
pub(crate) const COMPLIANCE_BUILD: Document<Prose<ComplianceDocument>> = Document::new(
    "compliance-site",
    "compliance",
    4,
    "Each repository's report as a column and each rule and suite as a row, with each cell's state, each group's roll-up, the rows the config names, the summary's roll-ups by language, kind and configuration, the standards each repository pins with their newest versions, and where each repository differs from the imposed rule set.",
);

/// The config file that may name rows of the matrix itself, which
/// `compliance-site build --config` reads.
pub(crate) const COMPLIANCE_CONFIG_V3: FileFormat = FileFormat::new(
    Document::<config::ConfigFileV3>::new(
        "compliance-site",
        "config",
        3,
        "The TOML file that names the repositories a compliance build reads, the imposed rule set and how old a report or run may be before it reads stale, with each repository's kind, the matrix rows the config names itself, the sources of pinned standards that a fetch asks GitHub about, the summary's roll-ups and the repositories the page leaves out.",
    ),
);

/// The config file with a summary and no row of its own, which
/// `compliance-site build --config` still reads.
pub(crate) const COMPLIANCE_CONFIG_V2: FileFormat = FileFormat::new(
    Document::<config::ConfigFileV2>::new(
        "compliance-site",
        "config",
        2,
        "The TOML file that names the repositories a compliance build reads, the imposed rule set and how old a report or run may be before it reads stale, with each repository's kind, the summary's roll-ups and the repositories the page leaves out.",
    ),
);

/// The config file with no summary, which `compliance-site build --config`
/// still reads.
pub(crate) const COMPLIANCE_CONFIG: FileFormat = FileFormat::new(
    Document::<config::ConfigFile>::new(
        "compliance-site",
        "config",
        1,
        "The TOML file that names the repositories a compliance build reads, the imposed rule set and how old a report or run may be before it reads stale.",
    ),
);

/// What `compliance-site build` is given.
#[derive(Clone, Debug)]
pub struct BuildRequest {
    /// The config file or record.
    pub config: ConfigSource,
    /// The Board that reads a config record.
    pub board: BoardAccess,
    /// The directory that holds `<owner>/<repo>.json` for each repository.
    pub reports: PathBuf,
    /// When the build runs.
    pub built_at: jiff::Timestamp,
    /// The controls job's run's label.
    pub build_run: Option<String>,
    /// The controls job's run's address.
    pub build_url: Option<String>,
    /// The imposed set's current commit.
    pub rules_commit: Option<String>,
    /// The branch of the imposed set's repository that the build reads.
    pub rules_branch: Option<String>,
}

/// Why a compliance build or fetch gave no document.
#[derive(Debug, Failure)]
pub enum ComplianceError {
    /// The config cannot be read, is not TOML, or breaks the config's
    /// rules.
    #[failure(
        code = CONFIG_INVALID,
        recovery = Recovery::after("fix the config at the line named", Then::Retry),
        field(line = line.map_or(crumbkit::FieldValue::Null, |line| crumbkit::FieldValue::from(u64::try_from(line).unwrap_or(u64::MAX)))),
    )]
    ConfigInvalid {
        /// The line, from 1, or `None` when the problem has no place.
        line: Option<usize>,
        /// What is wrong.
        message: String,
    },
    /// The config names the id that compliance-site 0.1.0 read.
    #[failure(
        code = CONFIG_INVALID,
        recovery = Recovery::after("write schema = \"compliance-site/config/v1\" at the line named", Then::Retry),
        field(line = u64::try_from(*line).unwrap_or(u64::MAX)),
    )]
    ConfigOldSchema {
        /// The line of `schema`, from 1.
        line: usize,
        /// What is wrong.
        message: String,
    },
    /// A source's kind is `board`, which compliance-site 0.1.0 read.
    #[failure(
        code = CONFIG_INVALID,
        recovery = Recovery::after("name the report's file with kind = \"path\" and path, or its CI artifact with kind = \"github-artifact\", workflow, artifact and branch", Then::Retry),
        field(line = u64::try_from(*line).unwrap_or(u64::MAX)),
    )]
    ConfigBoardSource {
        /// The line of the source's `kind`, from 1.
        line: usize,
        /// What is wrong.
        message: String,
    },
    /// The config's `[imposed] trial` is not a folder under its `[imposed]
    /// root`.
    #[failure(
        code = TRIAL_OUTSIDE_ROOT,
        recovery = Recovery::after("name a folder under [imposed] root in [imposed] trial, or leave it out for <root>/imposed/trial", Then::Retry),
        field(line = line.map_or(crumbkit::FieldValue::Null, |line| crumbkit::FieldValue::from(u64::try_from(line).unwrap_or(u64::MAX)))),
    )]
    TrialOutsideRoot {
        /// The line, from 1, of the `trial` key.
        line: Option<usize>,
        /// What is wrong.
        message: String,
    },
    /// The config's `[matrix] one_row`, or a line of a roll-up, names a group
    /// that no report carries.
    #[failure(
        code = GROUP_UNKNOWN,
        recovery = Recovery::after("fix the group's path in the config, or write the group record", Then::Retry),
        field(line = line.map_or(crumbkit::FieldValue::Null, |line| crumbkit::FieldValue::from(u64::try_from(line).unwrap_or(u64::MAX)))),
    )]
    GroupUnknown {
        /// The line, from 1, that names the group.
        line: Option<usize>,
        /// What is wrong.
        message: String,
    },
    /// The config's `[matrix] one_row` names two groups that share a rule
    /// or a suite.
    #[failure(
        code = GROUP_OVERLAP,
        recovery = Recovery::after("narrow one group's members so each rule and suite draws in one row", Then::Retry),
        field(line = line.map_or(crumbkit::FieldValue::Null, |line| crumbkit::FieldValue::from(u64::try_from(line).unwrap_or(u64::MAX)))),
    )]
    GroupOverlap {
        /// The line, from 1, that names the second group.
        line: Option<usize>,
        /// What is wrong.
        message: String,
    },
    /// The document cannot be written into the `--out` directory.
    #[failure(
        code = OUT_FAILED,
        recovery = Recovery::after("create the directory or make it writable", Then::Retry),
    )]
    OutFailed {
        /// What failed.
        message: String,
    },
    /// The page embedded in the binary has no place for the document, so
    /// only `compliance.json` was written.
    #[failure(
        code = NO_PAGE,
        recovery = Recovery::program(Program::new("pnpm"), ["--dir", "ui", "run", "build"]),
    )]
    NoPage,
    /// The board does not hold the config record, or Board refused to read
    /// it. Nothing was written.
    #[failure(
        code = NO_CONFIG,
        recovery = Recovery::after("put the config record in the board, or name the one it holds", Then::Retry),
        field(board_code = code.as_deref().map_or(crumbkit::FieldValue::Null, crumbkit::FieldValue::from)),
    )]
    NoConfig {
        /// Board's code, when it printed one.
        code: Option<String>,
        /// What is wrong.
        message: String,
    },
    /// Board, which reads the config record, cannot be found or started.
    /// Nothing was written.
    #[failure(
        code = NO_BOARD,
        recovery = Recovery::after("install Board, or set COMPLIANCE_SITE_BOARD_PROGRAM to its path", Then::Retry),
    )]
    NoBoard {
        /// What failed.
        message: String,
    },
    /// gh, which the fetch reads GitHub through, does not start. Nothing
    /// was written.
    #[failure(
        code = fetch::NO_GH,
        recovery = Recovery::after("install gh on PATH, give it a token with Actions read on each repository in GH_TOKEN", Then::Retry),
    )]
    NoGh {
        /// What failed.
        message: String,
    },
    /// Another fetch holds the lock of the reports directory. Nothing was
    /// written.
    #[failure(
        code = fetch::FETCH_BUSY,
        recovery = Recovery::after("wait for the other fetch to end", Then::Retry),
    )]
    FetchBusy {
        /// The lock file.
        lock: PathBuf,
    },
    /// The fetch cannot create the reports directory or its lock file, or
    /// cannot take the lock. Nothing was written.
    #[failure(
        code = fetch::WRITE_FAILED,
        recovery = Recovery::after("make the reports directory writable", Then::Retry),
    )]
    FetchLockUnwritable {
        /// The lock file.
        lock: PathBuf,
        /// What failed.
        message: String,
    },
    /// The fetch cannot write the standards record. The reports it fetched
    /// are in place, and the record of an earlier fetch is as it was.
    #[failure(
        code = fetch::WRITE_FAILED,
        recovery = Recovery::after("make the reports directory writable", Then::Retry),
    )]
    StandardsUnwritable {
        /// What failed.
        message: String,
    },
}

/// The end of each error line whose failure wrote no file.
const NOTHING_WRITTEN: &str = "; nothing was written";

impl fmt::Display for ComplianceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ConfigInvalid {
                line: Some(line),
                message,
            } => write!(f, "the config is invalid at line {line}: {message}"),
            Self::ConfigInvalid {
                line: None,
                message,
            } => write!(f, "the config is invalid: {message}"),
            Self::ConfigOldSchema { line, message } | Self::ConfigBoardSource { line, message } => {
                write!(
                    f,
                    "the config is invalid at line {line}: {message}{NOTHING_WRITTEN}"
                )
            }
            Self::TrialOutsideRoot {
                line: Some(line),
                message,
            }
            | Self::GroupUnknown {
                line: Some(line),
                message,
            }
            | Self::GroupOverlap {
                line: Some(line),
                message,
            } => write!(
                f,
                "the config is invalid at line {line}: {message}{NOTHING_WRITTEN}"
            ),
            Self::TrialOutsideRoot {
                line: None,
                message,
            }
            | Self::GroupUnknown {
                line: None,
                message,
            }
            | Self::GroupOverlap {
                line: None,
                message,
            } => write!(f, "the config is invalid: {message}{NOTHING_WRITTEN}"),
            Self::OutFailed { message } => write!(
                f,
                "cannot write the site: {message}; the earlier file that failed to be replaced is unchanged"
            ),
            Self::NoPage => write!(
                f,
                "the page embedded in compliance-site has no place for the document, so only {OUT_FILE} was written; build compliance-site again after the page is rebuilt"
            ),
            Self::NoGh { message } => write!(f, "gh does not start: {message}{NOTHING_WRITTEN}"),
            Self::FetchBusy { lock } => write!(
                f,
                "another fetch holds {}, so this fetch did not start{NOTHING_WRITTEN}",
                lock.display()
            ),
            Self::FetchLockUnwritable { lock, message } => write!(
                f,
                "the fetch cannot open its lock {}: {message}{NOTHING_WRITTEN}",
                lock.display()
            ),
            Self::StandardsUnwritable { message } => write!(
                f,
                "the fetch cannot write the standards record: {message}; the reports are written, and an earlier record is unchanged"
            ),
            Self::NoConfig { message, .. } => write!(f, "{message}{NOTHING_WRITTEN}"),
            Self::NoBoard { message } => {
                write!(f, "Board does not start: {message}{NOTHING_WRITTEN}")
            }
        }
    }
}

impl std::error::Error for ComplianceError {}

/// Builds the compliance document that `request` asks for.
///
/// # Errors
///
/// Returns [`ComplianceError::ConfigInvalid`] when the config cannot be
/// read or used, [`ComplianceError::ConfigOldSchema`] when it names the id
/// that compliance-site 0.1.0 read, [`ComplianceError::ConfigBoardSource`]
/// when a source's kind is `board`, and [`ComplianceError::TrialOutsideRoot`]
/// when its trial folder is not under its root. Returns
/// [`ComplianceError::GroupUnknown`]
/// when its `[matrix] one_row` or a line of a roll-up names a group no
/// report carries, and
/// [`ComplianceError::GroupOverlap`] when it names two groups that share a
/// rule. A report that is missing or invalid gives its column a code and is
/// no error.
pub fn build(request: &BuildRequest) -> Result<ComplianceDocument, ComplianceError> {
    let loaded = read_config(&request.config, &request.board)?;
    let config = loaded.config;
    let reads: Vec<_> = config
        .repositories
        .iter()
        .map(|repository| {
            let name = repository.name.to_string();
            let dir = request.reports.join(repository.name.owner());
            let report = dir.join(format!("{}.json", repository.name.repo()));
            let record = dir.join(format!("{}.fetch.json", repository.name.repo()));
            document::Read {
                report: report::read(&report, &name),
                fetch: fetch::record::read(&record, &repository.name),
            }
        })
        .collect();
    let reports: Vec<&report::Report> = reads
        .iter()
        .filter_map(|read| read.report.as_ref().ok())
        .collect();
    // A missing report carries nothing, but one that is present and
    // unreadable may carry a group the config names.
    let unreadable = reads.iter().any(|read| {
        matches!(
            read.report,
            Err(report::Unread::Older { .. } | report::Unread::Invalid { .. })
        )
    });
    joined::check(&config.matrix, &reports, unreadable).map_err(problem_error)?;
    if let Some(plan) = &config.rollups {
        rollup::check(plan, &reports, reports.len() == reads.len()).map_err(problem_error)?;
    }
    let inputs = document::Inputs {
        built_at: request.built_at,
        build_run: request.build_run.clone(),
        build_url: request.build_url.clone(),
        rules_commit: request.rules_commit.clone(),
        rules_branch: request.rules_branch.clone(),
        config: loaded.record,
        // A record that cannot be read says as little as a missing one.
        standards: fetch::standards::read(&request.reports).ok().flatten(),
    };
    Ok(document::build(&config, &reads, &inputs))
}

impl ComplianceDocument {
    /// Returns a line for each of the document's warnings, as the text
    /// output prints them on standard error.
    #[must_use]
    pub fn warning_lines(&self) -> Vec<String> {
        self.warnings
            .iter()
            .map(|warning| format!("Warning {}: {}", warning.code, warning.message))
            .collect()
    }

    /// Returns the document as the JSON that `compliance-site build
    /// --json` prints, which `--out` writes to `compliance.json`.
    #[must_use]
    pub fn to_json(&self) -> Vec<u8> {
        /// The prose document, with no failures.
        #[derive(serde::Serialize)]
        struct Whole<'a> {
            schema: String,
            data: &'a ComplianceDocument,
            failures: [(); 0],
        }
        // serde_json fails only on a map key that is not a string, and the
        // document's keys are all strings.
        let mut bytes = serde_json::to_vec(&Whole {
            schema: format!(
                "{}/{}/v{}",
                COMPLIANCE_BUILD.component(),
                COMPLIANCE_BUILD.name(),
                COMPLIANCE_BUILD.version()
            ),
            data: self,
            failures: [],
        })
        .unwrap_or_default();
        bytes.push(b'\n');
        bytes
    }
}

/// The files that [`write_out`] wrote.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Written {
    /// The path of `compliance.json`.
    pub document: PathBuf,
    /// The path of `compliance.html`.
    pub page: PathBuf,
    /// How many bytes `compliance.html` holds.
    pub page_bytes: u64,
}

impl Written {
    /// Whether the page is over the most bytes a Flare share holds.
    #[must_use]
    pub const fn over_flare_cap(&self) -> bool {
        self.page_bytes > site::FLARE_CAP
    }

    /// Returns the codes of the warnings about the page.
    #[must_use]
    pub fn warnings(&self) -> Vec<Code<'static>> {
        if self.over_flare_cap() {
            vec![site::OVER_FLARE_CAP]
        } else {
            Vec::new()
        }
    }

    /// Returns the files as the printed document's `site` names them.
    #[must_use]
    pub fn files(&self) -> SiteFiles {
        SiteFiles {
            document: self.document.display().to_string(),
            page: self.page.display().to_string(),
            page_bytes: self.page_bytes,
            warnings: self
                .warnings()
                .iter()
                .map(|code| code.as_str().to_owned())
                .collect(),
        }
    }

    /// Returns the line that the text output prints after a build with
    /// `--out`: both files, the page's size and, for a page over Flare's
    /// cap, the warning.
    #[must_use]
    pub fn note(&self) -> String {
        let mut note = format!(
            "Wrote {} and {}, {} bytes",
            self.document.display(),
            self.page.display(),
            self.page_bytes
        );
        if self.over_flare_cap() {
            note.push_str(&format!(
                ". Warning {}: {} is over Flare's 4 MiB cap, so publish it as a workflow artifact only",
                site::OVER_FLARE_CAP.as_str(),
                site::PAGE_FILE
            ));
        }
        note
    }
}

/// Writes `document` to `compliance.json` in `out`, then the page that
/// draws it, built from the page embedded in the binary, to
/// `compliance.html`. Each goes through a temporary file in `out` that is
/// renamed over the old file only once it is whole.
///
/// # Errors
///
/// Returns [`ComplianceError::OutFailed`] when `out` is missing or a file
/// cannot be written or renamed; the file that failed is then unchanged.
/// Returns [`ComplianceError::NoPage`] when the embedded page has no place
/// for the document, after `compliance.json` is written.
pub fn write_out(out: &Path, document: &ComplianceDocument) -> Result<Written, ComplianceError> {
    write_out_with(out, document, site::BUNDLE)
}

/// Writes as [`write_out`] does, with `template` in place of the page
/// embedded in the binary.
///
/// # Errors
///
/// As [`write_out`].
pub fn write_out_with(
    out: &Path,
    document: &ComplianceDocument,
    template: &[u8],
) -> Result<Written, ComplianceError> {
    let json = document.to_json();
    let document_path = write_file(out, OUT_FILE, &json)?;
    let page = site::page(template, &json).ok_or(ComplianceError::NoPage)?;
    let page_path = write_file(out, site::PAGE_FILE, &page)?;
    Ok(Written {
        document: document_path,
        page: page_path,
        page_bytes: u64::try_from(page.len()).unwrap_or(u64::MAX),
    })
}

/// Writes `bytes` to `name` in `out` through a temporary file that is
/// renamed over the old file only once it is whole.
fn write_file(out: &Path, name: &str, bytes: &[u8]) -> Result<PathBuf, ComplianceError> {
    let failed = |error: std::io::Error| ComplianceError::OutFailed {
        message: format!("{}: {error}", out.join(name).display()),
    };
    let path = out.join(name);
    crate::files::write_whole(out, ".compliance-", &path, bytes).map_err(failed)?;
    Ok(path)
}

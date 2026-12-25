//! [`ComplianceError`], why a compliance build or fetch gave no document,
//! with the code, the recovery and the fields of each failure, and the line
//! that each one prints.

use std::fmt;
use std::path::PathBuf;

use crumbkit::{Failure, Program, Recovery, Then};

use super::{
    CONFIG_INVALID, GROUP_OVERLAP, GROUP_UNKNOWN, NO_BOARD, NO_CONFIG, NO_PAGE, OUT_FAILED,
    OUT_FILE, TRIAL_OUTSIDE_ROOT, fetch,
};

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
        field(trial = trial.as_str()),
        field(root = root.as_str()),
    )]
    TrialOutsideRoot {
        /// The line, from 1, of the `trial` key.
        line: Option<usize>,
        /// The folder that `[imposed] trial` names.
        trial: String,
        /// The folder that `[imposed] root` names.
        root: String,
        /// What is wrong.
        message: String,
    },
    /// The config's `[matrix] one_row`, or a line of a roll-up, names a group
    /// that no report carries.
    #[failure(
        code = GROUP_UNKNOWN,
        recovery = Recovery::after("fix the group's path in the config, or write the group record", Then::Retry),
        field(line = line.map_or(crumbkit::FieldValue::Null, |line| crumbkit::FieldValue::from(u64::try_from(line).unwrap_or(u64::MAX)))),
        field(group = group.as_str()),
    )]
    GroupUnknown {
        /// The line, from 1, that names the group.
        line: Option<usize>,
        /// The group's path, which no report carries.
        group: String,
        /// What is wrong.
        message: String,
    },
    /// The config's `[matrix] one_row` names two groups that share a rule
    /// or a suite.
    #[failure(
        code = GROUP_OVERLAP,
        recovery = Recovery::after("narrow one group's members so each rule and suite draws in one row", Then::Retry),
        field(line = line.map_or(crumbkit::FieldValue::Null, |line| crumbkit::FieldValue::from(u64::try_from(line).unwrap_or(u64::MAX)))),
        field(member = member.as_str()),
        field(groups = crumbkit::FieldValue::list(groups)),
    )]
    GroupOverlap {
        /// The line, from 1, that names the second group.
        line: Option<usize>,
        /// The rule or suite that both groups hold.
        member: String,
        /// The two groups' paths, in the order the config names them.
        groups: [String; 2],
        /// What is wrong.
        message: String,
    },
    /// The document cannot be written into the `--out` directory.
    #[failure(
        code = OUT_FAILED,
        recovery = Recovery::after("create the directory or make it writable", Then::Retry),
        field(path = path.to_string_lossy()),
    )]
    OutFailed {
        /// The file that was not written.
        path: PathBuf,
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
        field(record = record.as_str()),
        field(board = board.as_deref().map_or(crumbkit::FieldValue::Null, |board| crumbkit::FieldValue::from(board.to_string_lossy()))),
    )]
    NoConfig {
        /// Board's code, when it printed one.
        code: Option<String>,
        /// The config record's path in the board.
        record: String,
        /// The board's directory, or `None` for the personal board.
        board: Option<PathBuf>,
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
        field(lock = lock.to_string_lossy()),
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
        field(lock = lock.to_string_lossy()),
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
                ..
            }
            | Self::GroupUnknown {
                line: Some(line),
                message,
                ..
            }
            | Self::GroupOverlap {
                line: Some(line),
                message,
                ..
            } => write!(
                f,
                "the config is invalid at line {line}: {message}{NOTHING_WRITTEN}"
            ),
            Self::TrialOutsideRoot {
                line: None,
                message,
                ..
            }
            | Self::GroupUnknown {
                line: None,
                message,
                ..
            }
            | Self::GroupOverlap {
                line: None,
                message,
                ..
            } => write!(f, "the config is invalid: {message}{NOTHING_WRITTEN}"),
            Self::OutFailed { message, .. } => write!(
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

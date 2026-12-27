//! compliance-site builds a one-file compliance page from the rules reports
//! of many repositories. `compliance-site fetch` downloads each repository's
//! newest rules report from GitHub or copies it from a path, and
//! `compliance-site build` joins them into one compliance document and the
//! page that draws it.
//!
//! The library holds the whole program, and the `compliance-site` binary
//! calls [`run_from`]. It exports the [`compliance`], [`commit`] and
//! [`spawn`] modules for the program's tests. Its API makes no stability
//! promise.

#![cfg_attr(test, allow(clippy::disallowed_methods, reason = "BASE-5: test code"))]

mod cli;
pub mod commit;
pub mod compliance;
mod environment;
mod files;
mod lock;
pub mod spawn;
#[cfg(test)]
mod tests;

use std::ffi::OsString;
use std::io::Write as _;
use std::path::PathBuf;
use std::process::ExitCode;

use clap::CommandFactory as _;
use crumbkit::{Call, Code, Failure, Recovery};
use starmap::Env as _;

use crate::cli::{
    BuildArgs, CommandsCommand, CompletionCommand, EnvironmentVerb, FetchArgs, FiguresCommand,
    Resource, RunsCommand, SchemasCommand, SelfCommand,
};
pub use crate::cli::{Cli, TOOL};
use crate::environment::Environment;

/// The code of a variable that compliance-site reads whose value
/// starmap.toml refuses.
pub const ENVIRONMENT_INVALID: Code = Code::from_spelling("compliance-site::environment::invalid");

/// Every failure code that compliance-site declares, in one list for each
/// error type.
pub const CODES: &[&[Code<'static>]] =
    &[compliance::ComplianceError::CODES, EnvironmentError::CODES];

/// A variable that compliance-site reads has a value that starmap.toml
/// refuses.
#[derive(Debug, Failure)]
pub enum EnvironmentError {
    /// starmap.toml refuses the variable's value.
    #[failure(
        code = ENVIRONMENT_INVALID,
        recovery = Recovery::Run(Call::new(&["self", "environment", "list"])),
    )]
    Invalid(starmap::ReadError),
}

impl std::fmt::Display for EnvironmentError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Invalid(error) => write!(f, "{error}"),
        }
    }
}

impl std::error::Error for EnvironmentError {}

/// Runs compliance-site on `args`, whose first item is the program's name,
/// with `vars` as its process environment, and returns the process's exit
/// code. `main` reads the environment once (BASE-6), and compliance-site
/// reads the variables that starmap.toml declares from `vars`.
///
/// `crumbkit::parse_from` prints help, the version or a refused command
/// line and returns its exit code. `crumbkit::finish` prints the result or
/// the failure in the format that the output flags choose.
#[must_use = "the exit code reports how the command ended, so return it from main"]
pub fn run_from<I, T>(args: I, vars: &[(OsString, OsString)]) -> ExitCode
where
    I: IntoIterator<Item = T>,
    T: Into<OsString>,
{
    let (cli, mut run) = match crumbkit::parse_from::<Cli>(&TOOL, args) {
        Ok(parsed) => parsed,
        Err(stop) => return stop.exit_code(),
    };
    // Each command reads the command tree through `&mut run`, so it runs
    // before `finish` takes `run`.
    match cli.resource {
        Resource::Build(args) => {
            // A config file needs no Board, so only a config record reads
            // the environment that finds one.
            let board = match &args.config {
                compliance::ConfigSource::File(_) => Ok(compliance::BoardAccess::none()),
                compliance::ConfigSource::Board(_) => Environment::from_vars(vars.iter().cloned())
                    .map(|environment| board_access(&environment)),
            };
            match board {
                Ok(board) => {
                    let result = build(&args, board);
                    crumbkit::finish(run, compliance::COMPLIANCE_BUILD, result)
                }
                Err(error) => run.fail(
                    &mut crumbkit::Sink::standard(),
                    &EnvironmentError::Invalid(error),
                ),
            }
        }
        Resource::Fetch(args) => fetch(run, &args, vars),
        Resource::Commands {
            command: CommandsCommand::List(args),
        } => {
            let result = crumbkit::commands::list(&mut run, &TOOL, &args);
            crumbkit::finish(run, crumbkit::commands::COMMANDS_LIST, result)
        }
        Resource::Completion { command } => match command {
            CompletionCommand::Install(args) => {
                let result = crumbkit::completion::install(Cli::command, &args);
                crumbkit::finish(run, crumbkit::completion::COMPLETION_INSTALL, result)
            }
            CompletionCommand::Check(args) => {
                let result = crumbkit::completion::check(Cli::command, &args);
                crumbkit::finish(run, crumbkit::completion::COMPLETION_CHECK, result)
            }
            CompletionCommand::Print(args) => {
                let result = crumbkit::completion::print(Cli::command, &args);
                crumbkit::finish(run, crumbkit::completion::COMPLETION_PRINT, result)
            }
        },
        Resource::Schemas { command } => match command {
            SchemasCommand::List(args) => {
                let result = crumbkit::schemas::list(&mut run, &TOOL, &args);
                crumbkit::finish(run, crumbkit::schemas::SCHEMAS_LIST, result)
            }
            SchemasCommand::Show(args) => {
                let result = crumbkit::schemas::show(&mut run, &TOOL, &args);
                crumbkit::finish(run, crumbkit::schemas::SCHEMAS_SHOW, result)
            }
        },
        Resource::SelfCommand { command } => self_command(run, command, vars),
    }
}

/// Runs one of compliance-site's `self` commands: `self environment list`
/// through crumbkit-starmap, and the commands that read compliance-site's
/// usage log through crumbkit-usage. Returns the process's exit code.
fn self_command(
    mut run: crumbkit::Run,
    command: SelfCommand,
    vars: &[(OsString, OsString)],
) -> ExitCode {
    match command {
        SelfCommand::Environment {
            verb: EnvironmentVerb::List,
        } => {
            let result =
                crumbkit_starmap::environment(&mut run, <Environment as starmap::Env>::SPEC, vars);
            crumbkit::finish(run, crumbkit_starmap::SELF_ENVIRONMENT_LIST, result)
        }
        SelfCommand::Usage(args) => {
            let result = Ok::<_, crumbkit::Error>(crumbkit_usage::findings(&mut run, &TOOL, &args));
            crumbkit::finish(run, crumbkit_usage::SELF_USAGE, result)
        }
        SelfCommand::Figures {
            command: FiguresCommand::List(args),
        } => {
            let result = Ok::<_, crumbkit::Error>(crumbkit_usage::figures(&mut run, &TOOL, &args));
            crumbkit::finish(run, crumbkit_usage::SELF_FIGURES_LIST, result)
        }
        SelfCommand::Runs {
            command: RunsCommand::List(args),
        } => {
            let result = Ok::<_, crumbkit::Error>(crumbkit_usage::runs(&mut run, &TOOL, &args));
            crumbkit::finish(run, crumbkit_usage::SELF_RUNS_LIST, result)
        }
        SelfCommand::Runs {
            command: RunsCommand::Export(args),
        } => crumbkit_usage::export(run, &args),
    }
}

/// Runs `compliance-site build`: builds the document, and with `--out`
/// writes it and the page that draws it, naming both files and the page's
/// size, with any warning about the page, in the text output's note and in
/// the printed document's `site`. Each warning that two reports disagree
/// about a rule prints in the note too, on its own line.
fn build(
    args: &BuildArgs,
    board: compliance::BoardAccess,
) -> Result<crumbkit::Prose<compliance::ComplianceDocument>, compliance::ComplianceError> {
    let request = compliance::BuildRequest {
        config: args.config.clone(),
        board,
        reports: args.reports.clone(),
        built_at: args.built_at.unwrap_or_else(crumbkit_clock::timestamp),
        build_run: args.build_run.clone(),
        build_url: args.build_url.clone(),
        rules_commit: args.rules_commit.clone().map(commit::Commit::into_string),
        rules_branch: args.rules_branch.clone(),
    };
    let mut document = compliance::build(&request)?;
    let mut notes: Vec<String> = document.warning_lines();
    if let Some(out) = &args.out {
        let written = compliance::write_out(out, &document)?;
        document.site = Some(written.files());
        notes.insert(0, written.note());
    }
    let prose = crumbkit::Prose::new(document);
    Ok(if notes.is_empty() {
        prose
    } else {
        prose.note(notes.join("\n"))
    })
}

/// Runs `compliance-site fetch` with the gh found on the `PATH` of `vars`,
/// and prints a line per repository, failed ones first, as many as its page
/// asks for; it fetches every one. A note on standard error names each
/// source of a pinned standard that the config does not.
fn fetch(mut run: crumbkit::Run, args: &FetchArgs, vars: &[(OsString, OsString)]) -> ExitCode {
    let environment = match Environment::from_vars(vars.iter().cloned()) {
        Ok(environment) => environment,
        Err(error) => {
            return run.fail(
                &mut crumbkit::Sink::standard(),
                &EnvironmentError::Invalid(error),
            );
        }
    };
    let launch = launch_directory();
    let request = compliance::FetchRequest {
        config: args.config.clone(),
        board: board_access(&environment),
        reports: args.reports.clone(),
        gh: spawn::Program::at_launch("gh", launch.as_deref(), environment.path()),
        fetched_at: crumbkit_clock::timestamp(),
    };
    let result = compliance::fetch(&request);
    let note = result.as_ref().ok().and_then(compliance::Fetched::note);
    let exit = crumbkit::finish(
        run,
        compliance::fetch::COMPLIANCE_FETCH,
        result.map(|fetched| args.page.first_of(fetched.rows).described("repositories")),
    );
    if let Some(note) = note {
        print_note(&note);
    }
    exit
}

/// Prints `note` as one line on standard error, for text output and `--json`
/// alike. A note that cannot be written changes no exit code.
fn print_note(note: &str) {
    #[expect(
        clippy::disallowed_methods,
        reason = "CLI-1: crumbkit prints a listing's note in text alone, and this note names sources that compliance-site/fetched/v2 does not hold, so it prints under --json too"
    )]
    let mut standard_error = std::io::stderr();
    let _ = writeln!(standard_error, "{note}");
}

/// Returns the Board that reads a config record: the one that
/// `COMPLIANCE_SITE_BOARD_PROGRAM` names, or `board` on `PATH`, on the board
/// that `COMPLIANCE_SITE_BOARD` names, or the personal board.
fn board_access(environment: &Environment) -> compliance::BoardAccess {
    let launch = launch_directory();
    let name = environment
        .board_program()
        .unwrap_or_else(|| std::ffi::OsStr::new("board"));
    let at = environment
        .board()
        .map_or(spawn::BoardAt::Personal, |directory| {
            let directory = PathBuf::from(directory);
            spawn::BoardAt::Directory(match launch.as_deref() {
                Some(launch) if directory.is_relative() => launch.join(directory),
                _ => directory,
            })
        });
    compliance::BoardAccess {
        program: spawn::Program::at_launch(name, launch.as_deref(), environment.path()),
        at,
        launch,
    }
}

/// Returns the directory compliance-site started in, or `None` when it
/// cannot read it.
fn launch_directory() -> Option<PathBuf> {
    #[expect(
        clippy::disallowed_methods,
        reason = "a config record's relative paths, and a relative program path, resolve against the directory compliance-site started in"
    )]
    std::env::current_dir().ok()
}

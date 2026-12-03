//! Starts gh and Board as child processes and captures what they print.
//!
//! This module and its children are the only places that start a process
//! (PROC-1). Every thread starts in a `std::thread::scope` that joins it
//! (SVC-1). The module has three operations, and each states its own five
//! items of PROC-2: `gh` runs the queries of GitHub that `compliance-site
//! fetch` makes, `board` runs `board get` of a config record, and
//! `board::report` runs `board rules report` for a fetch's `board` source.
//!
//! crumbkit-process starts each child in a process group of its own on
//! Unix, or in a job object on Windows. When the child exits, or when the
//! deadline passes, it kills the whole group or ends the job, and only then
//! reaps the child, so the child's process id cannot pass to another process
//! first. A descendant that left the child's process group, such as one
//! that called `setsid`, is not stopped (PROC-3).

use std::env;
use std::ffi::{OsStr, OsString};
use std::io;
use std::path::{Path, PathBuf};

use crumbkit_process::{RunError, Status};

mod board;
mod gh;

#[cfg(test)]
mod tests;

pub(crate) use self::board::report::run_report as run_board_report;
pub use self::board::report::{REPORT_STDOUT_LIMIT, REPORT_TIME_LIMIT, ReportLimits};
pub(crate) use self::board::run_all as run_board;
pub use self::board::{
    BOARD_AT_ONCE, BOARD_STDOUT_LIMIT, BOARD_TIME_LIMIT, BoardAt, BoardBudget, BoardLimits,
    BoardPath, BoardQuery, Commit, GRAPHS_UNDER, RecordType,
};
pub use self::gh::{GH_DOWNLOAD_LIMIT, GH_TIME_LIMIT, RUNS_LISTED};
pub(crate) use self::gh::{GhQuery, branch_name, gh, plain_name, run_gh};
/// The most bytes of standard output that a query keeps. A tool's whole
/// description is far smaller, so a larger output is not a description.
pub const STDOUT_LIMIT: usize = 16 * 1024 * 1024;

/// The most bytes at the end of standard error that a query keeps.
pub const STDERR_LIMIT: usize = 64 * 1024;

/// Runs `run` on each of `items` on at most `at_once` scoped threads, and
/// returns each item's result in the order of `items`. Before each item a
/// thread asks `go_on`, and once it says no, no further item starts; an
/// item that never ran gets `skipped()`.
fn at_most<T: Sync, R: Send>(
    at_once: usize,
    items: &[T],
    skipped: impl Fn() -> R,
    go_on: impl Fn() -> bool + Sync,
    run: impl Fn(&T) -> R + Sync,
) -> Vec<R> {
    let results = std::sync::Mutex::new(items.iter().map(|_| skipped()).collect::<Vec<R>>());
    let next = std::sync::atomic::AtomicUsize::new(0);
    std::thread::scope(|scope| {
        for _ in 0..at_once.min(items.len()) {
            scope.spawn(|| {
                loop {
                    let index = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    let Some(item) = items.get(index) else {
                        return;
                    };
                    if !go_on() {
                        return;
                    }
                    let result = run(item);
                    if let Some(slot) = crate::lock::lock(&results).get_mut(index) {
                        *slot = result;
                    }
                }
            });
        }
    });
    results
        .into_inner()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// A program to start, by name or path, the variables that its runs get
/// beside compliance-site's own environment, and the directory that its runs
/// start in when that is not compliance-site's own.
#[derive(Clone, Debug)]
pub struct Program {
    program: OsString,
    env: Vec<(OsString, OsString)>,
}

impl Program {
    /// Returns the program with this name or path and no added variables.
    #[must_use]
    pub fn new(program: impl Into<OsString>) -> Self {
        Self {
            program: program.into(),
            env: Vec::new(),
        }
    }

    /// Returns the program given as `program`, for a compliance-site that started
    /// in `launch` with the search path `search`, so that it resolves the
    /// same way in whichever directory a run starts.
    ///
    /// A relative path is made absolute against `launch`, because it would
    /// stop resolving once a child starts in another directory. A name
    /// without a separator stays a name for the `PATH` search, and each
    /// entry of `search` is made absolute against `launch`, because a child's
    /// search reads a relative or empty entry from the child's own directory,
    /// where a chosen directory's `./bin/<tool>` would start instead of the
    /// tool. Without `launch`, because compliance-site's own directory is gone, a
    /// relative path stays as it was given, and the load of the tool then
    /// reports a program that it cannot find.
    ///
    /// Returns `None` for a bare name when a relative entry cannot be made
    /// absolute, because compliance-site's own directory is gone or its name holds
    /// the search path's separator. Leaving that entry out could select
    /// another tool, or leave an empty `PATH` that searches the child's own
    /// directory.
    ///
    /// RUST-10: a tool given by its path keeps the `PATH` it inherited when
    /// an entry cannot be made absolute, because that `PATH` cannot change
    /// which tool starts. It handles the launch of that tool, and it misses
    /// a program that the tool itself starts by a bare name through the
    /// relative entry. A search path format that can hold any directory
    /// would replace it.
    #[must_use]
    pub fn at_launch(
        program: impl Into<OsString>,
        launch: Option<&Path>,
        search: Option<&OsStr>,
    ) -> Option<Self> {
        let program = program.into();
        let path = Path::new(&program);
        let bare = path.components().count() < 2;
        let resolved = match launch {
            Some(launch) if !bare && path.is_relative() => launch.join(path).into_os_string(),
            _ => program,
        };
        let launched = Self::new(resolved);
        let Some(search) = search else {
            return Some(launched);
        };
        match absolute_search(search, launch) {
            Some(search) => Some(launched.env("PATH", search)),
            None if bare => None,
            None => Some(launched),
        }
    }

    /// Returns the program with the variable `name` set to `value` in every
    /// run.
    #[must_use]
    pub fn env(mut self, name: impl Into<OsString>, value: impl Into<OsString>) -> Self {
        self.env.push((name.into(), value.into()));
        self
    }

    /// Returns the name or path that the program was given.
    #[must_use]
    pub fn name(&self) -> &OsStr {
        &self.program
    }

    /// Returns the command that runs the program with `words` and its
    /// added variables. crumbkit-process sets its standard streams.
    fn command<S: AsRef<OsStr>>(&self, words: &[S]) -> std::process::Command {
        #[expect(
            clippy::disallowed_methods,
            reason = "spawn owns compliance-site's child processes (PROC-1)"
        )]
        let mut command = std::process::Command::new(&self.program);
        command
            .args(words)
            .envs(self.env.iter().map(|(name, value)| (name, value)));
        command
    }
}

/// Returns the search path `search` with each entry absolute against
/// `launch`, where an empty entry means `launch` itself, or `None` when a
/// relative entry cannot be made absolute: there is no `launch`, or the
/// absolute form holds the search path's separator.
fn absolute_search(search: &OsStr, launch: Option<&Path>) -> Option<OsString> {
    let entries = env::split_paths(search)
        .map(|entry| {
            if entry.is_absolute() {
                return Some(entry);
            }
            let launch = launch?;
            Some(if entry.as_os_str().is_empty() {
                launch.to_path_buf()
            } else {
                launch.join(entry)
            })
        })
        .collect::<Option<Vec<PathBuf>>>()?;
    env::join_paths(entries).ok()
}

/// How a query's child process ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Exit {
    /// The child exited with this code.
    Code(i32),
    /// A signal, by its number, ended the child before it exited.
    Signal(i32),
    /// The time limit passed, and compliance-site stopped the child.
    TimedOut,
    /// compliance-site could not learn how the child ended, because it started
    /// no child or waiting for it failed.
    Unknown,
}

impl Exit {
    /// Returns the exit of a child that ended with `status`.
    fn of(status: Option<Status>) -> Self {
        match status {
            Some(Status::Code(code)) => Self::Code(code),
            Some(Status::Signal(signal)) => Self::Signal(signal),
            // RUST-10: `Status` may gain kinds; such a status has no code
            // that compliance-site shows, as an unknown exit has none.
            Some(_) | None => Self::Unknown,
        }
    }
}

/// The standard output of a query.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Stdout {
    /// Every byte the child printed.
    Whole(Vec<u8>),
    /// The child printed more than [`STDOUT_LIMIT`] bytes, which the query
    /// read and dropped.
    OverLimit,
}

/// What a query's child process printed and how it ended.
#[derive(Clone, Debug)]
pub struct Finished {
    exit: Exit,
    stdout: Stdout,
    stderr: Vec<u8>,
}

impl Finished {
    /// Returns how the child ended.
    #[must_use]
    pub const fn exit(&self) -> Exit {
        self.exit
    }

    /// Returns the child's standard output.
    #[must_use]
    pub const fn stdout(&self) -> &Stdout {
        &self.stdout
    }

    /// Returns the last [`STDERR_LIMIT`] bytes of the child's standard error.
    #[must_use]
    pub fn stderr(&self) -> &[u8] {
        &self.stderr
    }
}

/// A child process that could not be started or followed.
#[derive(Debug)]
pub enum SpawnError {
    /// The program does not exist or cannot be started.
    Start(io::Error),
    /// Waiting for the child, reaping it or reading what it printed failed
    /// after it started. The child was stopped and reaped.
    Run(io::Error),
}

impl From<RunError> for SpawnError {
    fn from(error: RunError) -> Self {
        match error {
            RunError::Start(error) => Self::Start(error),
            RunError::Run(error) => Self::Run(error),
            // RUST-10: `RunError` may gain kinds after it started the
            // child, which compliance-site reports as a failure to follow it.
            other => Self::Run(io::Error::other(other)),
        }
    }
}

impl std::fmt::Display for SpawnError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Start(_) => "cannot start the program",
            Self::Run(_) => "cannot follow the program to its end",
        })
    }
}

impl std::error::Error for SpawnError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Start(error) | Self::Run(error) => Some(error),
        }
    }
}

//! compliance-site's usage log (KIT-8, KIT-USE-1 and KIT-USE-2 of
//! crumbkit's standard). Each test runs the built binary with a cleared
//! environment and a state directory of its own, and reads the lines that
//! the runs appended to `compliance-site/usage.jsonl` there.

#![cfg(test)]
// The runs give the binary a Unix PATH and Unix state folders, so they run
// on Unix alone, as tests/conventions.rs does.
#![cfg(unix)]
#![expect(
    clippy::disallowed_methods,
    reason = "the tests start the compliance-site binary, copy the fixture and read the usage log it writes"
)]

use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

use clap::CommandFactory as _;
use crumbkit_compliance_site::{Cli, TOOL};
use serde_json::Value;

/// The word that the planted tests put in each value a caller can give, so
/// a log that holds it holds a value that the caller typed.
const PLANTED: &str = "PLANTED";

/// The fixture that the runs build from: a config, its reports, and a
/// config whose one source is a file, so a fetch of it starts no gh.
const FIXTURE: &str = "tests/fixtures/conventions";

/// A run's folders: the folder it starts in, a copy of the fixture, and
/// the home, state, config and data folders that it reads and writes.
struct Scratch {
    /// The temporary folder that holds the others.
    root: tempfile::TempDir,
}

impl Scratch {
    /// Makes the folders, with the fixture copied to `work`.
    fn new() -> Self {
        let root = tempfile::tempdir().unwrap();
        copy_dir(&here(FIXTURE), &root.path().join("work"));
        std::fs::create_dir(root.path().join("home")).unwrap();
        // An empty PATH folder, so no run can start gh or Board.
        std::fs::create_dir(root.path().join("bin")).unwrap();
        Self { root }
    }

    /// The copy of the fixture, where each run starts.
    fn work(&self) -> PathBuf {
        self.root.path().join("work")
    }

    /// The state directory, which holds the usage log.
    fn state(&self) -> PathBuf {
        self.root.path().join("state")
    }

    /// The usage log of compliance-site under the state directory.
    fn log(&self) -> PathBuf {
        self.state().join("compliance-site").join("usage.jsonl")
    }

    /// The text of the usage log.
    fn log_text(&self) -> String {
        std::fs::read_to_string(self.log()).unwrap()
    }

    /// Each line of the usage log, parsed.
    fn lines(&self) -> Vec<Value> {
        self.log_text()
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect()
    }

    /// The command that runs compliance-site with `args` in `dir`, with a
    /// cleared environment whose home and XDG folders are this scratch's.
    fn command_in(&self, dir: &Path, args: &[&str]) -> Command {
        let home = self.root.path().join("home");
        let mut command = Command::new(env!("CARGO_BIN_EXE_compliance-site"));
        command
            .args(args)
            .current_dir(dir)
            .env_clear()
            .env("PATH", self.root.path().join("bin"))
            .env("HOME", &home)
            .env("XDG_STATE_HOME", self.state())
            .env("XDG_CONFIG_HOME", home.join("config"))
            .env("XDG_DATA_HOME", home.join("data"))
            .env("XDG_CACHE_HOME", home.join("cache"))
            .stdin(Stdio::null());
        command
    }

    /// The command that runs compliance-site with `args` in the copy of
    /// the fixture.
    fn command(&self, args: &[&str]) -> Command {
        self.command_in(&self.work(), args)
    }

    /// Runs compliance-site with `args` in the copy of the fixture.
    fn run(&self, args: &[&str]) -> Output {
        self.command(args).output().unwrap()
    }
}

/// Returns the path of `relative` in the repository.
fn here(relative: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(relative)
}

/// Copies the folder `from` and everything in it to `to`.
fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy_dir(&entry.path(), &target);
        } else {
            std::fs::copy(entry.path(), &target).unwrap();
        }
    }
}

/// Asserts that `output` exited with `code`.
fn assert_exit(output: &Output, code: i32) {
    assert_eq!(output.status.code(), Some(code), "{output:?}");
}

/// The words of a build of the fixture's config, which succeeds.
const BUILD: &[&str] = &[
    "build",
    "--config",
    "compliance.toml",
    "--reports",
    "reports",
];

#[test]
fn one_run_leaves_exactly_one_line() {
    let scratch = Scratch::new();
    assert_exit(&scratch.run(BUILD), 0);
    let lines = scratch.lines();
    assert_eq!(lines.len(), 1, "one run writes one line: {lines:?}");
    assert_eq!(lines[0]["command"], "build", "{lines:?}");
    assert_eq!(lines[0]["exit"], 0, "{lines:?}");
}

#[test]
fn a_command_line_that_parsing_refuses_still_leaves_its_line() {
    let scratch = Scratch::new();
    assert_exit(&scratch.run(&["build", "--no-such-flag"]), 2);
    let lines = scratch.lines();
    assert_eq!(lines.len(), 1, "the log starts before parsing: {lines:?}");
    assert_eq!(lines[0]["exit"], 2, "{lines:?}");
}

#[test]
fn each_self_command_that_reads_the_log_exits_with_0() {
    let scratch = Scratch::new();
    assert_exit(&scratch.run(BUILD), 0);
    for path in [
        &["self", "usage"][..],
        &["self", "figures", "list"],
        &["self", "runs", "list"],
        &["self", "runs", "export"],
    ] {
        let mut args = path.to_vec();
        args.extend(["--json", "--no-input"]);
        assert_exit(&scratch.run(&args), 0);
    }
}

/// Runs compliance-site with `args` and `--json --full --no-input`, and
/// returns the rows of the document it prints.
fn rows(scratch: &Scratch, args: &[&str]) -> Vec<Value> {
    let mut words = args.to_vec();
    words.extend(["--json", "--full", "--no-input"]);
    let output = scratch.run(&words);
    assert_exit(&output, 0);
    let document: Value = serde_json::from_slice(&output.stdout).unwrap();
    document["data"].as_array().unwrap().clone()
}

#[test]
fn self_figures_list_and_self_runs_list_read_back_the_runs_in_the_log() {
    let scratch = Scratch::new();
    assert_exit(&scratch.run(BUILD), 0);
    assert_exit(&scratch.run(BUILD), 0);
    assert_exit(&scratch.run(&["build", "--no-such-flag"]), 2);
    let figures: Vec<(String, u64)> = rows(&scratch, &["self", "figures", "list"])
        .iter()
        .map(|row| {
            (
                row["command"].as_str().unwrap().to_owned(),
                row["runs"].as_u64().unwrap(),
            )
        })
        .collect();
    assert!(
        figures.contains(&("build".to_owned(), 3)),
        "the three runs of build: {figures:?}"
    );
    let runs: Vec<u64> = rows(&scratch, &["self", "runs", "list", "--all"])
        .iter()
        .take(3)
        .map(|row| row["exit"].as_u64().unwrap())
        .collect();
    assert_eq!(runs, [0, 0, 2]);
}

#[test]
fn compliance_site_usage_log_off_creates_no_directory() {
    for off in ["off", "OFF", "0", "no"] {
        let scratch = Scratch::new();
        let output = scratch
            .command(BUILD)
            .env("COMPLIANCE_SITE_USAGE_LOG", off)
            .output()
            .unwrap();
        assert_exit(&output, 0);
        assert!(
            !scratch.state().exists(),
            "COMPLIANCE_SITE_USAGE_LOG={off} left a state directory"
        );
    }
}

#[test]
fn an_empty_or_on_value_and_the_old_variable_leave_the_log_on() {
    for (variable, value) in [
        ("COMPLIANCE_SITE_USAGE_LOG", ""),
        ("COMPLIANCE_SITE_USAGE_LOG", "on"),
        ("COMPLIANCE_SITE_USAGE_LOG", "TRUE"),
        ("COMPLIANCE_SITE_USAGE_LOG", "Yes"),
        ("COMPLIANCE_SITE_USAGE_LOG", "1"),
        ("CRUMBKIT_USAGE_LOG", "off"),
    ] {
        let scratch = Scratch::new();
        let output = scratch
            .command(BUILD)
            .env(variable, value)
            .output()
            .unwrap();
        assert_exit(&output, 0);
        assert_eq!(
            scratch.lines().len(),
            1,
            "{variable}={value:?} turned the log off"
        );
    }
}

#[test]
fn the_help_of_self_usage_names_the_log_file_and_compliance_sites_own_variable() {
    let scratch = Scratch::new();
    let output = scratch.run(&["self", "usage", "--help"]);
    assert_exit(&output, 0);
    let help = String::from_utf8(output.stdout).unwrap();
    assert!(help.contains("compliance-site/usage.jsonl"), "{help}");
    assert!(help.contains("COMPLIANCE_SITE_USAGE_LOG=off"), "{help}");
    assert!(!help.to_lowercase().contains("crumbkit"), "{help}");
}

#[test]
fn compliance_site_mounts_each_command_of_crumbkit_at_its_fixed_path() {
    crumbkit_test::check_mounts(&Cli::command(), &TOOL);
}

/// The variables that each planted run is given. The log copies an
/// environment value into a line on purpose in only three fields:
/// `program`, from COMPLIANCE_SITE_PROGRAM when it is a valid program name
/// (1 to 32 lower-case letters, digits, `-` and `_`), and `trace` and
/// `parent`, from a valid TRACEPARENT. The program name here is upper case
/// and the trace parent is malformed, so the log refuses both. The others
/// are a variable that nothing reads, the trace state, the variables that
/// gh reads its GitHub token from, and the two variables that
/// starmap.toml declares for Board.
const PLANTED_VARIABLES: [(&str, &str); 8] = [
    ("PLANTED_UNRELATED", PLANTED),
    ("TRACESTATE", "vendor=PLANTED"),
    ("COMPLIANCE_SITE_PROGRAM", PLANTED),
    ("TRACEPARENT", "00-PLANTED-PLANTED-01"),
    ("GH_TOKEN", PLANTED),
    ("GITHUB_TOKEN", PLANTED),
    ("COMPLIANCE_SITE_BOARD", PLANTED),
    ("COMPLIANCE_SITE_BOARD_PROGRAM", PLANTED),
];

/// One argument of a leaf command, as the planted test fills it.
#[derive(Debug, Clone)]
enum Slot {
    /// A flag that takes a value, by its long name.
    Flag(String),
    /// A positional argument.
    Positional,
}

/// One leaf command of compliance-site's tree: its words, the slots that
/// parsing requires, and every slot that takes a value.
#[derive(Debug)]
struct LeafSlots {
    /// The words from the root to the leaf, such as `["self", "runs", "list"]`.
    path: Vec<String>,
    /// The slots that parsing refuses to go without.
    required: Vec<Slot>,
    /// Every slot of the leaf that takes a value, the global flags such as
    /// `--fields` included.
    slots: Vec<Slot>,
}

/// The leaves and the commands with subcommands of `command`'s tree.
#[derive(Debug, Default)]
struct Tree {
    /// Each leaf command with its slots.
    leaves: Vec<LeafSlots>,
    /// The words of each command that has subcommands, the root included.
    groups: Vec<Vec<String>>,
}

/// Walks `command`'s tree, in its order, after clap has built it, so each
/// leaf holds the global flags and each group its `help` subcommand.
fn tree(command: &mut clap::Command) -> Tree {
    fn walk(command: &clap::Command, path: &mut Vec<String>, tree: &mut Tree) {
        if command.has_subcommands() {
            tree.groups.push(path.clone());
            for sub in command.get_subcommands() {
                path.push(sub.get_name().to_owned());
                walk(sub, path, tree);
                path.pop();
            }
            return;
        }
        let mut required = Vec::new();
        let mut slots = Vec::new();
        for arg in command.get_arguments() {
            let slot = if arg.is_positional() {
                Slot::Positional
            } else if let Some(long) = arg.get_long()
                && arg.get_action().takes_values()
            {
                Slot::Flag(long.to_owned())
            } else {
                continue;
            };
            if arg.is_required_set() {
                required.push(slot.clone());
            }
            slots.push(slot);
        }
        tree.leaves.push(LeafSlots {
            path: path.clone(),
            required,
            slots,
        });
    }
    command.build();
    let mut tree = Tree::default();
    walk(command, &mut Vec::new(), &mut tree);
    tree
}

/// Returns the words that fill `slot` with the planted value: a flag as
/// `--flag=PLANTED`, and a positional argument as the word `PLANTED`.
fn planted(slot: &Slot) -> String {
    match slot {
        Slot::Flag(long) => format!("--{long}={PLANTED}"),
        Slot::Positional => PLANTED.to_owned(),
    }
}

/// Returns the command lines that plant a value in every place of `tree`
/// that a caller can type one: each leaf once for each of its slots, with
/// its required slots planted too, so parsing gets past them; an unknown
/// flag name, alone and with a value, under each leaf; and an unknown
/// subcommand under each command that has subcommands.
fn planted_runs(tree: &Tree) -> Vec<Vec<String>> {
    let mut runs = Vec::new();
    for leaf in &tree.leaves {
        let base: Vec<String> = leaf
            .path
            .iter()
            .cloned()
            .chain(leaf.required.iter().map(planted))
            .collect();
        runs.push(base.clone());
        for slot in &leaf.slots {
            let mut run = base.clone();
            run.push(planted(slot));
            runs.push(run);
        }
        let mut unknown = base.clone();
        unknown.push(format!("--{PLANTED}-flag"));
        runs.push(unknown);
        let mut unknown = base;
        unknown.push(format!("--{PLANTED}-flag={PLANTED}"));
        runs.push(unknown);
    }
    for group in &tree.groups {
        let mut run = group.clone();
        run.push(format!("{PLANTED}-command"));
        runs.push(run);
    }
    runs
}

#[test]
fn the_planted_runs_cover_each_kind_of_place_a_caller_types_a_value() {
    let runs = planted_runs(&tree(&mut Cli::command()));
    let joined: Vec<String> = runs.iter().map(|run| run.join(" ")).collect();
    for expected in [
        "build --config=PLANTED --reports=PLANTED --out=PLANTED",
        "build --config=PLANTED --reports=PLANTED --build-url=PLANTED",
        "build --config=PLANTED --reports=PLANTED --fields=PLANTED",
        "fetch --config=PLANTED --reports=PLANTED",
        "schemas show PLANTED",
        "commands list PLANTED",
        "completion install --shell=PLANTED",
        "self environment list --PLANTED-flag=PLANTED",
        "self figures list --since=PLANTED",
        "self runs list --exclude-program=PLANTED",
        "self runs export --after=PLANTED",
        "self usage --log=PLANTED",
        "PLANTED-command",
        "self PLANTED-command",
        "self runs PLANTED-command",
    ] {
        assert!(
            joined.iter().any(|run| run == expected),
            "`{expected}` is missing from {joined:#?}"
        );
    }
}

#[test]
fn no_value_planted_in_a_flag_a_word_or_a_command_name_reaches_the_log() {
    let runs = planted_runs(&tree(&mut Cli::command()));
    let scratch = Scratch::new();
    for run in &runs {
        let args: Vec<&str> = run.iter().map(String::as_str).collect();
        scratch
            .command(&args)
            .envs(PLANTED_VARIABLES)
            .output()
            .unwrap();
    }
    let log = scratch.log_text();
    assert_eq!(log.lines().count(), runs.len(), "one line per run:\n{log}");
    assert!(
        !log.contains(PLANTED),
        "the usage log holds a value that the caller typed:\n{log}"
    );
}

#[test]
fn no_planted_path_or_folder_of_a_run_that_succeeds_reaches_the_log() {
    let scratch = Scratch::new();
    let folder = scratch.work().join(PLANTED);
    copy_dir(&here(FIXTURE), &folder);
    let path = |name: &str| folder.join(name).to_str().unwrap().to_owned();
    let (config, reports, out, local, fetched) = (
        path("compliance.toml"),
        path("reports"),
        path("site"),
        path("local.toml"),
        path("PLANTED-fetched"),
    );
    let runs: [&[&str]; 4] = [
        &[
            "build",
            "--config",
            &config,
            "--reports",
            &reports,
            "--out",
            &out,
            "--build-run",
            PLANTED,
            "--build-url",
            "https://PLANTED.example/run",
            "--rules-branch",
            PLANTED,
        ],
        &["build", "--config=compliance.toml", "--reports=reports"],
        &["fetch", "--config", &local, "--reports", &fetched],
        &[
            "build",
            "--config",
            "board:/PLANTED/compliance.toml",
            "--reports",
            &reports,
        ],
    ];
    let mut exits = Vec::new();
    for args in runs {
        // Each run starts in the planted folder.
        let output = scratch
            .command_in(&folder, args)
            .envs(PLANTED_VARIABLES)
            .output()
            .unwrap();
        exits.push(output.status.code());
    }
    // The builds and the fetch succeed, and the config record fails because
    // no Board is on PATH.
    assert_eq!(exits, [Some(0), Some(0), Some(0), Some(1)]);
    let log = scratch.log_text();
    assert_eq!(log.lines().count(), runs.len(), "one line per run:\n{log}");
    assert!(
        !log.contains(PLANTED),
        "the usage log holds a value that the caller typed:\n{log}"
    );
}

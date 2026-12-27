//! compliance-site's command-line grammar and tool record.

use std::path::PathBuf;

use clap::{Args, Parser, Subcommand};
use crumbkit::commands::{COMMANDS_LIST, CommandsList};
use crumbkit::completion::{
    COMPLETION_CHECK, COMPLETION_INSTALL, COMPLETION_PRINT, CompletionCheck, CompletionInstall,
    CompletionPrint,
};
use crumbkit::help::{Effects, Example, Help, Leaf};
use crumbkit::schemas::{SCHEMAS_LIST, SCHEMAS_SHOW, SchemasList, SchemasShow};
use crumbkit::{NoInput, Page, Tool, ViewFlags};
use crumbkit_usage::{
    SELF_FIGURES_LIST, SELF_RUNS_EXPORT, SELF_RUNS_LIST, SelfFigures, SelfRuns, SelfRunsExport,
    SelfUsage,
};

use crate::commit::Commit;
use crate::compliance::fetch::standards::COMPLIANCE_STANDARDS_RECORD;
use crate::compliance::fetch::{COMPLIANCE_FETCH, COMPLIANCE_FETCH_RECORD};
use crate::compliance::{
    COMPLIANCE_BUILD, COMPLIANCE_CONFIG, COMPLIANCE_CONFIG_V2, COMPLIANCE_CONFIG_V3, ConfigSource,
};

/// Build a compliance page from the rules reports of many repositories.
#[derive(Debug, Parser)]
#[command(name = "compliance-site", version)]
pub struct Cli {
    /// The command to run.
    #[command(subcommand)]
    pub(crate) resource: Resource,

    /// The flags that choose how the result prints.
    #[command(flatten)]
    pub(crate) view: ViewFlags,

    /// The flag that tells compliance-site that nobody can answer a question.
    #[command(flatten)]
    pub(crate) no_input: NoInput,
}

/// compliance-site's tool record: `build` and `fetch` as verbs of the root,
/// and the examples, effects and document of each command.
pub const TOOL: Tool = Tool::new().help(
    Help::new()
        .file_formats(&[
            COMPLIANCE_CONFIG,
            COMPLIANCE_CONFIG_V2,
            COMPLIANCE_CONFIG_V3,
            COMPLIANCE_FETCH_RECORD,
            COMPLIANCE_STANDARDS_RECORD,
        ])
        .root_verbs(
            &["build", "fetch"],
            "compliance-site has one product, the compliance page, so its two verbs act on the reports it names.",
        )
        .leaves(&[
            Leaf::new(&["build"])
                .examples(&[
                    Example::new(
                        &[
                            "--config",
                            "compliance.toml",
                            "--reports",
                            "reports",
                            "--built-at",
                            "2026-12-03T06:00:00Z",
                        ],
                        "Print one line per repository with its report's time and its failing, stale and drift counts",
                    )
                    .needs(&["reports"]),
                    Example::new(
                        &[
                            "--config",
                            "compliance.toml",
                            "--reports",
                            "reports",
                            "--out",
                            "site",
                            "--built-at",
                            "2026-12-03T06:00:00Z",
                        ],
                        "Write site/compliance.json and site/compliance.html, the page that draws it, and print one line per repository",
                    )
                    .needs(&["reports"]),
                ])
                .effects(Effects::additive().idempotent())
                .document(COMPLIANCE_BUILD),
            Leaf::new(&["fetch"])
                .examples(&[
                    Example::new(
                        &["--config", "compliance.toml", "--reports", "reports"],
                        "Write each repository's newest report from GitHub and the record of its runs, and print one line per repository, failed ones first",
                    )
                    .needs(&["gh"]),
                    Example::new(
                        &[
                            "--config",
                            "board:/projects/compliance/compliance.toml",
                            "--reports",
                            "reports",
                        ],
                        "Read the config from the board's record, and write each repository's newest report",
                    )
                    .needs(&["board"]),
                    Example::new(
                        &["--config", "local.toml", "--reports", "out"],
                        "Copy each repository's report from the file that the config names, and print one line per repository",
                    ),
                ])
                .effects(Effects::additive().idempotent().open_world())
                .document(COMPLIANCE_FETCH),
            Leaf::new(&["commands", "list"])
                .examples(&[
                    Example::new(&[], "List every command"),
                    Example::new(
                        &["commands", "list", "--json", "--full"],
                        "Print commands list with its arguments, examples and columns as JSON",
                    ),
                ])
                .effects(Effects::read_only())
                .document(COMMANDS_LIST),
            Leaf::new(&["schemas", "list"])
                .examples(&[Example::new(
                    &[],
                    "List every document that compliance-site prints",
                )])
                .effects(Effects::read_only())
                .document(SCHEMAS_LIST),
            Leaf::new(&["completion", "install"])
                .examples(&[
                    Example::new(
                        &["--shell", "fish"],
                        "Install compliance-site's completion for fish",
                    ),
                    Example::new(
                        &["--shell", "zsh", "--force"],
                        "Install it for zsh, replacing a file or a link that install did not write",
                    ),
                ])
                .effects(Effects::additive().idempotent())
                .document(COMPLETION_INSTALL),
            Leaf::new(&["completion", "check"])
                .examples(&[Example::new(
                    &["--shell", "zsh"],
                    "Report zsh's completion file when it is missing or differs",
                )])
                .effects(Effects::read_only())
                .document(COMPLETION_CHECK),
            Leaf::new(&["completion", "print"])
                .examples(&[Example::new(
                    &["--shell", "fish"],
                    "Print the registration script for fish",
                )])
                .effects(Effects::read_only())
                .document(COMPLETION_PRINT),
            crumbkit_starmap::list_leaf(&["self", "environment", "list"]),
            crumbkit_usage::self_usage_leaf!(
                &["self", "usage"],
                "compliance-site",
                "COMPLIANCE_SITE_USAGE_LOG"
            )
            .examples(&[
                Example::new(&[], "Report the findings of the last 7 days"),
                Example::new(&["--since", "1d"], "Report the findings of the last day"),
            ]),
            Leaf::new(&["self", "figures", "list"])
                .examples(&[Example::new(
                    &[],
                    "Print the figures of each command over the last 7 days",
                )])
                .effects(Effects::read_only())
                .document(SELF_FIGURES_LIST),
            Leaf::new(&["self", "runs", "list"])
                .examples(&[Example::new(
                    &[],
                    "Print each run of the last 7 days, grouped by session",
                )])
                .effects(Effects::read_only())
                .document(SELF_RUNS_LIST),
            Leaf::new(&["self", "runs", "export"])
                .examples(&[Example::new(
                    &["--json"],
                    "Print every line of the usage log as JSON",
                )])
                .effects(Effects::read_only())
                .stream(SELF_RUNS_EXPORT),
            Leaf::new(&["schemas", "show"])
                .examples(&[Example::new(
                    &["compliance-site/fetch/v1"],
                    "Print the JSON Schema of the record that a fetch writes beside a report",
                )])
                .effects(Effects::read_only())
                .document(SCHEMAS_SHOW),
        ]),
);

/// The commands of compliance-site.
#[derive(Debug, Subcommand)]
pub(crate) enum Resource {
    /// Join each repository's rules report into one compliance document.
    Build(BuildArgs),
    /// Download each repository's newest rules report.
    Fetch(FetchArgs),
    /// Explore compliance-site's commands.
    Commands {
        /// What to do with the commands.
        #[command(subcommand)]
        command: CommandsCommand,
    },
    /// Set up compliance-site's completion in a shell.
    Completion {
        /// What to do with the completion.
        #[command(subcommand)]
        command: CompletionCommand,
    },
    /// Explore the JSON documents that compliance-site prints.
    Schemas {
        /// What to do with the documents.
        #[command(subcommand)]
        command: SchemasCommand,
    },
    /// Review compliance-site itself.
    #[command(name = "self")]
    SelfCommand {
        /// What to review.
        #[command(subcommand)]
        command: SelfCommand,
    },
}

/// The commands that review compliance-site itself.
#[derive(Debug, Subcommand)]
pub(crate) enum SelfCommand {
    /// Explore the environment variables that compliance-site reads.
    Environment {
        /// What to do with them.
        #[command(subcommand)]
        verb: EnvironmentVerb,
    },
    /// Report the patterns in compliance-site's usage log where callers waste effort.
    Usage(SelfUsage),
    /// Work with the figures of each command in compliance-site's usage log.
    Figures {
        /// What to do with the figures.
        #[command(subcommand)]
        command: FiguresCommand,
    },
    /// Work with each run in compliance-site's usage log.
    Runs {
        /// What to do with the runs.
        #[command(subcommand)]
        command: RunsCommand,
    },
}

/// The commands for the figures in compliance-site's usage log.
#[derive(Debug, Subcommand)]
pub(crate) enum FiguresCommand {
    /// List the figures of each command in compliance-site's usage log.
    List(SelfFigures),
}

/// The commands for the runs in compliance-site's usage log.
#[derive(Debug, Subcommand)]
pub(crate) enum RunsCommand {
    /// List each run in compliance-site's usage log, grouped by session.
    List(SelfRuns),
    /// Print the records of compliance-site's usage log after a run, oldest first.
    Export(SelfRunsExport),
}

/// What to do with compliance-site's environment variables.
#[derive(Debug, Subcommand)]
pub(crate) enum EnvironmentVerb {
    /// List the variables that compliance-site and crumbkit read, with their rules and values.
    List,
}

/// The arguments of `compliance-site fetch`.
#[derive(Debug, Args)]
pub(crate) struct FetchArgs {
    /// The compliance-site/config/v3, v2 or v1 file, whose sources say where
    /// each report comes from, or board:<path> for a record in the board
    /// that COMPLIANCE_SITE_BOARD names, or the personal board.
    #[arg(long, value_name = "FILE")]
    pub(crate) config: ConfigSource,

    /// The directory to write each report into, at <owner>/<repo>.json,
    /// with its record at <owner>/<repo>.fetch.json, and the newest versions
    /// of the pinned standards at standards.fetch.json.
    ///
    /// The fetch writes every repository's report; --limit and --all choose
    /// only how many rows it prints.
    #[arg(long, value_name = "DIR")]
    pub(crate) reports: PathBuf,

    /// How many repositories to print, failed ones first. The fetch writes
    /// every repository's report whatever the limit.
    #[command(flatten)]
    pub(crate) page: Page<1000>,
}

/// The arguments of `compliance-site build`.
#[derive(Debug, Args)]
pub(crate) struct BuildArgs {
    /// The config: a file, or board:<path>.
    ///
    /// The compliance-site/config/v3, v2 or v1 file, or board:<path> for a
    /// record in the board that COMPLIANCE_SITE_BOARD names, or the personal
    /// board.
    #[arg(long, value_name = "FILE")]
    pub(crate) config: ConfigSource,

    /// The directory of the reports, one at <owner>/<repo>.json each.
    #[arg(long, value_name = "DIR")]
    pub(crate) reports: PathBuf,

    /// Also write <DIR>/compliance.json and <DIR>/compliance.html, the page
    /// that draws it with no server.
    #[arg(long, value_name = "DIR")]
    pub(crate) out: Option<PathBuf>,

    /// The label of the run that builds the pages.
    #[arg(long, value_name = "LABEL")]
    pub(crate) build_run: Option<String>,

    /// The address of that run.
    #[arg(long, value_name = "URL")]
    pub(crate) build_url: Option<String>,

    /// The imposed set's current commit.
    #[arg(long, value_name = "SHA", value_parser = commit_id)]
    pub(crate) rules_commit: Option<Commit>,

    /// The imposed set's branch, such as main.
    #[arg(long, value_name = "NAME")]
    pub(crate) rules_branch: Option<String>,

    /// The build's time, such as 2026-11-25T06:00:00Z; now when left out.
    #[arg(long, value_name = "TIME")]
    pub(crate) built_at: Option<jiff::Timestamp>,
}

/// Reads a full commit id: 40 or 64 lowercase hexadecimal digits.
fn commit_id(text: &str) -> Result<Commit, String> {
    Commit::new(text).ok_or_else(|| "a commit is 40 or 64 lowercase hexadecimal digits".to_owned())
}

/// The commands for compliance-site's own commands.
#[derive(Debug, Subcommand)]
pub(crate) enum CommandsCommand {
    /// List a branch of compliance-site's commands with their arguments, examples and columns.
    List(CommandsList),
}

/// The commands for compliance-site's shell completion.
#[derive(Debug, Subcommand)]
pub(crate) enum CompletionCommand {
    /// Install compliance-site's completion where the shell loads it.
    Install(CompletionInstall),
    /// Check that compliance-site's installed completion file matches this compliance-site.
    Check(CompletionCheck),
    /// Print compliance-site's completion registration script for a shell.
    Print(CompletionPrint),
}

/// The commands for the JSON documents that compliance-site prints.
#[derive(Debug, Subcommand)]
pub(crate) enum SchemasCommand {
    /// List the JSON documents that compliance-site prints, with a description of each.
    List(SchemasList),
    /// Print the JSON Schema of each document.
    Show(SchemasShow),
}

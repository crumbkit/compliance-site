//! The convention tests of the `compliance-site` command, which hold its
//! command tree, tool record, documents, failure codes, recoveries and twins
//! to crumbkit's conventions with crumbkit-test (KIT-6).
//!
//! They live in an integration test because the checks that run examples,
//! recoveries and twins run the built binary, whose path cargo sets only
//! for integration tests. `SNAPSHOTS=overwrite cargo nextest run --test
//! conventions` writes and rewrites the golden files.

#![cfg(test)]
// The runs start the fixture's Board, a shell script, with a Unix PATH, so
// they run on Unix alone, as the other tests that run a fake tool do.
#![cfg(unix)]

use clap::CommandFactory as _;
use crumbkit_compliance_site::compliance::fetch::{FETCH_BUSY, NO_GH, WRITE_FAILED};
use crumbkit_compliance_site::compliance::{
    CONFIG_INVALID, GROUP_OVERLAP, GROUP_UNKNOWN, NO_BOARD, NO_CONFIG, NO_PAGE, OUT_FAILED,
    TRIAL_OUTSIDE_ROOT,
};
use crumbkit_compliance_site::{CODES, Cli, ENVIRONMENT_INVALID, TOOL};
use crumbkit_test::{
    Allow, Budget, Budgets, Examples, Failing, PathBudgets, Recoveries, Rule, Suite, Twin, Twins,
    Unprovoked,
};

/// The directory that each run of an example, a twin or a recovery starts
/// in, a fresh copy of it each time. Its README says what each file is
/// for.
const FIXTURE: &str = "tests/fixtures/conventions";

/// compliance-site's built binary and the directory of its golden files.
/// The examples that read reports run; those that need gh or a Board are
/// left out, because the fixture holds neither, and tests/compliance_fetch.rs
/// runs them against fakes.
const EXAMPLES: Examples<'_> = Examples::new(
    env!("CARGO_BIN_EXE_compliance-site"),
    "tests/golden/conventions/examples",
)
.allow(ALLOW)
.fresh_dir(FIXTURE)
.provides(&["reports"])
.env(&[("PATH", "/usr/bin:/bin")]);

/// The words of a build of the fixture's config, which each refused build
/// below differs from in one word.
const BUILD: &[&str] = &[
    "build",
    "--config",
    "compliance.toml",
    "--reports",
    "reports",
];

/// The words of a fetch of the config whose one source is a file, so it
/// starts no gh.
const FETCH: &[&str] = &["fetch", "--config", "local.toml", "--reports", "fetched"];

/// `build` of a config whose `stale_after_days` is not a number.
const INVALID: Failing<'_> = Failing::new(
    CONFIG_INVALID,
    &["build", "--config", "invalid.toml", "--reports", "reports"],
);

/// `build` of a config whose last repository reads its report from a board.
const BOARD_SOURCE: Failing<'_> = Failing::new(
    CONFIG_INVALID,
    &[
        "build",
        "--config",
        "board-source.toml",
        "--reports",
        "reports",
    ],
);

/// `build` of a config whose trial folder is not under its root.
const TRIAL_OUTSIDE: Failing<'_> = Failing::new(
    TRIAL_OUTSIDE_ROOT,
    &[
        "build",
        "--config",
        "trial-outside.toml",
        "--reports",
        "reports",
    ],
);

/// `build` of a config whose `one_row` names a group no report carries.
const UNKNOWN_GROUP: Failing<'_> = Failing::new(
    GROUP_UNKNOWN,
    &[
        "build",
        "--config",
        "unknown-group.toml",
        "--reports",
        "reports",
    ],
);

/// `build` of a config whose `one_row` names two groups that share a rule.
const OVERLAP_GROUP: Failing<'_> = Failing::new(
    GROUP_OVERLAP,
    &[
        "build",
        "--config",
        "overlap-group.toml",
        "--reports",
        "reports",
    ],
);

/// `build --out` into a folder that does not exist.
const NO_FOLDER: Failing<'_> = Failing::new(
    OUT_FAILED,
    &[
        "build",
        "--config",
        "compliance.toml",
        "--reports",
        "reports",
        "--out",
        "nowhere",
    ],
);

/// `build` of a config record with no Board on PATH.
const NO_BOARD_PROGRAM: Failing<'_> = Failing::new(
    NO_BOARD,
    &[
        "build",
        "--config",
        "board:/compliance.toml",
        "--reports",
        "reports",
    ],
);

/// `build` of a config record through a Board that answers with no
/// document.
const NO_RECORD: Failing<'_> = Failing::new(
    NO_CONFIG,
    &[
        "build",
        "--config",
        "board:/compliance.toml",
        "--reports",
        "reports",
    ],
)
.env(&[("COMPLIANCE_SITE_BOARD_PROGRAM", Some("bin/board"))]);

/// `fetch` of a config with a GitHub source and no gh on PATH. PATH names
/// only the fixture's bin/, which holds no gh, because /usr/bin holds gh
/// on a CI runner; compliance-site reads the relative entry from the
/// directory the run starts in.
const NO_GH_PROGRAM: Failing<'_> = Failing::new(
    NO_GH,
    &[
        "fetch",
        "--config",
        "compliance.toml",
        "--reports",
        "fetched",
    ],
)
.env(&[("PATH", Some("bin"))]);

/// `fetch` into a reports directory that is a file, where the fetch cannot
/// open its lock.
const REPORTS_FILE: Failing<'_> = Failing::new(
    WRITE_FAILED,
    &["fetch", "--config", "local.toml", "--reports", "local.toml"],
);

/// The command lines that start compliance-site's recovery chains.
const STARTS: &[Failing<'_>] = &[
    INVALID,
    BOARD_SOURCE,
    TRIAL_OUTSIDE,
    UNKNOWN_GROUP,
    OVERLAP_GROUP,
    NO_FOLDER,
    NO_BOARD_PROGRAM,
    NO_RECORD,
    NO_GH_PROGRAM,
    REPORTS_FILE,
];

/// The lines that differ from a refused line by one word and succeed.
const PAIRS: &[Twin<'_>] = &[
    Twin::new(INVALID, BUILD),
    Twin::new(BOARD_SOURCE, BUILD),
    Twin::new(TRIAL_OUTSIDE, BUILD),
    Twin::new(UNKNOWN_GROUP, BUILD),
    Twin::new(OVERLAP_GROUP, BUILD),
    Twin::new(
        NO_FOLDER,
        &[
            "build",
            "--config",
            "compliance.toml",
            "--reports",
            "reports",
            "--out",
            "site",
        ],
    ),
    Twin::new(NO_BOARD_PROGRAM, BUILD),
    Twin::new(NO_RECORD, BUILD),
    Twin::new(NO_GH_PROGRAM, FETCH),
    Twin::new(REPORTS_FILE, FETCH),
];

/// The reason that a page without its marker has no start here.
const NO_MARKER: &str = "It needs a binary whose embedded page lacks the document's marker, and every build embeds ui/dist/compliance.html, which has one; tests/compliance_site.rs provokes it with a page that lacks it.";

/// The reason that a refused variable has no start here.
const NO_REFUSED_VARIABLE: &str = "starmap.toml declares only variables of the type path, which take every value, so no environment provokes it; it stays declared for a variable with a stricter type.";

/// The reason that a fetch another holds the lock against has no start
/// here.
const NO_HELD_LOCK: &str = "It needs another fetch that holds the lock of the same reports directory, and each start runs alone; tests/compliance_fetch.rs provokes it by holding the lock while the fetch runs.";

/// The codes that no start of this suite provokes.
const UNPROVOKED: &[Unprovoked<'_>] = &[
    Unprovoked::new(NO_PAGE, NO_MARKER),
    Unprovoked::new(FETCH_BUSY, NO_HELD_LOCK),
    Unprovoked::new(ENVIRONMENT_INVALID, NO_REFUSED_VARIABLE),
];

/// The reason that `self environment list` has no `--limit` or `--all`.
const ENVIRONMENT_LIST: &str = "crumbkit-starmap mounts the command with its own arguments, and the list holds the few variables starmap.toml declares and those crumbkit reads, so it never needs a page.";

/// The reason that `self environment list` is excused from the screen
/// check, which fails it because it has no `--limit` or `--all`. Its rows
/// are also wider than 80 columns, so its 12 rows fill more than 22 screen
/// rows when they are not cut to the terminal's width.
const ENVIRONMENT_SCREEN: &str = "self environment list prints one row for each variable the tool reads, and that number is fixed when the tool is built.";

/// The reason that the example check skips the examples of `self usage`,
/// `self figures list` and `self runs list`.
const DAILY: &str = "The output names the day the report starts, which changes every day, and tests/usage.rs checks the usage log instead.";

/// The reason that the example check skips the text example of `self
/// environment list`.
const STATE_PATH_WIDTH: &str = "The text table pads each column to its widest value, and the state directory's path, which the golden file holds as [XDG_STATE_HOME], has a different length on each machine; the --json example pins the same rows.";

/// compliance-site's opt-outs from crumbkit's conventions, which every
/// check reads.
const ALLOW: &[Allow] = &[
    Allow::new(Rule::ListPages, "self environment list", ENVIRONMENT_LIST),
    Allow::new(Rule::OneScreen, "self environment list", ENVIRONMENT_SCREEN),
    Allow::new(Rule::Examples, "self usage", DAILY),
    Allow::new(Rule::Examples, "self figures list", DAILY),
    Allow::new(Rule::Examples, "self runs list", DAILY),
    Allow::example("self environment list", &[], STATE_PATH_WIDTH),
];

/// The verbs that crumbkit's `completion` commands add to `list` and
/// `show`, and the verbs of crumbkit-usage's `self usage` and `self runs
/// export`, mounted at the paths crumbkit fixes for them.
const VERBS: &[&str] = &["install", "check", "print", "usage", "export"];

/// The settings of compliance-site's recovery check.
const RECOVERIES: Recoveries<'_> = Recoveries::lists(EXAMPLES, CODES)
    .starts(STARTS)
    .unprovoked(UNPROVOKED);

/// The settings of compliance-site's twin check.
const TWINS: Twins<'_> = Twins::lists(EXAMPLES, CODES)
    .pairs(PAIRS)
    .unprovoked(UNPROVOKED);

/// The budget of `self usage -h`, whose every line but the examples is
/// crumbkit-usage's text, and which repeats nothing.
const SELF_USAGE_PAGE: &str = "crumbkit-usage writes this page, and the --limit and --all lines it gained in crumbkit 0.9.4 take it past 1200 bytes; the page repeats nothing that could go.";

/// The budgets of compliance-site's help pages: crumbkit's defaults, and
/// a larger one for `self usage -h`.
const BUDGETS: Budgets = Budgets::new().nodes(&[Budget::new("self usage", 1_250, SELF_USAGE_PAGE)]);

/// The budgets of the paths through compliance-site's help, which are
/// crumbkit's defaults.
const PATH_BUDGETS: PathBudgets<'_> = PathBudgets::new("tests/golden/conventions/examples");

/// Everything the checks read, which `conventions!` expands to one test for
/// each check.
const SUITE: Suite<'_> = Suite::new(|| (Cli::command(), TOOL))
    .allow(ALLOW)
    .verbs(VERBS)
    .goldens("tests/golden/conventions")
    .examples(EXAMPLES)
    .recoveries(RECOVERIES)
    .twins(TWINS)
    .budgets(BUDGETS)
    .path_budgets(PATH_BUDGETS);

crumbkit_test::conventions!(SUITE);

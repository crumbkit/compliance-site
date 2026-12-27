//! `compliance-site fetch` prints one screen of repositories by default.
//! Its text prints the first 20 rows, failed ones first, and a count line
//! that names the command for the rest; `--all` prints every row, and
//! `--json` keeps up to 1,000 rows with the total. The fetch writes every
//! repository's report whatever the limit, and a failed repository makes
//! it exit with 1 whether or not its row prints.

#![cfg(test)]
// The runs give the binary a Unix PATH, as tests/conventions.rs does.
#![cfg(unix)]
#![cfg_attr(test, allow(clippy::disallowed_methods, reason = "BASE-5: test code"))]

use std::path::Path;
use std::process::{Command, Output, Stdio};

use serde_json::Value;

/// The number of repositories in the config, more than the 20 rows that
/// text prints by default.
const REPOSITORIES: usize = 25;

/// A folder that holds one report and a config of [`REPOSITORIES`]
/// repositories, each of which copies that report, so the fetch starts no
/// gh. The last `missing` of them copy a file that does not exist, so
/// they fail.
fn place(missing: usize) -> tempfile::TempDir {
    let root = tempfile::tempdir().unwrap();
    let report = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/conventions/reports/owner/app.json");
    std::fs::copy(report, root.path().join("report.json")).unwrap();
    let mut config = String::from(
        "schema = \"compliance-site/config/v1\"\ntitle = \"Compliance\"\nstale_after_days = 7\n\n\
         [source]\nkind = \"github-artifact\"\nworkflow = \"ci.yml\"\nartifact = \"rules-report\"\nbranch = \"main\"\n\n\
         [audits]\nkind = \"board\"\npath = \".\"\n\n[build]\nevery_hours = 24\n\n\
         [imposed]\nname = \"controls\"\nfrom = \"owner/controls\"\n",
    );
    for number in 1..=REPOSITORIES {
        let file = if number > REPOSITORIES - missing {
            "missing.json"
        } else {
            "report.json"
        };
        config.push_str(&format!(
            "\n[[repositories]]\nname = \"owner/repo-{number:02}\"\nsource = {{ kind = \"path\", path = \"{file}\" }}\n"
        ));
    }
    std::fs::write(root.path().join("compliance.toml"), config).unwrap();
    root
}

/// Runs `compliance-site fetch` in `place` with `extra` after its config
/// and reports flags.
fn run(place: &Path, extra: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_compliance-site"))
        .args(["fetch", "--config", "compliance.toml", "--reports", "out"])
        .args(extra)
        .current_dir(place)
        .env_clear()
        .env("PATH", "/usr/bin:/bin")
        .env("XDG_STATE_HOME", place.join("state"))
        .stdin(Stdio::null())
        .output()
        .unwrap()
}

/// Runs a fetch as [`run`] does, and checks that it succeeded.
fn fetch(place: &Path, extra: &[&str]) -> Output {
    let output = run(place, extra);
    assert!(output.status.success(), "{output:?}");
    output
}

/// The rows that the text output printed, the header left out.
fn text_rows(output: &Output) -> Vec<String> {
    String::from_utf8(output.stdout.clone())
        .unwrap()
        .lines()
        .skip(1)
        .map(str::to_owned)
        .collect()
}

#[test]
fn a_fetch_of_25_repositories_prints_20_rows_and_a_count_line_and_writes_every_report() {
    let place = place(0);
    let output = fetch(place.path(), &[]);
    assert_eq!(text_rows(&output).len(), 20, "{output:?}");
    let errors = String::from_utf8(output.stderr).unwrap();
    assert_eq!(
        errors.lines().next(),
        Some(
            "20 of 25 repositories; `compliance-site fetch --config compliance.toml --reports out --all` prints every one"
        ),
        "{errors}"
    );
    for number in 1..=REPOSITORIES {
        let written = place
            .path()
            .join(format!("out/owner/repo-{number:02}.json"));
        assert!(written.is_file(), "{} is missing", written.display());
    }
}

#[test]
fn a_fetch_with_all_prints_every_repository_and_no_count_line() {
    let place = place(0);
    let output = fetch(place.path(), &["--all"]);
    assert_eq!(text_rows(&output).len(), REPOSITORIES, "{output:?}");
    let errors = String::from_utf8(output.stderr).unwrap();
    assert!(!errors.contains(" of 25 repositories"), "{errors}");
}

#[test]
fn a_json_fetch_of_25_repositories_keeps_all_25_with_the_total() {
    let place = place(0);
    let output = fetch(place.path(), &["--json"]);
    let document: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(document["schema"], "compliance-site/fetched/v2");
    assert_eq!(document["data"].as_array().unwrap().len(), REPOSITORIES);
    assert_eq!(document["total"], REPOSITORIES);
    assert_eq!(document["truncated"], false);
}

#[test]
fn a_fetch_cut_to_one_row_prints_a_failed_repository_from_the_end_of_the_config_and_exits_with_1() {
    let place = place(2);
    let output = run(place.path(), &["--limit", "1"]);
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    let rows = text_rows(&output);
    assert_eq!(rows.len(), 1, "{output:?}");
    assert!(rows[0].contains("failed"), "{rows:?}");
    let errors = String::from_utf8(output.stderr).unwrap();
    assert!(errors.starts_with("1 of 25 repositories; "), "{errors}");
}

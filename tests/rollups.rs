//! The document and the page that a `compliance-site/config/v2` file builds:
//! its roll-ups, its kinds and the repositories it leaves out.
//!
//! `tests/fixtures/rollups/` holds the config and its reports, whose
//! repositories are invented. The document this test keeps beside them is the
//! one the page's own tests draw (`ui/tests/fixtures/compliance/rollup.ts`).
//! `SNAPSHOTS=overwrite cargo test` rewrites it.

#![cfg(test)]
#![expect(
    clippy::disallowed_methods,
    reason = "the tests start the compliance-site binary"
)]

use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

use serde_json::{Value, json};

/// An hour after the fixture reports were made.
const BUILT_AT: &str = "2026-12-01T07:00:00Z";

/// Returns the path of `relative` in the repository.
fn here(relative: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(relative)
}

/// The text of the fixture config.
fn config() -> String {
    std::fs::read_to_string(here("tests/fixtures/rollups/compliance.toml")).unwrap()
}

/// Runs `compliance-site build --json` with `config`'s text over the fixture
/// reports, writing the page into `out`.
fn build(config: &str, out: &Path) -> Output {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("compliance.toml");
    std::fs::write(&path, config).unwrap();
    Command::new(env!("CARGO_BIN_EXE_compliance-site"))
        .args([
            "build",
            "--json",
            "--config",
            path.to_str().unwrap(),
            "--reports",
            here("tests/fixtures/rollups/reports").to_str().unwrap(),
            "--built-at",
            BUILT_AT,
            "--out",
            out.to_str().unwrap(),
        ])
        .env_clear()
        .env("PATH", "/usr/bin:/bin")
        .env("XDG_STATE_HOME", dir.path())
        .stdin(Stdio::null())
        .output()
        .unwrap()
}

/// Runs `command`, which is `build` or `fetch`, with `config`'s text, every
/// file of the run in `dir` and what it writes in `dir`'s `out`.
fn refused_by(command: &str, json: bool, config: &str, dir: &Path) -> Output {
    let path = dir.join("compliance.toml");
    std::fs::write(&path, config).unwrap();
    let mut run = Command::new(env!("CARGO_BIN_EXE_compliance-site"));
    run.arg(command).arg("--config").arg(&path);
    if command == "build" {
        run.arg("--reports")
            .arg(here("tests/fixtures/rollups/reports"))
            .args(["--built-at", BUILT_AT, "--out"])
            .arg(dir.join("out"));
    } else {
        run.arg("--reports").arg(dir.join("out"));
    }
    if json {
        run.arg("--json");
    }
    run.env_clear()
        .env("PATH", dir)
        .env("XDG_STATE_HOME", dir.join("state"))
        .stdin(Stdio::null())
        .output()
        .unwrap()
}

/// The document that a build of `config` writes into `out`.
fn written(config: &str, out: &Path) -> Value {
    let output = build(config, out);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stdout)
    );
    serde_json::from_slice(&std::fs::read(out.join("compliance.json")).unwrap()).unwrap()
}

#[test]
fn a_v2_config_builds_the_document_that_the_page_tests_draw() {
    let out = tempfile::tempdir().unwrap();
    let document = written(&config(), out.path());
    let schema: Value = serde_json::from_slice(
        &std::fs::read(here(
            "tests/golden/schemas/compliance-site-compliance-v4.json",
        ))
        .unwrap(),
    )
    .unwrap();
    let problems: Vec<String> = jsonschema::validator_for(&schema)
        .unwrap()
        .iter_errors(&document)
        .map(|error| format!("{error} at {}", error.instance_path()))
        .collect();
    assert!(problems.is_empty(), "{problems:#?}");
    let golden = here("tests/fixtures/rollups/compliance.json");
    if std::env::var_os("SNAPSHOTS").is_some_and(|value| value == "overwrite") {
        let text = serde_json::to_string_pretty(&document).unwrap();
        std::fs::write(&golden, text + "\n").unwrap();
        return;
    }
    let expected: Value = serde_json::from_slice(&std::fs::read(&golden).unwrap()).unwrap();
    assert_eq!(
        document,
        expected,
        "{} differs; run SNAPSHOTS=overwrite cargo test to rewrite it",
        golden.display()
    );
}

#[test]
fn the_document_holds_each_line_the_kinds_and_the_repositories_left_out() {
    let out = tempfile::tempdir().unwrap();
    let document = written(&config(), out.path());
    let data = &document["data"];
    let states = |line: &Value| -> Vec<String> {
        line["cells"]
            .as_array()
            .unwrap()
            .iter()
            .map(|cell| cell["state"].as_str().unwrap().to_owned())
            .collect()
    };
    // In the config's order: cabin, charts, ferry, lantern, notes, rules.
    assert_eq!(
        states(&data["rollups"]["languages"][0]),
        [
            "opted_out",
            "not_counted",
            "stale",
            "stale",
            "not_counted",
            "not_counted"
        ]
    );
    assert_eq!(
        states(&data["rollups"]["concerns"][0]),
        [
            "compliant",
            "compliant",
            "failing",
            "compliant",
            "failing",
            "compliant"
        ]
    );
    assert_eq!(
        data["rollups"]["languages"][2]["reason"],
        "No shell standard exists."
    );
    assert_eq!(data["rollups"]["kinds"][1]["kind"], "service");
    assert_eq!(data["left_out"][0]["reason"], "It holds only a README.");
    assert_eq!(data["repositories"][0]["kind"], "command-line-tool");
}

#[test]
fn a_line_that_names_a_group_no_report_carries_is_refused_at_its_line() {
    // Every report must be read before a group counts as unknown, so the
    // repository without one leaves the config.
    let text = config()
        .replace(
            "[[repositories]]\nname = \"example/notes\"\nkind = \"library\"\n",
            "",
        )
        .replace("/rules/groups/pins", "/rules/groups/pin");
    let line = text
        .lines()
        .position(|line| line.contains("/rules/groups/pin\""))
        .unwrap()
        + 1;
    let out = tempfile::tempdir().unwrap();
    let output = build(&text, out.path());
    assert_eq!(output.status.code(), Some(1));
    let failure: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(
        failure["code"],
        "compliance-site::compliance::group_unknown"
    );
    assert_eq!(failure["fields"]["line"], line, "{failure}");
    assert_eq!(std::fs::read_dir(out.path()).unwrap().count(), 0);
}

#[test]
fn a_repository_without_a_kind_is_refused_and_nothing_is_written() {
    let out = tempfile::tempdir().unwrap();
    let output = build(&config().replace("kind = \"standard\"\n", ""), out.path());
    assert_eq!(output.status.code(), Some(1));
    let failure: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(
        failure["code"],
        "compliance-site::compliance::config_invalid"
    );
    assert_eq!(std::fs::read_dir(out.path()).unwrap().count(), 0);
}

#[test]
fn a_private_entry_puts_its_number_and_no_name_into_the_document() {
    let named = config();
    let only = named
        .split_inclusive('\n')
        .take_while(|line| !line.starts_with("[[left_out]]"))
        .collect::<String>();
    let schema: Value = serde_json::from_slice(
        &std::fs::read(here(
            "tests/golden/schemas/compliance-site-compliance-v4.json",
        ))
        .unwrap(),
    )
    .unwrap();
    for (text, entries) in [(named, 2), (only, 0)] {
        let out = tempfile::tempdir().unwrap();
        let before = written(&text, out.path());
        assert_eq!(before["data"].get("left_out_private"), None);
        let out = tempfile::tempdir().unwrap();
        let mut after = written(&format!("{text}\n[[left_out]]\nprivate = 5\n"), out.path());
        assert!(jsonschema::validator_for(&schema).unwrap().is_valid(&after));
        let data = after["data"].as_object_mut().unwrap();
        assert_eq!(data.remove("left_out_private"), Some(json!(5)));
        assert_eq!(
            data.get("left_out")
                .map_or(0, |list| list.as_array().unwrap().len()),
            entries
        );
        assert_eq!(after, before, "the number is all that the entry adds");
    }
}

#[test]
fn both_commands_refuse_a_private_entry_that_holds_more_and_print_nothing_else_of_it() {
    for (entry, words) in [
        (
            "private = 1\nrepositories = [\"example/hidden\"]\n",
            "has private and repositories",
        ),
        (
            "private = 1\n\"example/hidden\" = true\n",
            "has private and another key",
        ),
        (
            "private = 1\n[left_out.hidden]\nreason = \"Hidden.\"\n",
            "has private and another key",
        ),
        (
            "private = 1\nreposotories = [\"example/hidden\"]\n",
            "has private and another key",
        ),
        (
            "privat = 1\n",
            "has a key that is not private, repositories or reason",
        ),
        (
            "repositories = [\"example/hidden\"]\nreason = \"Hidden.\"\nreasn = \"Hidden.\"\n",
            "has a key that is not private, repositories or reason",
        ),
        (
            "private = 9007199254740992\n",
            "must be a whole number from 1 to 9007199254740991,",
        ),
    ] {
        let before = config();
        let line = before.lines().count() + 2;
        let text = format!("{before}\n[[left_out]]\n{entry}");
        for command in ["build", "fetch"] {
            for json in [true, false] {
                let dir = tempfile::tempdir().unwrap();
                let output = refused_by(command, json, &text, dir.path());
                let stdout = String::from_utf8_lossy(&output.stdout);
                let stderr = String::from_utf8_lossy(&output.stderr);
                let shown = format!("{command}, json {json}: {stdout}{stderr}");
                assert_eq!(output.status.code(), Some(1), "{shown}");
                if json {
                    let failure: Value = serde_json::from_slice(&output.stdout).unwrap();
                    assert_eq!(
                        failure["code"],
                        "compliance-site::compliance::config_invalid"
                    );
                    assert_eq!(failure["fields"]["line"], line, "{shown}");
                }
                assert!(shown.contains(words), "{shown}");
                for word in [
                    "hidden",
                    "Hidden",
                    "reposotories",
                    "privat ",
                    "reasn",
                    "9007199254740992",
                ] {
                    assert!(!shown.contains(word), "{shown}");
                }
                assert!(!dir.path().join("out").exists(), "{shown}");
            }
        }
    }
}

#[test]
fn both_commands_refuse_a_left_out_item_that_is_not_a_table_and_print_none_of_it() {
    let named = config();
    let only = named
        .split_inclusive('\n')
        .take_while(|line| !line.starts_with("[[left_out]]"))
        .collect::<String>();
    let line = only
        .lines()
        .position(|line| line.starts_with("title = "))
        .unwrap()
        + 1;
    for (value, words) in [
        ("[\"example/hidden\"]", "an item of left_out is not a table"),
        (
            "[{ private = 1 }, \"example/hidden\"]",
            "an item of left_out is not a table",
        ),
        ("\"example/hidden\"", "left_out is not a list of tables"),
    ] {
        let text = only.replacen("\ntitle = ", &format!("\nleft_out = {value}\ntitle = "), 1);
        for command in ["build", "fetch"] {
            for json in [true, false] {
                let dir = tempfile::tempdir().unwrap();
                let output = refused_by(command, json, &text, dir.path());
                let stdout = String::from_utf8_lossy(&output.stdout);
                let stderr = String::from_utf8_lossy(&output.stderr);
                let shown = format!("{command}, json {json}: {stdout}{stderr}");
                assert_eq!(output.status.code(), Some(1), "{shown}");
                if json {
                    let failure: Value = serde_json::from_slice(&output.stdout).unwrap();
                    assert_eq!(
                        failure["code"],
                        "compliance-site::compliance::config_invalid"
                    );
                    assert_eq!(failure["fields"]["line"], line, "{shown}");
                }
                assert!(shown.contains(words), "{shown}");
                assert!(!shown.contains("hidden"), "{shown}");
                assert!(!dir.path().join("out").exists(), "{shown}");
            }
        }
    }
}

#[test]
fn markup_and_control_characters_of_the_config_reach_the_page_as_text() {
    let hostile = "</script><img src=x onerror=alert(1)>\u{1b}[31m\u{202e}";
    let escaped = "</script><img src=x onerror=alert(1)>\\u001B[31m\\u202E";
    let text = config()
        .replace("name = \"Rust\"", &format!("name = \"Rust{escaped}\""))
        .replace(
            "\"It holds only a README.\"",
            &format!("\"A README.{escaped}\""),
        );
    let out = tempfile::tempdir().unwrap();
    let document = written(&text, out.path());
    assert_eq!(
        document["data"]["rollups"]["languages"][0]["name"],
        json!(format!("Rust{hostile}"))
    );
    assert_eq!(
        document["data"]["left_out"][0]["reason"],
        json!(format!("A README.{hostile}"))
    );
    let page = std::fs::read_to_string(out.path().join("compliance.html")).unwrap();
    assert!(!page.contains("<img src=x"), "no element of the config's");
    assert!(
        page.contains("\\u003cimg src=x onerror=alert(1)>"),
        "the page holds the text with its < escaped"
    );
    assert!(!page.contains('\u{1b}'), "the control character is escaped");
}

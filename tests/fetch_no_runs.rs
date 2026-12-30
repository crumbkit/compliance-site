//! The text of `compliance-site fetch` says `none` where GitHub holds no run
//! for a repository, also when no repository has one, while `--json` keeps
//! null. A repository whose report is copied from a path has no runs to look
//! for, so its cells stay empty.

#![cfg(test)]
// The fake gh is a shell script, so these tests run on Unix alone.
#![cfg(unix)]
#![cfg_attr(test, allow(clippy::disallowed_methods, reason = "BASE-5: test code"))]

use std::os::unix::fs::PermissionsExt as _;
use std::path::Path;
use std::process::{Command, Output, Stdio};

use serde_json::Value;

/// A fake gh that knows two repositories: the workflow of `owner/idle` has
/// no run, and the one run of `owner/quiet` holds no artifact.
const GH: &str = r#"#!/bin/sh
case "$*" in
  *--version*) echo "gh version 2.0.0" ;;
  *artifacts*) ;;
  *owner/idle*) echo '{"total_count": 0, "workflow_runs": []}' ;;
  *owner/quiet*) echo '{"total_count": 1, "workflow_runs": [{"id": 9301, "run_number": 3, "head_sha": "cccccccccccccccccccccccccccccccccccccccc", "head_branch": "main", "run_started_at": "2026-12-01T06:00:00Z", "created_at": "2026-12-01T06:00:00Z", "html_url": "https://github.com/owner/quiet/actions/runs/9301", "event": "push", "head_repository": {"full_name": "owner/quiet"}}]}' ;;
  *) echo "unexpected: $*" >&2; exit 1 ;;
esac
"#;

/// The start of a config whose repositories read a workflow's artifact.
const CONFIG: &str = r#"schema = "compliance-site/config/v1"
title = "Compliance"

[source]
kind = "github-artifact"
workflow = "ci.yml"
artifact = "rules-report"
branch = "main"
every_hours = 24

[imposed]
name = "controls"
from = "owner/controls"
"#;

/// A folder with the fake gh and a config of `repositories`, each the TOML
/// of one `[[repositories]]` entry.
fn place(repositories: &[&str]) -> tempfile::TempDir {
    let root = tempfile::tempdir().unwrap();
    let gh = root.path().join("bin/gh");
    std::fs::create_dir(root.path().join("bin")).unwrap();
    std::fs::write(&gh, GH).unwrap();
    std::fs::set_permissions(&gh, std::fs::Permissions::from_mode(0o755)).unwrap();
    std::fs::write(root.path().join("local.json"), "{\"local\": true}\n").unwrap();
    let mut config = CONFIG.to_owned();
    for repository in repositories {
        config.push_str(&format!("\n[[repositories]]\n{repository}\n"));
    }
    std::fs::write(root.path().join("compliance.toml"), config).unwrap();
    root
}

/// Runs `compliance-site fetch` in `place` with `extra` after its config
/// and reports flags, and checks that it succeeded.
fn fetch(place: &Path, extra: &[&str]) -> Output {
    let output = Command::new(env!("CARGO_BIN_EXE_compliance-site"))
        .args(["fetch", "--config", "compliance.toml", "--reports", "out"])
        .args(extra)
        .current_dir(place)
        .env_clear()
        .env("PATH", format!("{}/bin:/usr/bin:/bin", place.display()))
        .env("XDG_STATE_HOME", place.join("state"))
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    output
}

/// The words of each line that `output` printed.
fn words(output: &Output) -> Vec<Vec<String>> {
    String::from_utf8(output.stdout.clone())
        .unwrap()
        .lines()
        .map(|line| line.split_whitespace().map(str::to_owned).collect())
        .collect()
}

#[test]
fn a_fetch_that_finds_no_report_anywhere_prints_none_as_each_report_run() {
    let place = place(&["name = \"owner/quiet\"", "name = \"owner/idle\""]);
    let lines = words(&fetch(place.path(), &[]));
    assert_eq!(
        lines,
        [
            vec!["REPOSITORY", "STATE", "NEWEST_RUN", "REPORT_RUN"],
            vec!["owner/quiet", "no_report", "3", "none"],
            vec!["owner/idle", "no_report", "none", "none"],
        ]
    );
}

#[test]
fn a_json_fetch_that_finds_no_run_keeps_null() {
    let place = place(&["name = \"owner/idle\""]);
    let output = fetch(place.path(), &["--json"]);
    let document: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(document["data"][0]["newest_run"], Value::Null, "{document}");
    assert_eq!(document["data"][0]["report_run"], Value::Null, "{document}");
}

#[test]
fn a_fetch_that_only_copies_reports_prints_no_run_columns() {
    let place =
        place(&["name = \"owner/local\"\nsource = { kind = \"path\", path = \"local.json\" }"]);
    let lines = words(&fetch(place.path(), &[]));
    assert_eq!(
        lines,
        [vec!["REPOSITORY", "STATE"], vec!["owner/local", "copied"]]
    );
}

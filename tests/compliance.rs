//! `compliance-site build` through the binary, against the config in
//! `tests/fixtures/compliance/` and the reports that the pinned Board
//! printed beside it (`tests/fixtures/board/make-reports.sh`).
//!
//! The document the fixtures build is `tests/fixtures/compliance/
//! compliance.json`, the sample that the pages and the headless packages
//! read, and the text summary is `tests/golden/compliance/summary.txt`.
//! `SNAPSHOTS=overwrite cargo test` rewrites the goldens. The contract test
//! needs the Board that `scripts/install-test-tools.sh` installs.

#![cfg(test)]
#![expect(
    clippy::disallowed_methods,
    reason = "the test starts the flightdeck binary and the pinned board"
)]

use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

use serde_json::Value;

/// Returns the path of `relative` in the repository.
fn here(relative: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(relative)
}

/// The fixture config.
fn config() -> PathBuf {
    here("tests/fixtures/compliance/compliance.toml")
}

/// The fixture reports directory.
fn reports() -> PathBuf {
    here("tests/fixtures/compliance/reports")
}

/// Reads the JSON file at `path`.
fn json_file(path: &Path) -> Value {
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

/// One hour after the reports in `reports` were made, so every report reads
/// current and owner/app's suite run is within the window.
fn built_at_of(reports: &Path) -> String {
    let report = json_file(&reports.join("owner/app.json"));
    let generated: jiff::Timestamp = report["generated"].as_str().unwrap().parse().unwrap();
    let at = generated
        .checked_add(jiff::SignedDuration::from_hours(1))
        .unwrap();
    format!("{at:.0}")
}

/// Runs flightdeck with `args` and a cleared environment.
fn flightdeck(args: &[&str]) -> Output {
    let state = tempfile::tempdir().unwrap();
    Command::new(env!("CARGO_BIN_EXE_compliance-site"))
        .args(args)
        .env_clear()
        .env("PATH", "/usr/bin:/bin")
        .env("XDG_STATE_HOME", state.path())
        .stdin(Stdio::null())
        .output()
        .unwrap()
}

/// Runs `compliance-site build` over the fixtures with `extra`.
fn build(extra: &[&str]) -> Output {
    build_of(&reports(), extra)
}

/// Runs `compliance-site build` over the fixture config and the
/// reports in `reports`, one hour after they were made, with `extra`.
fn build_of(reports: &Path, extra: &[&str]) -> Output {
    let config = config();
    let at = built_at_of(reports);
    let mut args = vec![
        "build",
        "--config",
        config.to_str().unwrap(),
        "--reports",
        reports.to_str().unwrap(),
        "--built-at",
        &at,
        "--build-run",
        "Build run #412",
    ];
    args.extend(extra);
    flightdeck(&args)
}

/// Compares `actual` with the file at `relative`, or rewrites it when
/// `SNAPSHOTS=overwrite` is set.
fn golden(relative: &str, actual: &[u8]) {
    let path = here(relative);
    if std::env::var_os("SNAPSHOTS").is_some_and(|value| value == "overwrite") {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, actual).unwrap();
        return;
    }
    let expected = std::fs::read(&path).unwrap_or_default();
    assert_eq!(
        String::from_utf8_lossy(actual),
        String::from_utf8_lossy(&expected),
        "{} differs; run SNAPSHOTS=overwrite cargo test to rewrite it",
        path.display()
    );
}

/// Fails with the standard error unless `output` exited with `code`.
fn assert_exit(output: &Output, code: i32) {
    assert_eq!(
        output.status.code(),
        Some(code),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

/// Fails the test with every place where `document` breaks `schema`.
fn assert_valid(schema: &Value, document: &Value) {
    let validator = jsonschema::validator_for(schema).unwrap();
    let problems: Vec<String> = validator
        .iter_errors(document)
        .map(|error| format!("{error} at {}", error.instance_path()))
        .collect();
    assert!(problems.is_empty(), "{problems:#?}");
}

#[test]
fn compliance_build_prints_a_line_per_repository_with_its_report_time_and_counts() {
    let output = build(&[]);
    assert_exit(&output, 0);
    golden("tests/golden/compliance/summary.txt", &output.stdout);
}

#[test]
fn compliance_build_json_prints_the_sample_document_that_matches_its_published_schema() {
    let output = build(&["--json"]);
    assert_exit(&output, 0);
    golden("tests/fixtures/compliance/compliance.json", &output.stdout);
    let document: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(document["schema"], "compliance-site/compliance/v2");
    assert_valid(
        &json_file(&here(
            "tests/golden/schemas/compliance-site-compliance-v2.json",
        )),
        &document,
    );
}

/// Copies the fixture reports of `names` into a new directory, with
/// `change` applied to owner/api's.
fn copied(names: &[&str], change: impl Fn(&mut Value)) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let owner = dir.path().join("owner");
    std::fs::create_dir(&owner).unwrap();
    for name in names {
        let mut report = json_file(&reports().join(format!("owner/{name}.json")));
        if *name == "api" {
            change(&mut report);
        }
        std::fs::write(
            owner.join(format!("{name}.json")),
            serde_json::to_vec(&report).unwrap(),
        )
        .unwrap();
    }
    dir
}

/// Gives `/rules/rust/server` in `report` the targets `targets`.
fn server_targets(report: &mut Value, targets: &Value) {
    for rule in report["rules"].as_array_mut().unwrap() {
        if rule["id"] == "/rules/rust/server" {
            rule["targets"] = targets.clone();
        }
    }
}

#[test]
fn two_reports_that_give_a_rule_different_targets_print_one_warning_and_still_build() {
    let dir = copied(&["app", "api"], |report| {
        server_targets(report, &serde_json::json!(["body"]));
    });
    let output = build_of(dir.path(), &[]);
    assert_exit(&output, 0);
    let stderr = String::from_utf8_lossy(&output.stderr);
    let warnings: Vec<&str> = stderr
        .lines()
        .filter(|line| line.starts_with("Warning"))
        .collect();
    assert_eq!(
        warnings,
        [
            "Warning compliance-site::compliance::reports_disagree: the reports of owner/api and owner/app give the rule /rules/rust/server different targets; owner/api's, first by repository name, decides"
        ],
        "{stderr}"
    );
    let output = build_of(dir.path(), &["--json"]);
    assert_exit(&output, 0);
    let document: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(
        document["data"]["warnings"][0]["reports"],
        serde_json::json!(["owner/api", "owner/app"])
    );
}

#[test]
fn two_reports_that_agree_on_a_rules_targets_print_no_warning() {
    let dir = copied(&["app", "api"], |report| {
        server_targets(report, &serde_json::json!(["file"]));
    });
    let output = build_of(dir.path(), &[]);
    assert_exit(&output, 0);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(!stderr.contains("Warning"), "{stderr}");
}

#[test]
fn out_writes_compliance_json_with_the_document_that_json_prints() {
    let out = tempfile::tempdir().unwrap();
    let output = build(&["--json", "--out", out.path().to_str().unwrap()]);
    assert_exit(&output, 0);
    // The printed document also names the files it wrote, under `site`,
    // which compliance.json leaves out.
    let mut printed: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert!(printed["data"]["site"].is_object(), "{printed}");
    printed["data"].as_object_mut().unwrap().remove("site");
    let written: Value =
        serde_json::from_slice(&std::fs::read(out.path().join("compliance.json")).unwrap())
            .unwrap();
    assert_eq!(written, printed);
    let mut names: Vec<_> = std::fs::read_dir(out.path())
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect();
    names.sort();
    assert_eq!(
        names,
        ["compliance.html", "compliance.json"],
        "no temporary file is left"
    );
}

#[test]
fn out_into_a_missing_directory_fails_with_out_failed() {
    let out = tempfile::tempdir().unwrap();
    let missing = out.path().join("missing");
    let output = build(&["--json", "--out", missing.to_str().unwrap()]);
    assert_exit(&output, 1);
    let failure: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(failure["code"], "compliance-site::compliance::out_failed");
}

#[cfg(unix)]
#[test]
fn a_failed_write_leaves_the_earlier_compliance_json_unchanged() {
    use std::os::unix::fs::PermissionsExt as _;

    let out = tempfile::tempdir().unwrap();
    let earlier = out.path().join("compliance.json");
    std::fs::write(&earlier, b"earlier\n").unwrap();
    let read_only = std::fs::Permissions::from_mode(0o555);
    std::fs::set_permissions(out.path(), read_only).unwrap();
    let output = build(&["--json", "--out", out.path().to_str().unwrap()]);
    std::fs::set_permissions(out.path(), std::fs::Permissions::from_mode(0o755)).unwrap();
    assert_exit(&output, 1);
    let failure: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(failure["code"], "compliance-site::compliance::out_failed");
    assert_eq!(std::fs::read(&earlier).unwrap(), b"earlier\n");
}

#[test]
fn a_config_of_another_schema_fails_with_config_invalid_and_its_line() {
    let dir = tempfile::tempdir().unwrap();
    let text = std::fs::read_to_string(config())
        .unwrap()
        .replace("compliance-site/config/v1", "compliance-site/config/v9");
    let path = dir.path().join("compliance.toml");
    std::fs::write(&path, text).unwrap();
    let reports = reports();
    let output = flightdeck(&[
        "build",
        "--config",
        path.to_str().unwrap(),
        "--reports",
        reports.to_str().unwrap(),
        "--json",
    ]);
    assert_exit(&output, 1);
    let failure: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(
        failure["code"],
        "compliance-site::compliance::config_invalid"
    );
    assert_eq!(failure["fields"]["line"], 3, "{failure}");
}

/// Builds with the fixture config, its schema `id`, into an empty directory,
/// and returns the output and whether the build wrote a file there.
fn build_with_schema(id: &str) -> (Output, bool) {
    let dir = tempfile::tempdir().unwrap();
    let text = std::fs::read_to_string(config())
        .unwrap()
        .replace("compliance-site/config/v1", id);
    let path = dir.path().join("compliance.toml");
    std::fs::write(&path, text).unwrap();
    let out = dir.path().join("site");
    std::fs::create_dir(&out).unwrap();
    let output = flightdeck(&[
        "build",
        "--config",
        path.to_str().unwrap(),
        "--reports",
        reports().to_str().unwrap(),
        "--out",
        out.to_str().unwrap(),
        "--json",
    ]);
    let written = std::fs::read_dir(&out).unwrap().next().is_some();
    (output, written)
}

#[test]
fn a_config_of_the_old_id_fails_with_a_repair_that_names_the_new_id_and_writes_nothing() {
    let (output, written) = build_with_schema("flightdeck/compliance-config/v1");
    assert_exit(&output, 1);
    let failure: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(
        failure["code"],
        "compliance-site::compliance::config_invalid"
    );
    assert_eq!(failure["fields"]["line"], 3, "{failure}");
    assert_eq!(
        failure["recovery"],
        serde_json::json!({
            "kind": "after",
            "repair": "write schema = \"compliance-site/config/v1\" at the line named",
            "then": {"kind": "retry"},
        }),
        "{failure}"
    );
    assert!(
        failure["message"]
            .as_str()
            .unwrap()
            .ends_with("; nothing was written"),
        "{failure}"
    );
    assert!(!written);
}

#[test]
fn a_config_of_the_new_id_builds_and_writes_the_site() {
    let (output, written) = build_with_schema("compliance-site/config/v1");
    assert_exit(&output, 0);
    assert!(written);
}

#[test]
fn a_source_table_with_no_branch_fails_the_build_at_its_kind_line_and_writes_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let text = std::fs::read_to_string(config())
        .unwrap()
        .replace("branch = \"main\"\n", "");
    let line = text
        .lines()
        .position(|line| line == "kind = \"github-artifact\"")
        .unwrap()
        + 1;
    let path = dir.path().join("compliance.toml");
    std::fs::write(&path, text).unwrap();
    let out = dir.path().join("site");
    std::fs::create_dir(&out).unwrap();
    let output = flightdeck(&[
        "build",
        "--config",
        path.to_str().unwrap(),
        "--reports",
        reports().to_str().unwrap(),
        "--out",
        out.to_str().unwrap(),
        "--json",
    ]);
    assert_exit(&output, 1);
    let failure: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(
        failure["code"],
        "compliance-site::compliance::config_invalid"
    );
    assert_eq!(failure["fields"]["line"], line, "{failure}");
    assert_eq!(
        failure["message"],
        format!(
            "the config is invalid at line {line}: [source] has kind github-artifact and names no branch; a github-artifact source names its workflow, artifact and branch"
        )
    );
    assert_eq!(
        std::fs::read_dir(&out).unwrap().count(),
        0,
        "nothing was written"
    );
}

#[test]
fn a_trial_folder_outside_the_imposed_root_fails_with_trial_outside_root_and_its_line() {
    let dir = tempfile::tempdir().unwrap();
    let text = std::fs::read_to_string(config()).unwrap().replace(
        "from = \"owner/controls\"\n",
        "from = \"owner/controls\"\ntrial = \"/trial\"\n",
    );
    let line = text
        .lines()
        .position(|line| line.starts_with("trial = "))
        .unwrap()
        + 1;
    let path = dir.path().join("compliance.toml");
    std::fs::write(&path, text).unwrap();
    let reports = reports();
    let out = dir.path().join("site");
    std::fs::create_dir(&out).unwrap();
    let output = flightdeck(&[
        "build",
        "--config",
        path.to_str().unwrap(),
        "--reports",
        reports.to_str().unwrap(),
        "--out",
        out.to_str().unwrap(),
        "--json",
    ]);
    assert_exit(&output, 1);
    let failure: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(
        failure["code"],
        "compliance-site::compliance::trial_outside_root"
    );
    assert_eq!(failure["fields"]["line"], line, "{failure}");
    assert_eq!(
        std::fs::read_dir(&out).unwrap().count(),
        0,
        "nothing was written"
    );
}

#[test]
fn an_invalid_report_fails_only_its_own_column() {
    let dir = tempfile::tempdir().unwrap();
    let owner = dir.path().join("owner");
    std::fs::create_dir(&owner).unwrap();
    for name in ["app", "ci"] {
        std::fs::copy(
            reports().join(format!("owner/{name}.json")),
            owner.join(format!("{name}.json")),
        )
        .unwrap();
    }
    std::fs::write(owner.join("api.json"), "{\"$type\": \"rules/report/v1\"}").unwrap();
    let config = config();
    let at = built_at_of(dir.path());
    let output = flightdeck(&[
        "build",
        "--config",
        config.to_str().unwrap(),
        "--reports",
        dir.path().to_str().unwrap(),
        "--built-at",
        &at,
        "--json",
    ]);
    assert_exit(&output, 0);
    let document: Value = serde_json::from_slice(&output.stdout).unwrap();
    let states: Vec<&Value> = document["data"]["repositories"]
        .as_array()
        .unwrap()
        .iter()
        .map(|column| &column["report"])
        .collect();
    assert_eq!(
        states,
        ["current", "invalid_report", "current", "no_report"],
        "{document}"
    );
    let api = &document["data"]["repositories"][1];
    assert_eq!(api["field"], "$type");
    let message = api["message"].as_str().unwrap();
    assert!(
        message.contains("rules/report/v1")
            && message.contains("Board 0.1.10")
            && message.contains("compliance-site reads rules/report/v3;"),
        "{message}"
    );
}

/// Copies the fixture reports into a new directory, with owner/api's
/// `$type` and Board version set to `kind` and `version`.
fn with_api_as(kind: &str, version: &str) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let owner = dir.path().join("owner");
    std::fs::create_dir(&owner).unwrap();
    for name in ["app", "api", "ci"] {
        let mut report = json_file(&reports().join(format!("owner/{name}.json")));
        if name == "api" {
            report["$type"] = Value::from(kind);
            report["board"]["version"] = Value::from(version);
        }
        std::fs::write(
            owner.join(format!("{name}.json")),
            serde_json::to_vec(&report).unwrap(),
        )
        .unwrap();
    }
    dir
}

/// Runs `compliance-site build --json` over the fixture config and
/// the reports in `reports` at `at`, and returns the document.
fn build_json_at(reports: &Path, at: &str) -> Value {
    let config = config();
    let output = flightdeck(&[
        "build",
        "--config",
        config.to_str().unwrap(),
        "--reports",
        reports.to_str().unwrap(),
        "--built-at",
        at,
        "--json",
    ]);
    assert_exit(&output, 0);
    serde_json::from_slice(&output.stdout).unwrap()
}

/// The report states of `document`'s columns, in order.
fn report_states(document: &Value) -> Vec<&str> {
    document["data"]["repositories"]
        .as_array()
        .unwrap()
        .iter()
        .map(|column| column["report"].as_str().unwrap())
        .collect()
}

#[test]
fn a_v2_report_reads_invalid_at_its_type_and_asks_for_board_0_1_10() {
    let dir = with_api_as("rules/report/v2", "0.1.9");
    let document = build_json_at(dir.path(), &built_at_of(&reports()));
    assert_eq!(
        report_states(&document),
        ["current", "invalid_report", "current", "no_report"],
        "{document}"
    );
    let api = &document["data"]["repositories"][1];
    assert_eq!(api["field"], "$type");
    let message = api["message"].as_str().unwrap();
    assert!(
        message.contains("rules/report/v2 from Board 0.1.9")
            && message.contains("compliance-site reads rules/report/v3;")
            && message.contains("Board 0.1.10"),
        "{message}"
    );
}

#[test]
fn a_v3_report_beside_it_still_reads_current() {
    let dir = with_api_as("rules/report/v3", "0.1.12");
    let document = build_json_at(dir.path(), &built_at_of(&reports()));
    assert_eq!(
        report_states(&document),
        ["current", "current", "current", "no_report"],
        "{document}"
    );
}

#[test]
fn a_report_of_another_type_reads_invalid_and_names_the_version_flightdeck_reads() {
    let dir = with_api_as("rules/report/v4", "0.1.12");
    let document = build_json_at(dir.path(), &built_at_of(&reports()));
    assert_eq!(
        report_states(&document),
        ["current", "invalid_report", "current", "no_report"],
        "{document}"
    );
    let api = &document["data"]["repositories"][1];
    assert_eq!(api["field"], "$type");
    let message = api["message"].as_str().unwrap();
    assert!(
        message.contains("compliance-site reads rules/report/v3")
            && !message.contains("rules/report/v2"),
        "{message}"
    );
}

#[test]
fn the_sample_reports_validate_against_the_copy_of_boards_v3_schema() {
    let schema = json_file(&here("tests/fixtures/board/rules-report-v3.schema.json"));
    for name in ["app", "api", "ci"] {
        let report = json_file(&reports().join(format!("owner/{name}.json")));
        assert_eq!(report["$type"], "rules/report/v3");
        assert_valid(&schema, &report);
    }
}

/// owner/api's report with its exists rule turned into a contains rule whose
/// files lack an expression.
fn with_lacking() -> Value {
    let mut report = json_file(&reports().join("owner/api.json"));
    let rules = report["rules"].as_array_mut().unwrap();
    let rule = rules
        .iter_mut()
        .find(|rule| rule["id"] == "/rules/docs/reference")
        .unwrap();
    rule["checker"] =
        serde_json::json!({"check": "contains", "file": "/patterns/sections.txt", "each": true});
    rule["result"] = serde_json::json!("lacking");
    rule["missing"] = serde_json::json!([]);
    rule["lacking"] = serde_json::json!([{"line": 2, "files": ["/docs/big.md"], "omitted": 0}]);
    report
}

#[test]
fn a_report_with_a_lacking_contains_rule_validates_against_boards_v3_schema() {
    let schema = json_file(&here("tests/fixtures/board/rules-report-v3.schema.json"));
    assert_valid(&schema, &with_lacking());
}

#[test]
fn the_fixture_config_validates_against_the_published_config_schema() {
    let text = std::fs::read_to_string(config()).unwrap();
    let config: Value = toml::from_str(&text).unwrap();
    assert_valid(
        &json_file(&here("tests/golden/schemas/compliance-site-config-v1.json")),
        &config,
    );
}

/// The Board that `scripts/install-test-tools.sh` installs, or a failure
/// that says to run it. The script installs it on Unix alone.
#[cfg(unix)]
fn pinned_board() -> PathBuf {
    let path = here(&format!(
        "target/test-tools/bin/board{}",
        std::env::consts::EXE_SUFFIX
    ));
    assert!(
        path.is_file(),
        "{} is missing; run scripts/install-test-tools.sh to install the pinned Board",
        path.display()
    );
    path
}

#[cfg(unix)]
#[test]
fn the_copy_of_boards_v3_report_schema_matches_what_the_pinned_board_installs() {
    // This Board serves the report's schema through `board plugin enable
    // rules`, which writes it into a board's `.board/types/`, and not
    // through `board schemas show`.
    let board = pinned_board();
    let home = tempfile::tempdir().unwrap();
    let controls = home.path().join("controls");
    std::fs::create_dir_all(controls.join(".board")).unwrap();
    std::fs::write(
        controls.join(".board/board.json"),
        r#"{"$type": "board/config/v1", "commit_on_put": false}"#,
    )
    .unwrap();
    let git = Command::new("git")
        .args(["init", "-q"])
        .current_dir(&controls)
        .output()
        .unwrap();
    assert!(git.status.success(), "{git:?}");
    let enabled = Command::new(&board)
        .args(["plugin", "enable", "rules"])
        .current_dir(&controls)
        .env_clear()
        .env("PATH", "/usr/bin:/bin")
        .env("HOME", home.path())
        .env("XDG_CONFIG_HOME", home.path().join("config"))
        .env("XDG_DATA_HOME", home.path().join("data"))
        .env("XDG_STATE_HOME", home.path().join("state"))
        .env("XDG_CACHE_HOME", home.path().join("cache"))
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert!(
        enabled.status.success(),
        "{}",
        String::from_utf8_lossy(&enabled.stderr)
    );
    assert_eq!(
        json_file(&controls.join(".board/types/rules/report/v3.schema.json")),
        json_file(&here("tests/fixtures/board/rules-report-v3.schema.json")),
        "the pinned Board's rules/report/v3 differs from the copy; run tests/fixtures/board/make-reports.sh with it"
    );
}

#[test]
fn rules_commit_marks_a_report_of_another_commit_behind_and_refuses_a_value_that_is_no_commit() {
    let read = json_file(&reports().join("owner/app.json"));
    let current = read["board"]["rules_commit"].as_str().unwrap().to_owned();
    let output = build(&["--json", "--rules-commit", &current]);
    assert_exit(&output, 0);
    let document: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(document["data"]["imposed"]["commit"], current.as_str());
    assert_eq!(
        document["data"]["repositories"][0]["drift"]["behind"],
        false
    );
    let newer = "a".repeat(40);
    let output = build(&["--json", "--rules-commit", &newer]);
    assert_exit(&output, 0);
    let document: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(document["data"]["repositories"][0]["drift"]["behind"], true);
    let output = build(&["--rules-commit", "main"]);
    assert_exit(&output, 2);
}

#[test]
fn without_rules_commit_the_build_names_the_newest_reports_commit_and_says_so() {
    let read = json_file(&reports().join("owner/app.json"));
    let current = read["board"]["rules_commit"].as_str().unwrap().to_owned();
    let output = build(&["--json"]);
    assert_exit(&output, 0);
    let document: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(document["data"]["imposed"]["commit"], current.as_str());
    assert_eq!(document["data"]["imposed"]["commit_from"], "newest_report");
    assert_eq!(
        document["data"]["repositories"][0]["drift"]["behind"],
        false
    );
    let output = build(&["--json", "--rules-commit", &current]);
    assert_exit(&output, 0);
    let document: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(document["data"]["imposed"]["commit_from"], "flag");
}

/// Runs `compliance-site build --json --out <dir>/site` over the
/// fixture reports with the fixture config and `matrix` after it, and returns
/// the output, the site directory and the line of the config that holds
/// `marker`.
fn build_with_matrix(matrix: &str, marker: &str) -> (Output, tempfile::TempDir, usize) {
    build_with_matrix_from(matrix, marker, &reports())
}

/// Builds as [`build_with_matrix`] does, reading the reports in `reports`.
fn build_with_matrix_from(
    matrix: &str,
    marker: &str,
    reports: &Path,
) -> (Output, tempfile::TempDir, usize) {
    let dir = tempfile::tempdir().unwrap();
    let text = format!("{}\n{matrix}", std::fs::read_to_string(config()).unwrap());
    let line = text
        .lines()
        .position(|line| line.starts_with(marker))
        .map_or(0, |at| at + 1);
    let path = dir.path().join("compliance.toml");
    std::fs::write(&path, text).unwrap();
    let out = dir.path().join("site");
    std::fs::create_dir(&out).unwrap();
    // A copy of the fixture reports differs only in the reports a test
    // breaks, so the time comes from the fixture's own owner/app report.
    let at = built_at_of(&crate::reports());
    let output = flightdeck(&[
        "build",
        "--config",
        path.to_str().unwrap(),
        "--reports",
        reports.to_str().unwrap(),
        "--built-at",
        &at,
        "--out",
        out.to_str().unwrap(),
        "--json",
    ]);
    (output, dir, line)
}

/// The files the build wrote into the site directory of `dir`.
fn site_files(dir: &tempfile::TempDir) -> usize {
    std::fs::read_dir(dir.path().join("site")).unwrap().count()
}

#[test]
fn a_config_without_matrix_builds_todays_golden_document() {
    let output = build(&["--json"]);
    assert_exit(&output, 0);
    let document: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert!(document["data"].get("joined").is_none(), "{document}");
    golden("tests/fixtures/compliance/compliance.json", &output.stdout);
}

#[test]
fn an_unknown_one_row_group_exits_1_and_writes_nothing() {
    let (output, dir, line) = build_with_matrix(
        "[matrix]\none_row = [\"/rules/groups/toolchain\"]\n",
        "one_row",
    );
    assert_exit(&output, 1);
    let failure: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(
        failure["code"],
        "compliance-site::compliance::group_unknown"
    );
    assert_eq!(failure["fields"]["line"], line, "{failure}");
    assert!(
        failure["message"]
            .as_str()
            .unwrap()
            .contains("[matrix] one_row names /rules/groups/toolchain, which no report carries"),
        "{failure}"
    );
    assert_eq!(site_files(&dir), 0, "nothing was written");
}

#[test]
fn an_unknown_one_row_group_builds_when_a_report_cannot_be_read() {
    // A report the build cannot read, such as a rules/report/v1 report or
    // one that is not JSON, may carry the group, so the build writes the
    // page and names that report.
    let unreadable: [fn(&str) -> String; 2] = [
        |text| text.replacen("rules/report/v3", "rules/report/v1", 1),
        |_| "this is not JSON".to_owned(),
    ];
    for rewrite in unreadable {
        let copied = tempfile::tempdir().unwrap();
        let owner = copied.path().join("owner");
        std::fs::create_dir(&owner).unwrap();
        for entry in std::fs::read_dir(reports().join("owner")).unwrap() {
            let path = entry.unwrap().path();
            let text = std::fs::read_to_string(&path).unwrap();
            let text = if path.ends_with("app.json") {
                rewrite(&text)
            } else {
                text
            };
            std::fs::write(owner.join(path.file_name().unwrap()), text).unwrap();
        }
        let (output, dir, _) = build_with_matrix_from(
            "[matrix]\none_row = [\"/rules/groups/toolchain\"]\n",
            "one_row",
            copied.path(),
        );
        assert_exit(&output, 0);
        let written = json_file(&dir.path().join("site/compliance.json"));
        let app = written["data"]["repositories"]
            .as_array()
            .unwrap()
            .iter()
            .find(|column| column["name"] == "owner/app")
            .unwrap()
            .clone();
        assert_eq!(app["report"], "invalid_report", "{app}");
    }
}

#[test]
fn a_known_group_builds() {
    let (output, dir, _) =
        build_with_matrix("[matrix]\none_row = [\"/rules/groups/rust\"]\n", "one_row");
    assert_exit(&output, 0);
    let written = json_file(&dir.path().join("site/compliance.json"));
    let joined = &written["data"]["joined"];
    assert_eq!(joined[0]["group"], "/rules/groups/rust", "{joined}");
    assert_eq!(joined[0]["by"], "one_row");
    assert_valid(
        &json_file(&here(
            "tests/golden/schemas/compliance-site-compliance-v2.json",
        )),
        &written,
    );
}

#[test]
fn a_rule_in_two_one_row_groups_exits_1() {
    let (output, dir, line) = build_with_matrix(
        "[matrix]\none_row = [\"/rules/groups/rust\", \"/rules/groups/server\"]\n",
        "one_row",
    );
    assert_exit(&output, 1);
    let failure: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(
        failure["code"],
        "compliance-site::compliance::group_overlap"
    );
    assert_eq!(failure["fields"]["line"], line, "{failure}");
    assert!(
        failure["message"].as_str().unwrap().contains(
            "/rules/rust/server is in two one_row groups, /rules/groups/rust and /rules/groups/server"
        ),
        "{failure}"
    );
    assert_eq!(site_files(&dir), 0, "nothing was written");
}

/// The fixture reports with owner/app's suite in the rust and server
/// groups.
fn suite_in_two_groups() -> tempfile::TempDir {
    let dir = copied(&["app", "api", "ci"], |_| {});
    let path = dir.path().join("owner/app.json");
    let mut app = json_file(&path);
    app["suites"][0]["groups"] = serde_json::json!(["/rules/groups/rust", "/rules/groups/server"]);
    std::fs::write(&path, serde_json::to_vec(&app).unwrap()).unwrap();
    dir
}

#[test]
fn a_suite_in_two_one_row_groups_exits_1_and_writes_nothing() {
    let reports = suite_in_two_groups();
    // A rule in both groups would refuse first, so the rust group alone
    // holds the rules here, and the suite is the one member they share.
    let rust_only = copied(&["app", "api", "ci"], |_| {});
    for name in ["app", "api", "ci"] {
        let path = rust_only.path().join(format!("owner/{name}.json"));
        let mut report = json_file(&reports.path().join(format!("owner/{name}.json")));
        for rule in report["rules"].as_array_mut().unwrap() {
            let groups: Vec<Value> = rule["groups"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|group| *group != "/rules/groups/server")
                .cloned()
                .collect();
            rule["groups"] = Value::Array(groups);
        }
        std::fs::write(&path, serde_json::to_vec(&report).unwrap()).unwrap();
    }
    let (output, dir, line) = build_with_matrix_from(
        "[matrix]\none_row = [\"/rules/groups/rust\", \"/rules/groups/server\"]\n",
        "one_row",
        rust_only.path(),
    );
    assert_exit(&output, 1);
    let failure: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(
        failure["code"],
        "compliance-site::compliance::group_overlap"
    );
    assert_eq!(failure["fields"]["line"], line, "{failure}");
    assert!(
        failure["message"].as_str().unwrap().contains(
            "/suites/app-rust-standard is in two one_row groups, /rules/groups/rust and /rules/groups/server"
        ),
        "{failure}"
    );
    assert_eq!(site_files(&dir), 0, "nothing was written");
}

#[test]
fn a_suite_in_one_one_row_group_builds_and_joins_that_groups_row() {
    let reports = suite_in_two_groups();
    let (output, _dir, _) = build_with_matrix_from(
        "[matrix]\none_row = [\"/rules/groups/rust\"]\n",
        "one_row",
        reports.path(),
    );
    assert_exit(&output, 0);
    let document: Value = serde_json::from_slice(&output.stdout).unwrap();
    let joined = &document["data"]["joined"][0];
    assert!(
        joined["members"]
            .as_array()
            .unwrap()
            .contains(&Value::from("/suites/app-rust-standard")),
        "{joined}"
    );
    assert_eq!(joined["section"], "measured", "its first member's section");
}

#[test]
fn an_unknown_written_word_exits_1_with_config_invalid_naming_the_field() {
    let (output, dir, line) = build_with_matrix("[matrix]\nwritten = \"per-team\"\n", "written");
    assert_exit(&output, 1);
    let failure: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(
        failure["code"],
        "compliance-site::compliance::config_invalid"
    );
    assert_eq!(failure["fields"]["line"], line, "{failure}");
    assert!(
        failure["message"]
            .as_str()
            .unwrap()
            .contains("[matrix] written"),
        "{failure}"
    );
    assert_eq!(site_files(&dir), 0, "nothing was written");
}

#[test]
fn the_per_group_written_word_builds_a_written_row_per_group() {
    let (output, dir, _) = build_with_matrix("[matrix]\nwritten = \"per-group\"\n", "written");
    assert_exit(&output, 0);
    let written = json_file(&dir.path().join("site/compliance.json"));
    let by: Vec<&Value> = written["data"]["joined"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| &row["by"])
        .collect();
    assert!(
        !by.is_empty() && by.iter().all(|by| *by == "written"),
        "{by:?}"
    );
}

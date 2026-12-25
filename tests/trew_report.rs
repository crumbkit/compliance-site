//! The document and the page built from a report that trew wrote, and
//! scripts/check-trew-report.sh, which CI's `contract` job runs.
//!
//! `tests/fixtures/trew/report.json` is a byte-for-byte copy of
//! `crates/trew-cli/tests/golden/report.json` in crumbkit/trew, which trew's
//! own test compares with the report trew writes. The script compares the
//! copy with trew's file at the commit that ci.yml pins for trew's
//! compliance.yml, so a moved pin also refreshes the copy, and these tests
//! show whether the page still reads it.

#![cfg(test)]
#![expect(
    clippy::disallowed_methods,
    reason = "the tests start the compliance-site binary, and the script with sh as CI does"
)]

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use serde_json::{Value, json};

/// The config of the one repository that trew's report names.
const CONFIG: &str = r#"schema = "compliance-site/config/v1"
title = "Compliance"
stale_after_days = 7

[source]
kind = "github-artifact"
workflow = "ci.yml"
artifact = "compliance"
branch = "main"

[audits]
kind = "board"
path = "."

[build]
every_hours = 24

[imposed]
name = "crumbkit"
from = "crumbkit/standards"

[matrix]
one_row = ["/rules/groups/testing"]

[[repositories]]
name = "acme/widgets"
"#;

/// The suite whose cases all passed.
const GATES: &str = "/suites/widgets-gates";

/// The suite whose case `phone` failed.
const BROWSERS: &str = "/suites/widgets-browsers";

/// The suite that has no run, because its case was not run.
const SOAK: &str = "/suites/widgets-soak";

/// Returns the path of `relative` in the repository.
fn here(relative: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(relative)
}

/// The document that `compliance-site build --out` writes from trew's
/// report an hour after trew made it, with the page beside it holding the
/// same document.
fn built() -> Value {
    let dir = tempfile::tempdir().unwrap();
    let config = dir.path().join("compliance.toml");
    std::fs::write(&config, CONFIG).unwrap();
    let reports = dir.path().join("reports");
    std::fs::create_dir_all(reports.join("acme")).unwrap();
    std::fs::copy(
        here("tests/fixtures/trew/report.json"),
        reports.join("acme/widgets.json"),
    )
    .unwrap();
    let out = dir.path().join("site");
    std::fs::create_dir(&out).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_compliance-site"))
        .arg("build")
        .arg("--config")
        .arg(&config)
        .arg("--reports")
        .arg(&reports)
        .arg("--out")
        .arg(&out)
        .args(["--built-at", "2026-12-06T13:00:00Z"])
        .env_clear()
        .env("XDG_STATE_HOME", dir.path().join("state"))
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    let text = std::fs::read_to_string(out.join("compliance.json")).unwrap();
    let document: Value = serde_json::from_str(&text).unwrap();
    let page = std::fs::read_to_string(out.join("compliance.html")).unwrap();
    assert_eq!(inlined_document(&page), document);
    document["data"].clone()
}

/// Returns the entry of `list` whose `key` is `value`.
fn entry<'a>(list: &'a Value, key: &str, value: &str) -> &'a Value {
    list.as_array()
        .unwrap()
        .iter()
        .find(|entry| entry[key] == value)
        .unwrap_or_else(|| panic!("no entry whose {key} is {value} in {list:#}"))
}

/// Returns the document inside `page`.
fn inlined_document(page: &str) -> Value {
    let open = "<script type=\"application/json\" id=\"compliance-document\">";
    let start = page.find(open).expect("the page holds the document") + open.len();
    let end = start + page[start..].find("</script>").unwrap();
    serde_json::from_str(&page[start..end]).unwrap()
}

#[test]
fn trews_report_reads_current_and_the_page_holds_its_document() {
    let document = built();
    let column = &document["repositories"][0];
    assert_eq!(column["name"], "acme/widgets");
    assert_eq!(column["report"], "current", "{column:#}");
    assert_eq!(column["board_version"], "trew 0.9.0");
}

#[test]
fn the_pinned_standard_that_trews_report_names_is_the_columns_pin() {
    let document = built();
    assert_eq!(
        document["repositories"][0]["standards"],
        json!([{
            "standard": "example-standards",
            "source": "acme/example-standards",
            "version": "0.1.0",
            "commit": "375a165a6da33aef97c8ead85f52dfe2756947bf",
            "behind": null,
        }])
    );
}

#[test]
fn trews_report_gives_a_passing_a_failing_and_an_unrun_suite() {
    let document = built();
    let cell = |suite: &str| entry(&document["rows"], "id", suite)["cells"][0].clone();
    assert_eq!(cell(GATES)["state"], "current");
    let browsers = cell(BROWSERS);
    assert_eq!(browsers["state"], "failing");
    assert_eq!(
        browsers["run"]["failed"],
        json!([{"case": "phone", "note": null}])
    );
    let soak = cell(SOAK);
    assert_eq!(soak["state"], "not_readable");
    assert_eq!(soak["code"], "team::soaks::skipped");
    assert_eq!(soak["run"], Value::Null);
}

#[test]
fn each_concern_group_counts_the_suites_that_trew_put_in_it() {
    let document = built();
    let group = |id: &str| entry(&document["groups"], "id", id).clone();
    let testing = group("/rules/groups/testing");
    assert_eq!(testing["title"], "Tests");
    assert_eq!(
        testing["cells"][0]["suites"],
        json!({"pass": 1, "fail": 1, "no_run": 0})
    );
    assert_eq!(testing["cells"][0]["state"], "failing");
    let concurrency = group("/rules/groups/concurrency");
    assert_eq!(
        concurrency["cells"][0]["suites"],
        json!({"pass": 1, "fail": 0, "no_run": 1})
    );
}

#[test]
fn a_joined_row_takes_the_failing_suites_state_from_trews_report() {
    let document = built();
    let row = entry(&document["joined"], "group", "/rules/groups/testing");
    assert_eq!(row["members"], json!([BROWSERS, GATES]));
    let cell = &row["cells"][0];
    assert_eq!(cell["state"], "failing");
    assert_eq!(cell["deciding"], json!([BROWSERS]));
}

#[test]
fn the_imposed_commit_is_the_standards_commit_that_trews_report_names() {
    let document = built();
    assert_eq!(
        document["imposed"]["commit"],
        "6d822f58355cab131b73bda9e203ab07e2214675"
    );
    assert_eq!(document["imposed"]["commit_from"], "newest_report");
    assert_eq!(document["repositories"][0]["drift"]["behind"], false);
    assert_eq!(document["repositories"][0]["drift"]["other_set"], false);
}

/// Returns the row of the imposed rule `id`, or `None` when the document
/// draws none.
fn rule_row<'a>(document: &'a Value, id: &str) -> Option<&'a Value> {
    document["rows"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["id"] == id)
}

#[test]
fn trews_report_reads_as_trews_type() {
    let document = built();
    assert_eq!(
        document["repositories"][0]["report_type"],
        "trew/compliance-report/v1"
    );
}

#[test]
fn an_opted_out_rule_reads_opted_out_with_its_reason_and_link() {
    let document = built();
    let row = rule_row(&document, "/rules/example-standards/BASE-5").expect("a row");
    let cell = &row["cells"][0];
    assert_eq!(cell["state"], "opted_out");
    assert_eq!(
        cell["reason"],
        "The widgets read no configuration, so there is nothing to load in one place."
    );
    assert_eq!(cell["link"], "https://github.com/acme/widgets/issues/12");
    assert_eq!(cell["declared_by"], "standards.toml");
}

#[test]
fn a_rule_standards_toml_declares_not_applicable_reads_not_applicable() {
    let document = built();
    let row = rule_row(&document, "/rules/example-standards/CLI-3").expect("a row");
    let cell = &row["cells"][0];
    assert_eq!(cell["state"], "not_applicable");
    assert_eq!(
        cell["reason"],
        "The repository builds no command-line program."
    );
    assert_eq!(cell["declared_by"], "standards.toml");
}

#[test]
fn a_rule_only_the_profile_rules_out_or_nothing_reports_draws_no_row() {
    let document = built();
    assert!(rule_row(&document, "/rules/example-standards/SVC-1").is_none());
    assert!(rule_row(&document, "/rules/example-standards/BASE-20").is_none());
    assert_eq!(
        document["repositories"][0]["not_reported"],
        json!(["/rules/example-standards/BASE-20"])
    );
}

#[test]
fn the_counts_hold_the_declared_rules_and_not_the_hidden_one() {
    let document = built();
    assert_eq!(document["counts"]["opted_out"], 1);
    assert_eq!(document["counts"]["not_applicable"], 1);
    assert_eq!(document["counts"]["not_reported"], 0);
    let effects = entry(&document["groups"], "id", "/rules/groups/effects");
    assert_eq!(effects["cells"][0]["counts"]["opted_out"], 1);
}

#[test]
fn the_groups_trew_reads_not_reached_read_not_reached_and_no_other_does() {
    // A group of only opted-out, not-applicable or not-reported rules is
    // not reached in both, and never the dash of a repository that does
    // not use the standard. compliance-site judges a suite's run itself,
    // so a group with a suite can read otherwise than trew's.
    let document = built();
    let report: Value =
        serde_json::from_slice(&std::fs::read(here("tests/fixtures/trew/report.json")).unwrap())
            .unwrap();
    let not_reached = |groups: &Value, state: fn(&Value) -> &Value| -> Vec<String> {
        groups
            .as_array()
            .unwrap()
            .iter()
            .filter(|group| state(group) == "not_reached")
            .map(|group| group["id"].as_str().unwrap().to_owned())
            .collect::<Vec<_>>()
    };
    let mut ours = not_reached(&document["groups"], |group| &group["cells"][0]["state"]);
    let mut trews = not_reached(&report["groups"], |group| &group["state"]);
    ours.sort();
    trews.sort();
    assert_eq!(ours, ["/rules/groups/effects", "/rules/groups/interface"]);
    assert_eq!(ours, trews);
}

/// scripts/check-trew-report.sh, a POSIX shell script that CI runs on Linux,
/// so its tests run on Unix alone.
#[cfg(unix)]
mod check {
    use std::path::Path;
    use std::process::{Command, Output};

    use super::here;

    /// The path of the copy in a checkout.
    const COPY: &str = "tests/fixtures/trew/report.json";

    /// The path of trew's file in crumbkit/trew.
    const THEIRS: &str = "crates/trew-cli/tests/golden/report.json";

    /// The commit that the checkout's ci.yml pins in these tests.
    const PIN: &str = "0123456789abcdef0123456789abcdef01234567";

    /// Writes `text` at `path`, with the directories above it.
    fn write(path: &Path, text: &str) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    /// The line of ci.yml that calls trew's compliance.yml at `commit`.
    fn call(commit: &str) -> String {
        format!("    uses: crumbkit/trew/.github/workflows/compliance.yml@{commit} # v0.4.0\n")
    }

    /// Runs the script in a checkout whose ci.yml is `workflow` and whose
    /// copy is `ours`, with a trew whose file at [`PIN`] is `theirs`, or has
    /// no file when `theirs` is `None`.
    fn check(workflow: &str, ours: &str, theirs: Option<&str>) -> Output {
        let dir = tempfile::tempdir().unwrap();
        let checkout = dir.path().join("checkout");
        let script = checkout.join("scripts/check-trew-report.sh");
        write(
            &script,
            &std::fs::read_to_string(here("scripts/check-trew-report.sh")).unwrap(),
        );
        write(&checkout.join(".github/workflows/ci.yml"), workflow);
        write(&checkout.join(COPY), ours);
        let trew = dir.path().join("trew");
        if let Some(theirs) = theirs {
            write(&trew.join(PIN).join(THEIRS), theirs);
        }
        Command::new("sh")
            .arg(&script)
            .arg(format!("file://{}", trew.display()))
            .output()
            .unwrap()
    }

    /// Asserts that the script refused with `code`, and returns what it said.
    fn refusal(output: Output, code: i32) -> String {
        assert_eq!(output.status.code(), Some(code), "{output:?}");
        let stderr = String::from_utf8(output.stderr).unwrap();
        assert!(stderr.contains("check-trew-report: "), "{stderr}");
        stderr
    }

    #[test]
    fn a_copy_that_differs_is_refused_naming_both_files_and_its_identical_twin_is_admitted() {
        let said = refusal(check(&call(PIN), "{}\n", Some("{ }\n")), 1);
        assert!(said.contains(COPY), "{said}");
        assert!(said.contains(&format!("{PIN}/{THEIRS}")), "{said}");
        let output = check(&call(PIN), "{}\n", Some("{}\n"));
        assert!(output.status.success(), "{output:?}");
    }

    #[test]
    fn a_copy_that_differs_only_in_its_last_line_break_is_refused() {
        refusal(check(&call(PIN), "{}", Some("{}\n")), 1);
    }

    #[test]
    fn a_download_that_fails_is_refused_and_says_so() {
        let said = refusal(check(&call(PIN), "{}\n", None), 2);
        assert!(said.contains("cannot download"), "{said}");
    }

    #[test]
    fn a_workflow_that_pins_no_commit_or_two_is_refused_and_one_pin_is_admitted() {
        let other = "f".repeat(40);
        for workflow in [
            String::new(),
            call("main"),
            format!("{}{}", call(PIN), call(&other)),
        ] {
            let said = refusal(check(&workflow, "{}\n", Some("{}\n")), 2);
            assert!(said.contains("ci.yml"), "{said}");
        }
        let output = check(&call(PIN), "{}\n", Some("{}\n"));
        assert!(output.status.success(), "{output:?}");
    }

    #[test]
    fn a_workflow_that_calls_one_commit_twice_is_admitted() {
        let workflow = format!("{}{}", call(PIN), call(PIN));
        let output = check(&workflow, "{}\n", Some("{}\n"));
        assert!(output.status.success(), "{output:?}");
    }

    #[test]
    fn the_contract_job_runs_the_script() {
        let text = std::fs::read_to_string(here(".github/workflows/ci.yml")).unwrap();
        let contract: Vec<&str> = text
            .lines()
            .skip_while(|line| *line != "  contract:")
            .skip(1)
            .take_while(|line| line.is_empty() || line.starts_with("    "))
            .map(str::trim)
            .collect();
        assert!(
            contract.contains(&"run: sh scripts/check-trew-report.sh"),
            "{contract:#?}"
        );
    }
}

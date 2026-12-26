//! scripts/compliance-results.sh, which turns the results of CI's `lane`,
//! `contract` and `ui` jobs into the trew/results/v1 document that CI's
//! `compliance` job reports with. Each rule that the `lane` job's Clippy and
//! tests check takes that job's result, each rule that a step of the `ui` job
//! checks takes that one's, each case of the suite `gates` takes its own
//! job's, and the script refuses a command line it cannot judge.

#![cfg(test)]
// The script is a POSIX shell script, which CI runs on Linux, so the tests
// run on Unix alone.
#![cfg(unix)]
#![expect(
    clippy::disallowed_methods,
    reason = "the tests run the script with sh, as CI's `results` job does"
)]

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use serde_json::Value;

/// The rules that the `lane` job checks, in the order the script prints
/// them.
const LANE_RULES: [&str; 14] = [
    "crumbkit/KIT-2",
    "crumbkit/KIT-4",
    "crumbkit/KIT-5",
    "crumbkit/KIT-6",
    "crumbkit/KIT-7",
    "crumbkit/KIT-8",
    "crumbkit/KIT-9",
    "crumbkit/KIT-PROC-1",
    "crumbkit/KIT-USE-2",
    "rust-standards/BASE-5",
    "rust-standards/BASE-21",
    "rust-standards/BASE-50",
    "rust-standards/PROC-1",
    "typescript-standards/EMB-5",
];

/// The rules that the `ui` job checks, in the order the script prints them,
/// each with the line of ci.yml that runs its check.
const UI_RULES: [(&str, &str); 3] = [
    ("typescript-standards/BASE-2", "run: pnpm run lint"),
    ("typescript-standards/BASE-11", "run: pnpm run knip"),
    (
        "typescript-standards/BASE-21",
        "run: pnpm run schemas --check",
    ),
];

/// The rules bound in rust-standards.toml and ui/typescript-standards.toml
/// that `trew report` judges by the version pin in their index.
const PINNED_RULES: [&str; 2] = ["rust-standards/BASE-58", "typescript-standards/BASE-35"];

/// The jobs whose results the script takes, each a case of the suite
/// `gates`, in the order the script prints them.
const JOBS: [&str; 3] = ["lane", "contract", "ui"];

/// A command line on which each job succeeded.
const PASSED: [&str; 3] = ["lane=success", "contract=success", "ui=success"];

/// The repository's root.
fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).to_path_buf()
}

/// Runs the script with `args`. A `result_<job>` is set in its environment
/// for each job, which the script ignores, so only the arguments give a
/// job's result.
fn script(args: &[&str]) -> Output {
    Command::new("sh")
        .arg(root().join("scripts/compliance-results.sh"))
        .args(args)
        .envs(JOBS.map(|job| (format!("result_{job}"), "success")))
        .output()
        .unwrap()
}

/// Runs the script with `args`, asserts it succeeds, and returns the
/// document it prints.
fn document_of(args: &[&str]) -> Value {
    let output = script(args);
    assert!(output.status.success(), "{args:?}: {output:?}");
    assert!(output.stderr.is_empty(), "{args:?}: {output:?}");
    serde_json::from_slice(&output.stdout).unwrap()
}

/// Asserts that the script refuses `args` with 2, a reason on standard
/// error and nothing on standard output.
fn assert_refused(args: &[&str]) {
    let output = script(args);
    assert_eq!(output.status.code(), Some(2), "{args:?}: {output:?}");
    assert!(output.stdout.is_empty(), "{args:?}: {output:?}");
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(stderr.starts_with("compliance-results: "), "{stderr}");
}

/// Returns the entries of `document` whose id starts with `prefix`, in
/// order.
fn entries<'a>(document: &'a Value, prefix: &str) -> Vec<&'a Value> {
    document["rules"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|entry| entry["id"].as_str().unwrap().starts_with(prefix))
        .collect()
}

/// Returns the ids of the entries of `document` that start with `prefix`,
/// in order.
fn ids(document: &Value, prefix: &str) -> Vec<String> {
    entries(document, prefix)
        .iter()
        .map(|entry| entry["id"].as_str().unwrap().to_owned())
        .collect()
}

/// Returns a result that differs from `result`. The jobs a test does not
/// judge finish with it, so an entry that took another job's result shows.
fn other_than(result: &str) -> &'static str {
    if result == "success" {
        "failure"
    } else {
        "success"
    }
}

/// Asserts that `entry` says what a job that finished with `result` gives.
fn assert_judged(entry: &Value, result: &str) {
    let (expected, code) = match result {
        "success" => ("pass", None),
        "failure" => ("fail", None),
        "cancelled" => ("not_run", Some("trew::lanes::cancelled")),
        "skipped" => ("not_run", Some("trew::lanes::skipped")),
        other => panic!("no job finishes with {other}"),
    };
    assert_eq!(entry["result"], expected, "{result}: {entry}");
    assert_eq!(
        entry.get("code").and_then(Value::as_str),
        code,
        "{result}: {entry}"
    );
    assert_eq!(entry["message"].is_string(), code.is_some(), "{entry}");
    assert_eq!(entry["output"].is_string(), result == "failure", "{entry}");
}

#[test]
fn each_result_of_a_job_judges_every_rule_it_checks_and_no_other_jobs_rule() {
    let rules: Vec<(&str, &str)> = LANE_RULES
        .map(|rule| (rule, "lane"))
        .into_iter()
        .chain(UI_RULES.map(|(rule, _)| (rule, "ui")))
        .collect();
    for judged in JOBS {
        for result in ["success", "failure", "cancelled", "skipped"] {
            let of = |job: &str| {
                if job == judged {
                    result
                } else {
                    other_than(result)
                }
            };
            let args = JOBS.map(|job| format!("{job}={}", of(job)));
            let document = document_of(&args.each_ref().map(String::as_str));
            assert_eq!(document["schema"], "trew/results/v1", "{document}");
            let entries: Vec<&Value> = entries(&document, "")
                .into_iter()
                .filter(|entry| !entry["id"].as_str().unwrap().starts_with("gates/"))
                .collect();
            assert_eq!(entries.len(), rules.len(), "{document}");
            for ((rule, job), entry) in rules.iter().zip(entries) {
                assert_eq!(entry["id"], *rule);
                assert_judged(entry, of(job));
            }
        }
    }
}

#[test]
fn each_case_of_the_gates_suite_takes_its_own_jobs_result() {
    for judged in JOBS {
        for result in ["success", "failure", "cancelled", "skipped"] {
            let of = |job: &str| {
                if job == judged {
                    result
                } else {
                    other_than(result)
                }
            };
            let args = JOBS.map(|job| format!("{job}={}", of(job)));
            let document = document_of(&args.each_ref().map(String::as_str));
            let cases = entries(&document, "gates/");
            assert_eq!(cases.len(), JOBS.len(), "{document}");
            for (job, entry) in JOBS.iter().zip(cases) {
                assert_eq!(entry["id"], format!("gates/{job}"));
                assert_judged(entry, of(job));
            }
        }
    }
}

#[test]
fn the_jobs_order_on_the_command_line_does_not_change_the_document() {
    assert_eq!(
        document_of(&["ui=skipped", "lane=success", "contract=failure"]),
        document_of(&["lane=success", "contract=failure", "ui=skipped"])
    );
}

#[test]
fn the_script_refuses_a_missing_job_and_admits_its_twin_that_names_each() {
    assert_refused(&[]);
    for missing in 0..PASSED.len() {
        let mut args = PASSED.to_vec();
        args.remove(missing);
        assert_refused(&args);
    }
    document_of(&PASSED);
}

#[test]
fn the_script_refuses_a_repeated_job_and_admits_each_job_once() {
    for repeated in PASSED {
        let mut args = PASSED.to_vec();
        args.push(repeated);
        assert_refused(&args);
    }
    document_of(&PASSED);
}

#[test]
fn the_script_refuses_an_unknown_job_and_admits_the_known_ones() {
    let mut args = PASSED.to_vec();
    args.push("windows=success");
    assert_refused(&args);
    document_of(&PASSED);
}

#[test]
fn the_script_refuses_an_unknown_result_and_admits_a_known_one() {
    for ui in ["ui=passed", "ui=", "ui"] {
        assert_refused(&["lane=success", "contract=success", ui]);
    }
    document_of(&["lane=success", "contract=success", "ui=failure"]);
}

/// Returns standards.toml.
fn standards() -> toml::Table {
    let text = std::fs::read_to_string(root().join("standards.toml")).unwrap();
    toml::from_str(&text).unwrap()
}

/// Returns the lines of the job `job` in ci.yml, trimmed and without
/// comments: the lines after its key, which is indented by two spaces, up
/// to the next line indented by less than four.
///
/// This reads lines because compliance-site has no YAML parser among its
/// dependencies. It misses a job key in quotes and any other indentation. A
/// YAML dev-dependency replaces it once a test needs more of the file.
fn job_lines(job: &str) -> Vec<String> {
    let text = std::fs::read_to_string(root().join(".github/workflows/ci.yml")).unwrap();
    let key = format!("  {job}:");
    text.lines()
        .skip_while(|line| *line != key)
        .skip(1)
        .take_while(|line| line.is_empty() || line.starts_with("    "))
        .map(|line| line.trim().to_owned())
        .filter(|line| !line.starts_with('#'))
        .collect()
}

#[test]
fn the_gates_suites_cases_are_the_jobs_that_the_script_judges_and_gate_and_results_need() {
    let standards = standards();
    let [suite] = standards["suite"].as_array().unwrap().as_slice() else {
        panic!("one suite");
    };
    assert_eq!(suite["name"].as_str(), Some("gates"));
    let cases: Vec<&str> = suite["cases"]
        .as_array()
        .unwrap()
        .iter()
        .map(|case| case.as_str().unwrap())
        .collect();
    assert_eq!(cases, JOBS);
    assert_eq!(
        ids(&document_of(&PASSED), "gates/"),
        JOBS.map(|job| format!("gates/{job}"))
    );
    let needs = format!("needs: [{}]", JOBS.join(", "));
    for job in ["gate", "results"] {
        assert!(job_lines(job).contains(&needs), "{job} has no `{needs}`");
    }
}

#[test]
fn the_results_job_passes_each_jobs_own_result_to_the_script() {
    let lines = job_lines("results");
    for job in JOBS {
        let name = job.to_uppercase();
        let variable = format!("{name}: ${{{{ needs.{job}.result }}}}");
        assert!(lines.contains(&variable), "no `{variable}` in {lines:#?}");
        let argument = format!("\"{job}=${name}\"");
        assert!(
            lines.iter().any(|line| line.contains(&argument)),
            "no {argument} in {lines:#?}"
        );
    }
}

#[test]
fn each_job_of_the_gates_suite_runs_on_every_event_that_compliance_runs_on() {
    for job in JOBS {
        let condition = job_lines(job)
            .into_iter()
            .take_while(|line| line != "steps:")
            .find(|line| line.starts_with("if:"));
        assert_eq!(condition, None, "{job} would be skipped in some runs");
    }
}

/// Returns the rules that the adoption map `file` binds, each named with
/// its `standard`.
fn bound_rules(file: &str, standard: &str) -> Vec<String> {
    let text = std::fs::read_to_string(root().join(file)).unwrap();
    let map: toml::Table = toml::from_str(&text).unwrap();
    let mut rules: Vec<String> = map["binding"]
        .as_array()
        .unwrap()
        .iter()
        .map(|binding| format!("{standard}/{}", binding["rule"].as_str().unwrap()))
        .collect();
    rules.sort();
    rules
}

/// Returns the rules that a `[[review]]` of standards.toml judges.
fn reviewed_rules() -> Vec<String> {
    standards()
        .get("review")
        .and_then(toml::Value::as_array)
        .map(|reviews| {
            reviews
                .iter()
                .map(|review| review["rule"].as_str().unwrap().to_owned())
                .collect()
        })
        .unwrap_or_default()
}

#[test]
fn every_bound_crumbkit_rule_takes_the_lane_jobs_result_or_a_review_and_never_both() {
    let judged = ids(&document_of(&PASSED), "crumbkit/");
    let reviewed: Vec<String> = reviewed_rules()
        .into_iter()
        .filter(|rule| rule.starts_with("crumbkit/"))
        .collect();
    for rule in &reviewed {
        assert!(
            !judged.contains(rule),
            "{rule} takes both a review and the lane job's result"
        );
    }
    let mut covered: Vec<String> = judged.into_iter().chain(reviewed).collect();
    covered.sort();
    assert_eq!(covered, bound_rules("crumbkit-standards.toml", "crumbkit"));
}

#[test]
fn every_bound_rust_or_typescript_rule_is_judged_once() {
    let document = document_of(&PASSED);
    let mut covered: Vec<String> = ["rust-standards/", "typescript-standards/"]
        .into_iter()
        .flat_map(|standard| ids(&document, standard))
        .chain(
            reviewed_rules()
                .into_iter()
                .filter(|rule| !rule.starts_with("crumbkit/")),
        )
        .chain(PINNED_RULES.map(str::to_owned))
        .collect();
    covered.sort();
    let mut bound = bound_rules("rust-standards.toml", "rust-standards");
    bound.extend(bound_rules(
        "ui/typescript-standards.toml",
        "typescript-standards",
    ));
    assert_eq!(covered, bound);
}

#[test]
fn the_lane_job_calls_the_shared_lane_whose_clippy_and_tests_check_its_rules() {
    assert!(
        job_lines("lane").iter().any(|line| {
            line.starts_with("uses: crumbkit/rust-standards/.github/workflows/rust-lane.yml@")
        }),
        "the `lane` job calls the shared lane"
    );
}

/// The shared lane's `debug profile` and `rebuild` steps check BASE-59 and
/// BASE-60, so the lane runs the commit of the Rust standards that the index
/// is written at, the index lists both rules, and the map's `lane-commit`
/// decision names the same commit.
#[test]
fn the_lane_runs_the_rust_standards_commit_that_the_index_and_the_lane_commit_decision_name() {
    let prefix = "uses: crumbkit/rust-standards/.github/workflows/rust-lane.yml@";
    let lines = job_lines("lane");
    let lane_commit = lines
        .iter()
        .find_map(|line| line.strip_prefix(prefix))
        .expect("the `lane` job calls the shared lane");
    let text = std::fs::read_to_string(root().join("standards/rust-standards.toml")).unwrap();
    let index: toml::Table = toml::from_str(&text).unwrap();
    assert_eq!(index["commit"].as_str(), Some(lane_commit));
    for rule in ["BASE-59", "BASE-60"] {
        assert!(index["rules"].get(rule).is_some(), "the index lists {rule}");
    }
    let text = std::fs::read_to_string(root().join("rust-standards.toml")).unwrap();
    let map: toml::Table = toml::from_str(&text).unwrap();
    let decision = map["decision"]
        .as_array()
        .unwrap()
        .iter()
        .find(|decision| decision["id"].as_str() == Some("lane-commit"))
        .expect("rust-standards.toml has a `lane-commit` decision");
    let requirement = decision["requirement"].as_str().unwrap();
    assert!(
        requirement.contains(&format!("commit {lane_commit},")),
        "the `lane-commit` decision names {lane_commit}: {requirement}"
    );
}

/// Asserts that `lines`, a job of ci.yml, runs `run` in a step that can
/// neither fail without failing the job nor be skipped.
fn assert_step_decides_the_job(lines: &[String], rule: &str, run: &str) {
    assert!(
        !lines.iter().any(|line| line
            .trim_start_matches("- ")
            .starts_with("continue-on-error:")),
        "{rule}: a step may fail without failing the job: {lines:#?}"
    );
    let steps: Vec<&[String]> = lines
        .chunk_by(|_, next| !next.starts_with("- "))
        .filter(|step| step.iter().any(|line| line.trim_start_matches("- ") == run))
        .collect();
    let [step] = steps.as_slice() else {
        panic!("{rule}: not one step with `{run}` in {lines:#?}");
    };
    assert!(
        !step
            .iter()
            .any(|line| line.trim_start_matches("- ").starts_with("if:")),
        "{rule}: the step may be skipped: {step:#?}"
    );
}

#[test]
fn the_ui_job_runs_the_check_of_each_of_its_rules() {
    let lines = job_lines("ui");
    for (rule, run) in UI_RULES {
        assert_step_decides_the_job(&lines, rule, run);
    }
}

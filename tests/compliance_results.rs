//! scripts/compliance-results.sh, which turns the `lane` job's result into
//! the trew/results/v1 document that CI's `compliance` job reports with.
//! Each crumbkit rule that the lane's Clippy and tests check takes the
//! job's result, and the script refuses a command line it cannot judge.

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

/// The crumbkit rules that the `lane` job checks, in the order the script
/// prints them.
const LANE_RULES: [&str; 6] = [
    "crumbkit/KIT-2",
    "crumbkit/KIT-4",
    "crumbkit/KIT-5",
    "crumbkit/KIT-6",
    "crumbkit/KIT-7",
    "crumbkit/KIT-PROC-1",
];

/// The repository's root.
fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).to_path_buf()
}

/// Runs the script with `args`. `result_lane` is set in its environment,
/// which the script ignores, so only the arguments give a lane's result.
fn script(args: &[&str]) -> Output {
    Command::new("sh")
        .arg(root().join("scripts/compliance-results.sh"))
        .args(args)
        .env("result_lane", "success")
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

/// Returns the ids of the rules the document judges, in order.
fn ids(document: &Value) -> Vec<&str> {
    document["rules"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| entry["id"].as_str().unwrap())
        .collect()
}

#[test]
fn each_result_of_the_lane_job_judges_every_rule_it_checks() {
    for (result, expected, code) in [
        ("success", "pass", None),
        ("failure", "fail", None),
        ("cancelled", "not_run", Some("trew::lanes::cancelled")),
        ("skipped", "not_run", Some("trew::lanes::skipped")),
    ] {
        let document = document_of(&[&format!("lane={result}")]);
        assert_eq!(document["schema"], "trew/results/v1", "{document}");
        assert_eq!(ids(&document), LANE_RULES, "{document}");
        for entry in document["rules"].as_array().unwrap() {
            assert_eq!(entry["result"], expected, "{result}: {entry}");
            match code {
                Some(code) => {
                    assert_eq!(entry["code"], code, "{result}: {entry}");
                    assert!(entry["message"].is_string(), "{result}: {entry}");
                }
                None => assert!(entry.get("code").is_none(), "{result}: {entry}"),
            }
            if result == "failure" {
                assert!(entry["output"].is_string(), "{entry}");
            }
        }
    }
}

#[test]
fn the_script_refuses_a_missing_lane_and_admits_its_twin_that_names_it() {
    assert_refused(&[]);
    document_of(&["lane=success"]);
}

#[test]
fn the_script_refuses_a_repeated_lane_and_admits_each_lane_once() {
    assert_refused(&["lane=success", "lane=success"]);
    document_of(&["lane=success"]);
}

#[test]
fn the_script_refuses_an_unknown_lane_and_admits_a_known_one() {
    assert_refused(&["contract=success"]);
    assert_refused(&["lane=success", "contract=success"]);
    document_of(&["lane=success"]);
}

#[test]
fn the_script_refuses_an_unknown_result_and_admits_a_known_one() {
    assert_refused(&["lane=passed"]);
    assert_refused(&["lane="]);
    assert_refused(&["lane"]);
    document_of(&["lane=failure"]);
}

/// Returns the crumbkit rules that crumbkit-standards.toml binds.
fn bound_rules() -> Vec<String> {
    let text = std::fs::read_to_string(root().join("crumbkit-standards.toml")).unwrap();
    let map: toml::Table = toml::from_str(&text).unwrap();
    let mut rules: Vec<String> = map["binding"]
        .as_array()
        .unwrap()
        .iter()
        .map(|binding| format!("crumbkit/{}", binding["rule"].as_str().unwrap()))
        .collect();
    rules.sort();
    rules
}

/// Returns the rules that a `[[review]]` of standards.toml judges.
fn reviewed_rules() -> Vec<String> {
    let text = std::fs::read_to_string(root().join("standards.toml")).unwrap();
    let standards: toml::Table = toml::from_str(&text).unwrap();
    standards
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
    let document = document_of(&["lane=success"]);
    let judged: Vec<String> = ids(&document).into_iter().map(str::to_owned).collect();
    let reviewed = reviewed_rules();
    for rule in &reviewed {
        assert!(
            !judged.contains(rule),
            "{rule} takes both a review and the lane job's result"
        );
    }
    let mut covered: Vec<String> = judged.into_iter().chain(reviewed).collect();
    covered.sort();
    assert_eq!(covered, bound_rules());
}

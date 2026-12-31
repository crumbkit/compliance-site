//! Unit tests of the suite run reader.

use serde_json::{Value, json};

use super::{Finished, Outcome, SuiteRun, UnknownRunField};

/// A run whose outcome is `outcome` and whose `finished` is `finished`.
fn run_json(outcome: &Value, finished: &Value) -> Value {
    json!({
        "id": "/suites/s/runs/1",
        "finished": finished,
        "commit": null,
        "outcome": outcome,
        "failed": [],
        "commits_since": null,
        "commits_since_code": null,
    })
}

/// Reads a run of `outcome` and `finished`.
fn run(outcome: &Value, finished: &Value) -> Result<SuiteRun, serde_json::Error> {
    serde_json::from_value(run_json(outcome, finished))
}

#[test]
fn each_known_outcome_reads_as_its_variant_and_any_other_text_as_unknown() {
    let at = json!("2026-12-04T11:03:20Z");
    for (text, outcome) in [
        ("pass", Outcome::Pass),
        ("fail", Outcome::Fail),
        ("error", Outcome::Unknown("error".to_owned())),
        ("Pass", Outcome::Unknown("Pass".to_owned())),
    ] {
        assert_eq!(run(&json!(text), &at).unwrap().outcome, outcome, "{text}");
    }
}

#[test]
fn an_outcome_that_is_not_text_fails_the_run() {
    assert!(run(&json!(1), &json!("2026-12-04T11:03:20Z")).is_err());
}

#[test]
fn a_finished_time_reads_as_a_timestamp_and_other_text_as_unreadable() {
    let read = run(&json!("pass"), &json!("2026-12-04T11:03:20Z")).unwrap();
    let at = read.finished.as_ref().and_then(Finished::at).unwrap();
    assert_eq!(at.as_second(), 1_796_382_200);
    let unreadable = run(&json!("pass"), &json!("yesterday")).unwrap();
    assert_eq!(
        unreadable.finished,
        Some(Finished::Unreadable("yesterday".to_owned()))
    );
    assert_eq!(run(&json!("pass"), &Value::Null).unwrap().finished, None);
}

#[test]
fn a_finished_time_that_is_not_text_fails_the_run() {
    assert!(run(&json!("pass"), &json!(1_796_382_200)).is_err());
}

#[test]
fn a_run_writes_its_outcome_and_finished_time_back_as_the_report_gave_them() {
    for (outcome, finished) in [
        (json!("pass"), json!("2026-12-04T11:03:20.500Z")),
        (json!("later"), json!("yesterday")),
        (json!("fail"), Value::Null),
    ] {
        let given = run_json(&outcome, &finished);
        let read: SuiteRun = serde_json::from_value(given.clone()).unwrap();
        assert_eq!(serde_json::to_value(&read).unwrap(), given);
    }
}

#[test]
fn a_run_names_each_value_the_build_does_not_know() {
    let known = run(&json!("pass"), &json!("2026-12-04T11:03:20Z")).unwrap();
    assert!(known.unknown_values().is_empty());
    let unknown = run(&json!("later"), &json!("yesterday")).unwrap();
    assert_eq!(
        unknown.unknown_values(),
        [
            (UnknownRunField::Outcome, "\"later\"".to_owned()),
            (UnknownRunField::Finished, "\"yesterday\"".to_owned()),
        ]
    );
}

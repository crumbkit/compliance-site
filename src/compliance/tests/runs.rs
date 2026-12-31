//! Unit tests of a suite's newest run as the build reads it: its outcome
//! and its finished time are read once, a value the build does not know
//! gives a `value_unknown` warning, and the cell copies the run as the
//! report gave it.

use serde_json::{Value, json};

use super::{APP, app_alone, cell, row, value};
use crate::compliance::document::{ComplianceDocument, VALUE_UNKNOWN};
use crate::compliance::state::CellState;

/// The suite of owner/app, whose newest run passed.
const APP_SUITE: &str = "/suites/app-rust-standard";

/// The document of owner/app's report with its suite run's `field` set to
/// `to`.
fn app_with_run(field: &str, to: Value) -> ComplianceDocument {
    let mut app = value(APP);
    app["suites"][0]["run"][field] = to;
    app_alone(&app, 0)
}

/// The `value_unknown` warnings of `document`.
fn unknown(document: &ComplianceDocument) -> Vec<&crate::compliance::document::BuildWarning> {
    document
        .warnings
        .iter()
        .filter(|warning| warning.code == VALUE_UNKNOWN)
        .collect()
}

/// Checks that `document` has one `value_unknown` warning, which names the
/// app's suite and owner/app and holds each of `words`.
fn assert_one_warning(document: &ComplianceDocument, words: &[&str]) {
    let warnings = unknown(document);
    let [warning] = warnings.as_slice() else {
        panic!("one value_unknown warning: {:?}", document.warnings)
    };
    assert_eq!(warning.rule.as_deref(), Some(APP_SUITE));
    assert_eq!(warning.field, None);
    assert_eq!(warning.reports, ["owner/app"]);
    for word in words {
        assert!(warning.message.contains(word), "{}", warning.message);
    }
}

#[test]
fn a_passing_suite_whose_finished_time_cannot_be_read_reads_not_readable_and_warns() {
    let document = app_with_run("finished", json!("yesterday"));
    let suite = cell(row(&document, APP_SUITE, None), "owner/app");
    assert_eq!(suite.state, CellState::NotReadable);
    assert_eq!(suite.age_s, None);
    assert_one_warning(&document, &["run.finished", "\"yesterday\""]);
}

#[test]
fn a_suite_whose_outcome_the_build_does_not_know_reads_not_readable_and_warns() {
    let document = app_with_run("outcome", json!("passed"));
    let suite = cell(row(&document, APP_SUITE, None), "owner/app");
    assert_eq!(suite.state, CellState::NotReadable);
    assert_one_warning(&document, &["run.outcome", "\"passed\""]);
}

#[test]
fn a_passing_suite_whose_run_records_no_time_reads_not_readable_with_no_warning() {
    let document = app_with_run("finished", Value::Null);
    let suite = cell(row(&document, APP_SUITE, None), "owner/app");
    assert_eq!(suite.state, CellState::NotReadable);
    assert!(unknown(&document).is_empty(), "{:?}", document.warnings);
}

#[test]
fn a_known_outcome_and_a_readable_time_give_no_warning() {
    let document = app_alone(&value(APP), 0);
    let suite = cell(row(&document, APP_SUITE, None), "owner/app");
    assert_eq!(suite.state, CellState::Current);
    assert!(unknown(&document).is_empty(), "{:?}", document.warnings);
}

#[test]
fn the_cell_copies_the_outcome_and_the_finished_time_as_the_report_gave_them() {
    for (field, given) in [
        ("outcome", "passed"),
        ("outcome", "fail"),
        ("finished", "yesterday"),
        ("finished", "2026-12-04T11:03:20.500Z"),
    ] {
        let document = app_with_run(field, json!(given));
        let suite = cell(row(&document, APP_SUITE, None), "owner/app");
        let run = serde_json::to_value(&suite.run).unwrap();
        assert_eq!(run[field], json!(given), "{field}");
    }
}

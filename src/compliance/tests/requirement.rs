//! Unit tests of a row's requirement when its reports disagree: the row
//! keeps a text that its reports share and holds none when they differ. A
//! report that read another commit of the imposed set does not count while
//! another report holds the rule, and neither does a superseded one.

use serde_json::{Value, json};

use super::super::report::{RuleResult, RuleSource};
use super::super::state::CellState;
use super::{
    API, APP, CI, Inputs, Read, Row, at_hours, built, built_from, cell, fetched, missing, read,
    row, run, value, with_record,
};

/// The rule whose text the tests change.
const RULE: &str = "/rules/rust/docs";

/// Returns the report `text` with `requirement` as the text of [`RULE`] and
/// a purpose beside it.
fn saying(text: &str, requirement: &str) -> Value {
    let mut report = value(text);
    let rule = rule_of(&mut report);
    rule["requirement"] = json!(requirement);
    rule["purpose"] = json!(format!("Why: {requirement}"));
    report
}

/// The entry of [`RULE`] in `report`.
fn rule_of(report: &mut Value) -> &mut Value {
    report["rules"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|rule| rule["id"] == RULE)
        .unwrap()
}

/// Returns `report` as one that read the rules commit `digit` repeated.
fn on(mut report: Value, digit: &str) -> Value {
    report["board"]["rules_commit"] = json!(digit.repeat(40));
    report
}

/// The requirement and the purpose of `row`.
fn texts(row: &Row) -> (Option<&str>, Option<&str>) {
    (row.requirement.as_deref(), row.purpose.as_deref())
}

/// The inputs an hour after the fixtures, with the rules commit `digit`
/// repeated.
fn with_commit(digit: &str) -> Inputs {
    Inputs {
        rules_commit: crate::commit::Commit::new(&digit.repeat(40)),
        ..at_hours(1)
    }
}

#[test]
fn two_reports_with_different_texts_leave_the_row_none_and_two_with_one_text_keep_it() {
    let of = |api: &str| {
        built(
            [
                read(&saying(APP, "src/a.rs holds the docs.")),
                read(&saying(API, api)),
                missing(),
                missing(),
            ],
            &at_hours(1),
        )
    };
    let document = of("src/b.rs holds the docs.");
    let differing = row(&document, RULE, Some(RuleSource::Imposed));
    assert_eq!(texts(differing), (None, None));
    assert!(
        document.warnings.is_empty(),
        "the reports' own words are no fault: {:?}",
        document.warnings
    );
    let document = of("src/a.rs holds the docs.");
    assert_eq!(
        texts(row(&document, RULE, Some(RuleSource::Imposed))),
        (
            Some("src/a.rs holds the docs."),
            Some("Why: src/a.rs holds the docs.")
        )
    );
}

#[test]
fn a_rule_that_one_report_holds_keeps_that_reports_text() {
    let mut api = value(API);
    api["rules"]
        .as_array_mut()
        .unwrap()
        .retain(|rule| rule["id"] != RULE);
    let document = built(
        [
            read(&saying(APP, "Only the app says this.")),
            read(&api),
            missing(),
            missing(),
        ],
        &at_hours(1),
    );
    let only = row(&document, RULE, Some(RuleSource::Imposed));
    assert_eq!(only.requirement.as_deref(), Some("Only the app says this."));
    assert_eq!(cell(only, "owner/api").state, CellState::Absent);
}

#[test]
fn a_report_on_another_commit_does_not_count_and_its_twin_on_the_commit_does() {
    let of = |commit: &str| {
        built(
            [
                read(&on(saying(APP, "The old text."), commit)),
                read(&on(saying(API, "The current text."), "2")),
                missing(),
                missing(),
            ],
            &with_commit("2"),
        )
    };
    let behind = of("1");
    assert_eq!(
        row(&behind, RULE, Some(RuleSource::Imposed))
            .requirement
            .as_deref(),
        Some("The current text.")
    );
    let current = of("2");
    assert_eq!(
        texts(row(&current, RULE, Some(RuleSource::Imposed))),
        (None, None)
    );
}

#[test]
fn a_report_that_names_no_commit_counts_ahead_of_one_on_another_commit() {
    let mut unnamed = saying(API, "The unnamed commit's text.");
    unnamed["board"]["rules_commit"] = Value::Null;
    let behind = on(saying(APP, "The old text."), "1");
    let mut ci = on(value(CI), "2");
    ci["rules"]
        .as_array_mut()
        .unwrap()
        .retain(|rule| rule["id"] != RULE);
    let document = built(
        [read(&behind), read(&unnamed), read(&ci), missing()],
        &with_commit("2"),
    );
    assert_eq!(
        row(&document, RULE, Some(RuleSource::Imposed))
            .requirement
            .as_deref(),
        Some("The unnamed commit's text.")
    );
}

#[test]
fn a_rule_that_only_reports_on_other_commits_hold_is_named_by_the_text_they_share() {
    let of = |api: &str| {
        built(
            [
                read(&on(saying(APP, "One text."), "1")),
                read(&on(saying(API, api), "1")),
                missing(),
                missing(),
            ],
            &with_commit("2"),
        )
    };
    assert_eq!(
        texts(row(&of("Another text."), RULE, Some(RuleSource::Imposed))),
        (None, None)
    );
    assert_eq!(
        row(&of("One text."), RULE, Some(RuleSource::Imposed))
            .requirement
            .as_deref(),
        Some("One text.")
    );
}

#[test]
fn a_superseded_report_does_not_change_the_text_of_the_reports_the_page_draws() {
    let newest = run("owner/api", 12, 12, &"c".repeat(40), false);
    let reported = run("owner/api", 11, 11, &"b".repeat(40), true);
    let old = with_record(
        read(&saying(API, "The superseded text.")),
        fetched("owner/api", Some(newest), Some(reported), None),
    );
    let document = built_from(
        [
            Read::from(read(&saying(APP, "The drawn text."))),
            old,
            Read::from(missing()),
            Read::from(missing()),
        ],
        &at_hours(1),
    );
    assert_eq!(
        row(&document, RULE, Some(RuleSource::Imposed))
            .requirement
            .as_deref(),
        Some("The drawn text.")
    );
}

#[test]
fn a_written_rule_with_no_recorded_result_or_an_old_review_reads_stale_and_a_recorded_one_current()
{
    for (result, found, state) in [
        ("no_run", RuleResult::NoRun, CellState::Stale),
        ("stale", RuleResult::Stale, CellState::Stale),
        ("within", RuleResult::Within, CellState::Current),
    ] {
        let mut app = value(APP);
        rule_of(&mut app)["result"] = json!(result);
        let document = built([read(&app), missing(), missing(), missing()], &at_hours(1));
        let cell = cell(row(&document, RULE, Some(RuleSource::Imposed)), "owner/app");
        assert_eq!((cell.result, cell.state), (Some(found), state));
    }
}

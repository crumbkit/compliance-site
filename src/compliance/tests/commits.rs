//! Unit tests of the commits a report names: `board.rules_commit` and
//! `repository.commit` are full commit ids or null, as Board's v3 schema
//! says, and any other text makes the report invalid at that field. A
//! refused report takes no part in choosing the imposed set's commit.

use serde_json::{Value, json};

use super::{API, APP, at_hours, built, missing, read, value};
use crate::compliance::ComplianceDocument;
use crate::compliance::document::{CommitFrom, INVALID_REPORT, ReportState, RepositoryColumn};

/// The rules commit both fixture reports read.
fn fixture_commit() -> String {
    value(APP)["board"]["rules_commit"]
        .as_str()
        .unwrap()
        .to_owned()
}

/// The document of `app` and `api` as owner/app's and owner/api's reports,
/// with no report for owner/ci and owner/gone, built three hours after the
/// fixtures.
fn of_two(app: &Value, api: &Value) -> ComplianceDocument {
    built([read(app), read(api), missing(), missing()], &at_hours(3))
}

/// `text` as a report made two hours after the fixtures.
fn later(text: &str) -> Value {
    let mut report = value(text);
    let generated: jiff::Timestamp = report["generated"].as_str().unwrap().parse().unwrap();
    let moved = generated
        .checked_add(jiff::SignedDuration::from_hours(2))
        .unwrap();
    report["generated"] = json!(format!("{moved:.0}"));
    report
}

/// Asserts that `column` draws an invalid report at `field`, whose message
/// says what a commit is.
fn assert_invalid_at(column: &RepositoryColumn, field: &str) {
    assert_eq!(column.report, ReportState::InvalidReport);
    assert_eq!(column.code.as_deref(), Some(INVALID_REPORT));
    assert_eq!(column.field.as_deref(), Some(field));
    let message = column.message.as_deref().unwrap_or_default();
    assert!(
        message.contains("40 or 64 lowercase hexadecimal digits"),
        "{message}"
    );
    assert_eq!(column.rules_commit, None);
    assert_eq!(column.drift, None);
}

#[test]
fn a_rules_commit_in_uppercase_makes_the_report_invalid_at_its_field() {
    let mut app = value(APP);
    app["board"]["rules_commit"] = json!(fixture_commit().to_ascii_uppercase());
    let document = of_two(&app, &value(API));
    assert_invalid_at(&document.repositories[0], "board.rules_commit");
    assert_eq!(document.imposed.commit, Some(fixture_commit()));
    let api = document.repositories[1].drift.as_ref().unwrap();
    assert_eq!(api.behind, Some(false), "the readable report is not behind");
}

#[test]
fn a_malformed_rules_commit_in_the_newest_report_is_refused_and_does_not_name_the_imposed_commit()
{
    let mut api = later(API);
    api["board"]["rules_commit"] = json!("not-a-commit");
    let document = of_two(&value(APP), &api);
    assert_invalid_at(&document.repositories[1], "board.rules_commit");
    assert_eq!(document.imposed.commit, Some(fixture_commit()));
    assert_eq!(document.imposed.commit_from, Some(CommitFrom::NewestReport));
    let app = document.repositories[0].drift.as_ref().unwrap();
    assert_eq!(app.behind, Some(false));
}

#[test]
fn a_short_repository_commit_makes_the_report_invalid_at_its_field() {
    let mut app = value(APP);
    app["repository"]["commit"] = json!("abc1234");
    let document = of_two(&app, &value(API));
    assert_invalid_at(&document.repositories[0], "repository.commit");
    assert_eq!(document.repositories[0].commit, None);
    assert_eq!(document.repositories[1].report, ReportState::Current);
}

#[test]
fn a_sha256_rules_commit_reads_and_names_the_imposed_commit() {
    let sha256 = "0123456789abcdef".repeat(4);
    let mut api = later(API);
    api["board"]["rules_commit"] = json!(sha256);
    api["repository"]["commit"] = json!(sha256);
    let document = of_two(&value(APP), &api);
    let column = &document.repositories[1];
    assert_eq!(column.report, ReportState::Current);
    assert_eq!(column.rules_commit.as_deref(), Some(sha256.as_str()));
    assert_eq!(column.commit.as_deref(), Some(sha256.as_str()));
    assert_eq!(document.imposed.commit, Some(sha256));
}

#[test]
fn a_null_repository_commit_still_reads() {
    let mut app = value(APP);
    app["repository"]["commit"] = Value::Null;
    let document = of_two(&app, &value(API));
    assert_eq!(document.repositories[0].report, ReportState::Current);
    assert_eq!(document.repositories[0].commit, None);
}

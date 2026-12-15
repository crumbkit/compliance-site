//! Unit tests of trew's `trew/compliance-report/v1` report: its opted out,
//! not applicable and not reported rules, their states, order and counts,
//! the rule that decides which of them the matrix draws, and a
//! `rules/report/v3` report beside it, which reads as it did.

use serde_json::{Value, json};

use super::{API, APP, CI, at_days, at_hours, built, cell, fixtures, missing, read, row, value};
use crate::compliance::GroupState;
use crate::compliance::document::{ComplianceDocument, Section};
use crate::compliance::report::{DeclaredBy, RuleResult, RuleSource};
use crate::compliance::state::{self, CellState};

/// trew's report type.
const TREW: &str = "trew/compliance-report/v1";

/// A written rule of `report` with `id`, `result` and the declaration fields
/// trew writes, in the groups of /rules/rust/docs.
fn rule(id: &str, result: &str, reason: Option<&str>, link: Option<&str>, by: Value) -> Value {
    let report = value(APP);
    let mut rule = report["rules"]
        .as_array()
        .unwrap()
        .iter()
        .find(|rule| rule["id"] == "/rules/rust/docs")
        .unwrap()
        .clone();
    rule["id"] = json!(id);
    rule["result"] = json!(result);
    rule["requirement"] = Value::Null;
    rule["reason"] = json!(reason);
    rule["link"] = json!(link);
    rule["declared_by"] = by;
    rule
}

/// `text` as trew's report, with `rules` added and every group given the
/// three new counts.
fn trew(text: &str, rules: Vec<Value>) -> Value {
    let mut report = value(text);
    report["$type"] = json!(TREW);
    report["board"]["version"] = json!("trew 0.5.0");
    for rule in report["rules"].as_array_mut().unwrap() {
        rule["reason"] = Value::Null;
        rule["link"] = Value::Null;
        rule["declared_by"] = Value::Null;
    }
    for group in report["groups"].as_array_mut().unwrap() {
        for count in ["not_reported", "opted_out", "not_applicable"] {
            group["counts"][count] = json!(0);
        }
    }
    report["rules"].as_array_mut().unwrap().extend(rules);
    report
}

/// The opt-out of /rules/rust/durable, with a link.
fn opted_out() -> Value {
    rule(
        "/rules/rust/durable",
        "opted_out",
        Some("The history is an append-only file."),
        Some("https://github.com/owner/app/issues/12"),
        json!("standards.toml"),
    )
}

/// The rule /rules/rust/service, not applicable by the map's profiles.
fn by_profile(result: &str) -> Value {
    let reason = (result == "not_applicable").then_some("The map adopts no service profile.");
    let by = if result == "not_applicable" {
        json!("profile")
    } else {
        Value::Null
    };
    rule("/rules/rust/service", result, reason, None, by)
}

/// The document of `app` and `api` as owner/app's and owner/api's reports,
/// an hour after they were made.
fn two(app: &Value, api: &Value) -> ComplianceDocument {
    built([read(app), read(api), missing(), missing()], &at_hours(1))
}

/// The state of the imposed rule `id` in `repository`.
fn state_of(document: &ComplianceDocument, id: &str, repository: &str) -> CellState {
    cell(row(document, id, Some(RuleSource::Imposed)), repository).state
}

/// Whether `document` has a row for the imposed rule `id`.
fn has_row(document: &ComplianceDocument, id: &str) -> bool {
    document.rows.iter().any(|row| row.id == id)
}

#[test]
fn each_declared_result_maps_to_its_own_state() {
    for (result, expected) in [
        (RuleResult::NotReported, CellState::NotReported),
        (RuleResult::OptedOut, CellState::OptedOut),
        (RuleResult::NotApplicable, CellState::NotApplicable),
    ] {
        assert_eq!(state::of_result(result), expected, "{result:?}");
    }
}

#[test]
fn not_reported_ranks_after_stale_and_the_declared_states_after_written() {
    assert_eq!(
        CellState::WORST_FIRST,
        [
            CellState::Failing,
            CellState::Stale,
            CellState::NotReported,
            CellState::NotReadable,
            CellState::Current,
            CellState::Written,
            CellState::OptedOut,
            CellState::NotApplicable,
            CellState::Absent,
        ]
    );
    let words: Vec<&str> = CellState::WORST_FIRST.iter().map(|s| s.word()).collect();
    assert_eq!(
        words,
        [
            "failing",
            "stale",
            "not_reported",
            "not_readable",
            "current",
            "written",
            "opted_out",
            "not_applicable",
            "absent"
        ]
    );
}

#[test]
fn trews_report_reads_and_its_column_names_its_type() {
    let app = trew(APP, vec![opted_out()]);
    let document = two(&app, &value(API));
    let column = &document.repositories[0];
    assert_eq!(column.report_type.as_deref(), Some(TREW));
    assert_eq!(
        document.repositories[1].report_type.as_deref(),
        Some("rules/report/v3")
    );
    assert_eq!(document.repositories[2].report_type, None);
}

#[test]
fn an_opted_out_cell_carries_its_reason_link_and_declaration() {
    let document = two(&trew(APP, vec![opted_out()]), &value(API));
    let opted = row(&document, "/rules/rust/durable", Some(RuleSource::Imposed));
    assert_eq!(opted.section, Section::Written);
    let app = cell(opted, "owner/app");
    assert_eq!(app.state, CellState::OptedOut);
    assert_eq!(app.result, Some(RuleResult::OptedOut));
    assert_eq!(
        app.reason.as_deref(),
        Some("The history is an append-only file.")
    );
    assert_eq!(
        app.link.as_deref(),
        Some("https://github.com/owner/app/issues/12")
    );
    assert_eq!(app.declared_by, Some(DeclaredBy::StandardsToml));
    assert_eq!(cell(opted, "owner/api").state, CellState::Absent);
    let json = serde_json::to_value(app).unwrap();
    assert_eq!(json["declared_by"], "standards.toml");
    assert_eq!(json["state"], "opted_out");
}

#[test]
fn a_cell_of_a_v3_report_has_no_reason_link_or_declaration() {
    let document = fixtures();
    let docs = cell(
        row(&document, "/rules/rust/docs", Some(RuleSource::Imposed)),
        "owner/app",
    );
    let json = serde_json::to_value(docs).unwrap();
    assert_eq!(json["reason"], Value::Null);
    assert_eq!(json["link"], Value::Null);
    assert_eq!(json["declared_by"], Value::Null);
}

#[test]
fn the_counts_hold_each_new_state_and_leave_the_old_ones_alone() {
    let before = two(&value(APP), &value(API));
    let app = trew(
        APP,
        vec![
            opted_out(),
            rule(
                "/rules/rust/cli",
                "not_applicable",
                Some("No command-line program."),
                None,
                json!("standards.toml"),
            ),
        ],
    );
    let api = trew(
        API,
        vec![
            rule(
                "/rules/rust/durable",
                "not_reported",
                None,
                None,
                Value::Null,
            ),
            rule("/rules/rust/cli", "within", None, None, Value::Null),
        ],
    );
    let document = two(&app, &api);
    assert_eq!(document.counts.opted_out, 1);
    assert_eq!(document.counts.not_applicable, 1);
    assert_eq!(document.counts.not_reported, 1);
    assert_eq!(document.counts.failing, before.counts.failing);
    assert_eq!(document.counts.stale, before.counts.stale);
    assert_eq!(document.repositories[0].counts.opted_out, 1);
    assert_eq!(document.repositories[1].counts.not_reported, 1);
    let json = serde_json::to_value(document.counts).unwrap();
    assert_eq!(json["not_reported"], 1);
}

#[test]
fn a_rule_that_one_report_declares_draws_a_row_with_the_others_not_reported() {
    let app = trew(APP, vec![opted_out()]);
    let api = trew(
        API,
        vec![rule(
            "/rules/rust/durable",
            "not_reported",
            None,
            None,
            Value::Null,
        )],
    );
    let document = two(&app, &api);
    assert_eq!(
        state_of(&document, "/rules/rust/durable", "owner/api"),
        CellState::NotReported
    );
    assert!(document.repositories[1].not_reported.is_empty());
}

#[test]
fn a_rule_that_no_report_measures_binds_or_declares_draws_no_row_and_is_listed_uncounted() {
    let app = trew(
        APP,
        vec![
            rule(
                "/rules/rust/orphan",
                "not_reported",
                None,
                None,
                Value::Null,
            ),
            by_profile("not_applicable"),
        ],
    );
    let api = trew(
        API,
        vec![
            rule(
                "/rules/rust/orphan",
                "not_reported",
                None,
                None,
                Value::Null,
            ),
            by_profile("not_reported"),
        ],
    );
    let document = two(&app, &api);
    assert!(!has_row(&document, "/rules/rust/orphan"));
    assert!(!has_row(&document, "/rules/rust/service"));
    assert_eq!(document.counts.not_reported, 0);
    assert_eq!(document.counts.not_applicable, 0);
    assert_eq!(
        document.repositories[0].not_reported,
        ["/rules/rust/orphan"]
    );
    assert_eq!(
        document.repositories[1].not_reported,
        ["/rules/rust/orphan", "/rules/rust/service"]
    );
    assert_eq!(document.repositories[0].counts.not_reported, 0);
}

#[test]
fn a_rule_that_standards_toml_declares_not_applicable_draws_a_row() {
    let app = trew(
        APP,
        vec![rule(
            "/rules/rust/cli",
            "not_applicable",
            Some("No command-line program."),
            None,
            json!("standards.toml"),
        )],
    );
    let document = two(&app, &value(API));
    assert_eq!(
        state_of(&document, "/rules/rust/cli", "owner/app"),
        CellState::NotApplicable
    );
}

#[test]
fn a_report_older_than_the_window_keeps_its_declared_states() {
    let app = trew(
        APP,
        vec![
            opted_out(),
            rule(
                "/rules/rust/durable2",
                "not_reported",
                None,
                None,
                Value::Null,
            ),
        ],
    );
    let api = trew(
        API,
        vec![rule(
            "/rules/rust/durable2",
            "within",
            None,
            None,
            Value::Null,
        )],
    );
    let document = built([read(&app), read(&api), missing(), missing()], &at_days(9));
    assert_eq!(
        state_of(&document, "/rules/rust/durable", "owner/app"),
        CellState::OptedOut
    );
    assert_eq!(
        state_of(&document, "/rules/rust/durable2", "owner/app"),
        CellState::NotReported
    );
}

#[test]
fn a_v3_report_that_names_a_trew_result_reads_it_as_unknown() {
    let mut app = value(APP);
    let at = super::rule_at(&app, "/rules/rust/docs");
    app["rules"][at]["result"] = json!("opted_out");
    let report = read(&app).unwrap();
    assert_eq!(report.rules[at].result, RuleResult::Unknown);
    let document = two(&app, &value(API));
    assert_eq!(
        state_of(&document, "/rules/rust/docs", "owner/app"),
        CellState::NotReadable
    );
}

#[test]
fn a_v3_report_builds_the_same_cells_and_counts_as_before() {
    let document = fixtures();
    let json = serde_json::to_value(&document).unwrap();
    for column in json["repositories"].as_array().unwrap() {
        assert_eq!(column["not_reported"], json!([]));
    }
    assert_eq!(document.counts.not_reported, 0);
    assert_eq!(document.counts.opted_out, 0);
    assert_eq!(document.counts.not_applicable, 0);
    for row in &document.rows {
        for cell in &row.cells {
            assert!(
                !matches!(
                    cell.state,
                    CellState::NotReported | CellState::OptedOut | CellState::NotApplicable
                ),
                "{}",
                row.id
            );
        }
    }
}

#[test]
fn another_type_is_refused_naming_both_types_this_build_reads() {
    let mut app = value(APP);
    app["$type"] = json!("trew/compliance-report/v2");
    let Err(crate::compliance::report::Unread::Invalid { field, message }) = read(&app) else {
        panic!("read");
    };
    assert_eq!(field.as_deref(), Some("$type"));
    assert!(
        message.contains("compliance-site reads rules/report/v3 and trew/compliance-report/v1"),
        "{message}"
    );
}

#[test]
fn a_group_counts_trews_three_results_and_a_v3_group_counts_none() {
    let mut app = trew(APP, vec![opted_out()]);
    app["groups"][0]["counts"]["opted_out"] = json!(1);
    let document = two(&app, &value(API));
    let group = super::group(&document, "/rules/groups/rust");
    let counts = group.cells[0].counts.unwrap();
    assert_eq!(counts.opted_out, 1);
    let api = group.cells[1].counts.unwrap();
    assert_eq!(api.opted_out, 0);
    assert_eq!(api.not_reported, 0);
}

#[test]
fn a_not_reported_rule_leaves_its_groups_roll_up_as_its_other_members_make_it() {
    // owner/ci's rust group holds only current and written members; trew
    // keeps such a group passing beside a rule it does not report, and
    // counts the rule.
    let app = trew(APP, vec![opted_out()]);
    let ci = trew(
        CI,
        vec![rule(
            "/rules/rust/durable",
            "not_reported",
            None,
            None,
            Value::Null,
        )],
    );
    let document = built([read(&app), missing(), read(&ci), missing()], &at_hours(1));
    assert_eq!(
        state_of(&document, "/rules/rust/durable", "owner/ci"),
        CellState::NotReported
    );
    let rust = super::group(&document, "/rules/groups/rust");
    assert!(
        rust.members
            .iter()
            .any(|member| member == "/rules/rust/durable")
    );
    assert_eq!(rust.cells[2].repository, "owner/ci");
    assert_eq!(rust.cells[2].state, GroupState::Current);
}

/// The rule `id` with `result`, in the group /rules/groups/declared alone,
/// with the reason and declaration trew gives that result.
fn declared_only(id: &str, result: &str) -> Value {
    let (reason, by) = match result {
        "opted_out" => (
            Some("The history is an append-only file."),
            json!("standards.toml"),
        ),
        "not_applicable" => (Some("The map adopts no such profile."), json!("profile")),
        _ => (None, Value::Null),
    };
    let mut rule = rule(id, result, reason, None, by);
    rule["groups"] = json!(["/rules/groups/declared"]);
    rule
}

/// trew's report of owner/app with `rules`, and the group
/// /rules/groups/declared that counts them, as trew writes it.
fn with_declared_group(rules: Vec<Value>) -> Value {
    let mut report = trew(APP, rules.clone());
    let mut group = report["groups"][0].clone();
    for count in group["counts"].as_object_mut().unwrap().values_mut() {
        *count = json!(0);
    }
    for rule in &rules {
        let result = rule["result"].as_str().unwrap();
        group["counts"][result] = json!(group["counts"][result].as_u64().unwrap() + 1);
    }
    group["id"] = json!("/rules/groups/declared");
    group["title"] = json!("Declared");
    report["groups"].as_array_mut().unwrap().push(group);
    report
}

/// What the group /rules/groups/declared reads in each repository, as the
/// document spells it.
fn declared_group_words(document: &ComplianceDocument) -> Vec<(String, Value)> {
    super::group(document, "/rules/groups/declared")
        .cells
        .iter()
        .map(|cell| {
            let json = serde_json::to_value(cell).unwrap();
            (cell.repository.clone(), json["state"].clone())
        })
        .collect()
}

#[test]
fn a_group_whose_members_reach_a_repository_unmeasured_reads_not_reached_there() {
    // trew reads a group whose members are all not reported, opted out or
    // not applicable `not_reached`: the repository uses the standard, so
    // the group is neither current nor a dash. owner/api's report holds
    // /rules/rust/one as a written rule, so the row is drawn and the group
    // reads written there.
    let one = |result: &str| declared_only("/rules/rust/one", result);
    let cases: [(&str, Vec<Value>); 4] = [
        ("not reported", vec![one("not_reported")]),
        ("opted out", vec![one("opted_out")]),
        ("not applicable", vec![one("not_applicable")]),
        (
            "a mix",
            vec![
                one("not_reported"),
                declared_only("/rules/rust/two", "opted_out"),
                declared_only("/rules/rust/three", "not_applicable"),
            ],
        ),
    ];
    let read: Vec<(&str, Value, Value)> = cases
        .into_iter()
        .map(|(case, rules)| {
            let api = trew(API, vec![one("written")]);
            let words = declared_group_words(&two(&with_declared_group(rules), &api));
            (case, words[0].1.clone(), words[1].1.clone())
        })
        .collect();
    let expected: Vec<(&str, Value, Value)> =
        ["not reported", "opted out", "not applicable", "a mix"]
            .into_iter()
            .map(|case| (case, json!("not_reached"), json!("written")))
            .collect();
    assert_eq!(read, expected);
}

#[test]
fn a_group_whose_rules_no_report_measures_reads_not_reached_where_its_report_counts_them() {
    // A rule that every report calls not reported draws no row, so the
    // group has no member; its report's counts still say the repository
    // uses it. owner/api's report holds no such group.
    let document = two(
        &with_declared_group(vec![declared_only("/rules/rust/one", "not_reported")]),
        &value(API),
    );
    assert!(
        super::group(&document, "/rules/groups/declared")
            .members
            .is_empty()
    );
    assert_eq!(
        declared_group_words(&document)[..2],
        [
            ("owner/app".to_owned(), json!("not_reached")),
            ("owner/api".to_owned(), json!("absent")),
        ]
    );
}

#[test]
fn a_measured_member_decides_a_group_beside_unmeasured_ones() {
    // A written member beside an opted-out one keeps the group written, as
    // trew keeps such a group passing.
    let document = two(
        &with_declared_group(vec![
            declared_only("/rules/rust/one", "opted_out"),
            declared_only("/rules/rust/two", "written"),
        ]),
        &value(API),
    );
    assert_eq!(
        declared_group_words(&document)[0],
        ("owner/app".to_owned(), json!("written"))
    );
}

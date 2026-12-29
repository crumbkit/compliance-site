//! Unit tests of the pinned standards and the named rows in the document:
//! what a report says of its pins, how the last fetch's record joins them,
//! and that neither changes a state or a count.

use serde_json::{Value, json};

use super::super::config::Config;
use super::super::document::{self, BuildWarning, Inputs, NEWEST_UNKNOWN, RULE_UNKNOWN, Read};
use super::super::rollup::{LineMeasure, LineState};
use super::rollup::{CONFIG, PINS, RUST, clean, report};
use super::{at_days, at_hours, missing, read};
use crate::compliance::ComplianceDocument;
use crate::compliance::report::{Report, Unread};
use crate::compliance::state::CellState;

/// The roll-ups' config with `sources` in its `[standards] sources`.
fn naming(sources: &[&str]) -> Config {
    let text = CONFIG.replace("config/v2", "config/v3")
        + &format!("\n[standards]\nsources = {sources:?}\n");
    Config::parse(&text).unwrap()
}

/// The document over `reports` of the roll-ups' config, which names the
/// sources that these tests pin.
fn built(reports: [Result<Report, Unread>; 4], inputs: &Inputs) -> ComplianceDocument {
    let config = naming(&["acme/crumbs", "acme/rust-standards", "acme/a", "acme/b"]);
    document::build(&config, &reports.map(Read::from), inputs)
}

/// A clean report whose list `standards` is `pins`.
fn pinning(pins: Value) -> Value {
    let mut report = clean();
    report["standards"] = pins;
    report
}

/// One entry of a report's list `standards`.
fn pin(standard: &str, source: Value, version: Value, commit: Value) -> Value {
    json!({"standard": standard, "source": source, "version": version, "commit": commit})
}

/// The inputs an hour after the reports were made, with a record that holds
/// `sources`.
fn with_sources(sources: Value) -> Inputs {
    Inputs {
        standards: serde_json::from_value(json!({
            "schema": "compliance-site/standards/v1",
            "fetched_at": "2026-12-24T10:00:00Z",
            "sources": sources,
        }))
        .unwrap(),
        ..at_hours(1)
    }
}

/// `document` as JSON.
fn json_of(document: &ComplianceDocument) -> Value {
    serde_json::to_value(document).unwrap()
}

#[test]
fn a_report_without_the_list_and_one_with_an_empty_list_stay_apart() {
    let document = json_of(&built(
        [
            read(&clean()),
            read(&pinning(json!([]))),
            missing(),
            missing(),
        ],
        &at_hours(1),
    ));
    let standards = |index: usize| document["repositories"][index]["standards"].clone();
    assert_eq!(standards(0), Value::Null, "not in the report");
    assert_eq!(standards(1), json!([]), "adopts none");
    assert_eq!(standards(2), Value::Null, "no report");
    assert_eq!(document["standards"], json!([]));
    assert_eq!(document.get("warnings"), None);
}

#[test]
fn a_board_report_that_holds_the_list_reads_as_one_without_it() {
    let mut board = pinning(json!([pin(
        "rust-standards",
        Value::Null,
        Value::Null,
        Value::Null
    )]));
    board["$type"] = json!("rules/report/v3");
    assert_eq!(read(&board).unwrap().standards, None);
}

#[test]
fn a_pin_shows_its_newest_version_and_how_far_it_is_behind() {
    let app = pinning(json!([
        pin(
            "crumbs",
            json!("Acme/crumbs"),
            json!("0.6.12"),
            json!("1234567")
        ),
        pin(
            "rust-standards",
            json!("acme/rust-standards"),
            json!("draft"),
            json!("89abcde")
        ),
    ]));
    let document = json_of(&built(
        [read(&app), missing(), missing(), missing()],
        &with_sources(json!([
            {
                "source": "acme/crumbs",
                "newest": {"by": "release", "name": "0.6.19"},
                "pins": [{"version": "0.6.12", "commit": "1234567", "behind": 7}],
            },
            {
                "source": "acme/rust-standards",
                "newest": {"by": "commit", "name": "f".repeat(40)},
                "pins": [{"version": "draft", "commit": "89abcde", "behind": 0}],
            },
        ])),
    ));
    assert_eq!(
        document["repositories"][0]["standards"],
        json!([
            {"standard": "crumbs", "source": "Acme/crumbs", "version": "0.6.12", "commit": "1234567", "behind": 7},
            {"standard": "rust-standards", "source": "acme/rust-standards", "version": "draft", "commit": "89abcde", "behind": 0},
        ])
    );
    assert_eq!(
        document["standards"],
        json!([
            {"standard": "crumbs", "source": "Acme/crumbs", "newest": {"by": "release", "name": "0.6.19"}},
            {"standard": "rust-standards", "source": "acme/rust-standards", "newest": {"by": "commit", "name": "f".repeat(40)}},
        ])
    );
    assert_eq!(document.get("warnings"), None);
}

#[test]
fn two_differing_entries_of_one_standard_are_both_kept() {
    let source = json!("acme/rust-standards");
    let app = pinning(json!([
        pin(
            "rust-standards",
            source.clone(),
            json!("draft"),
            json!("89abcde")
        ),
        pin("rust-standards", source, json!("0.1.0"), json!("89abcde")),
    ]));
    let document = built([read(&app), missing(), missing(), missing()], &at_hours(1));
    let pins = document.repositories[0].standards.as_ref().unwrap();
    let versions: Vec<Option<&str>> = pins.iter().map(|pin| pin.version.as_deref()).collect();
    assert_eq!(versions, [Some("0.1.0"), Some("draft")]);
    assert_eq!(document.standards.len(), 1);
}

#[test]
fn a_pin_with_no_source_version_or_commit_shows_with_newest_unknown_and_no_warning() {
    let app = pinning(json!([
        pin("a", Value::Null, json!("0.1.0"), json!("89abcde")),
        pin("b", json!("acme/b"), json!("0.1.0"), Value::Null),
        pin("c", Value::Null, Value::Null, Value::Null),
    ]));
    let document = json_of(&built(
        [read(&app), missing(), missing(), missing()],
        &at_hours(1),
    ));
    assert_eq!(
        document["repositories"][0]["standards"],
        json!([
            {"standard": "a", "source": null, "version": "0.1.0", "commit": "89abcde", "behind": null},
            {"standard": "b", "source": "acme/b", "version": "0.1.0", "commit": null, "behind": null},
            {"standard": "c", "source": null, "version": null, "commit": null, "behind": null},
        ])
    );
    for standard in document["standards"].as_array().unwrap() {
        assert_eq!(standard["newest"], Value::Null, "{standard}");
    }
    assert_eq!(document.get("warnings"), None);
}

/// Two reports that pin two askable standards.
fn two_pinned() -> [Result<Report, Unread>; 4] {
    let app = pinning(json!([
        pin("a", json!("acme/a"), json!("0.1.0"), json!("89abcde")),
        pin("b", json!("acme/b"), json!("0.1.0"), json!("89abcde")),
    ]));
    let api = pinning(json!([pin(
        "a",
        json!("acme/a"),
        json!("0.2.0"),
        json!("1234567")
    )]));
    [read(&app), read(&api), read(&clean()), missing()]
}

/// The one warning of `document`.
fn only_warning(document: &ComplianceDocument) -> &BuildWarning {
    let [warning] = document.warnings.as_slice() else {
        panic!("{:?}", document.warnings);
    };
    warning
}

#[test]
fn a_missing_record_leaves_every_newest_unknown_with_one_warning() {
    let document = built(two_pinned(), &at_hours(1));
    assert!(document.standards.iter().all(|read| read.newest.is_none()));
    let warning = only_warning(&document);
    assert_eq!(warning.code, NEWEST_UNKNOWN);
    assert_eq!((&warning.rule, &warning.field), (&None, &None));
    assert_eq!(warning.reports, ["owner/app", "owner/api"]);
    assert_eq!(
        warning.message,
        "compliance-site does not know whether the pinned versions of acme/a, acme/b are the newest"
    );
}

#[test]
fn a_source_github_did_not_answer_and_a_comparison_that_failed_share_one_warning() {
    let document = built(
        two_pinned(),
        &with_sources(json!([
            {
                "source": "acme/a",
                "newest": {"by": "commit", "name": "f".repeat(40)},
                "pins": [
                    {"version": "0.1.0", "commit": "89abcde", "behind": null},
                    {"version": "0.2.0", "commit": "1234567", "behind": 3},
                ],
            },
            {
                "source": "acme/b",
                "newest": null,
                "pins": [{"version": "0.1.0", "commit": "89abcde", "behind": null}],
            },
        ])),
    );
    let warning = only_warning(&document);
    assert_eq!(warning.reports, ["owner/app"]);
    assert!(
        warning.message.contains("acme/a, acme/b"),
        "{}",
        warning.message
    );
    let behind = |index: usize| -> Vec<Option<u64>> {
        document.repositories[index]
            .standards
            .iter()
            .flatten()
            .map(|pin| pin.behind)
            .collect()
    };
    assert_eq!(behind(0), [None, None]);
    assert_eq!(behind(1), [Some(3)]);
}

#[test]
fn a_pin_whose_version_is_no_release_has_an_unknown_count_and_no_warning() {
    let app = pinning(json!([pin(
        "a",
        json!("acme/a"),
        json!("draft"),
        json!("89abcde")
    )]));
    let document = built(
        [read(&app), missing(), missing(), missing()],
        &with_sources(json!([{
            "source": "acme/a",
            "newest": {"by": "release", "name": "1.0.0"},
            "pins": [{"version": "draft", "commit": "89abcde", "behind": null}],
        }])),
    );
    assert_eq!(document.warnings, []);
    assert!(document.standards[0].newest.is_some());
    assert_eq!(
        document.repositories[0].standards.as_ref().unwrap()[0].behind,
        None
    );
}

/// A record that answers for `sources` with a release newer than the pins of
/// `two_pinned`.
fn answered(sources: &[&str]) -> Inputs {
    let entries: Vec<Value> = sources
        .iter()
        .map(|source| {
            json!({
                "source": source,
                "newest": {"by": "release", "name": "1.0.0"},
                "pins": [
                    {"version": "0.1.0", "commit": "89abcde", "behind": 2},
                    {"version": "0.2.0", "commit": "1234567", "behind": 1},
                ],
            })
        })
        .collect();
    with_sources(json!(entries))
}

#[test]
fn a_record_entry_whose_source_the_config_does_not_name_reads_as_a_missing_one() {
    let document = |sources: &[&str], inputs: &Inputs| {
        document::build(&naming(sources), &two_pinned().map(Read::from), inputs)
    };
    let both = answered(&["Acme/A", "acme/b"]);
    let unnamed = document(&["acme/b"], &both);
    assert_eq!(unnamed.standards[0].newest, None);
    assert!(unnamed.standards[1].newest.is_some());
    let behind: Vec<Vec<Option<u64>>> = unnamed.repositories[..2]
        .iter()
        .map(|column| {
            column
                .standards
                .iter()
                .flatten()
                .map(|pin| pin.behind)
                .collect()
        })
        .collect();
    assert_eq!(behind, [vec![None, Some(2)], vec![None]]);
    assert_eq!(
        json_of(&unnamed),
        json_of(&document(&["acme/b"], &answered(&["acme/b"]))),
        "the document does not say that the record holds the entry"
    );
    let named = document(&["ACME/a", "acme/b"], &both);
    assert!(named.standards[0].newest.is_some(), "in any case");
    assert_eq!(named.warnings, []);
}

#[test]
fn an_old_pin_changes_no_state_and_no_count() {
    let app = pinning(json!([pin(
        "a",
        json!("acme/a"),
        json!("0.1.0"),
        json!("89abcde")
    )]));
    let old = built(
        [read(&app), read(&clean()), read(&clean()), missing()],
        &with_sources(json!([{
            "source": "acme/a",
            "newest": {"by": "release", "name": "9.0.0"},
            "pins": [{"version": "0.1.0", "commit": "89abcde", "behind": 90}],
        }])),
    );
    let plain = built(
        [read(&clean()), read(&clean()), read(&clean()), missing()],
        &at_hours(1),
    );
    let mut old = json_of(&old);
    assert_eq!(old["repositories"][0]["standards"][0]["behind"], 90);
    old["repositories"][0]["standards"] = Value::Null;
    old["standards"] = json!([]);
    assert_eq!(old, json_of(&plain));
}

/// The path of the rule that no check of the reports is bound to.
const UNBOUND: &str = "/rules/rust/unbound";

/// The config of the roll-ups with a row of three rules, the last of which
/// no report but one holds, and a concern that counts the row.
fn with_row(third: &str) -> Config {
    let text = CONFIG.replace("config/v2", "config/v3")
        + &format!(
            "\n[[matrix.row]]\ntitle = \"Wire types\"\nrules = [\n  {{ path = \"/rules/rust/a\", sentence = \"A tool prints its schemas.\" }},\n  {{ path = \"{UNBOUND}\", sentence = \"A service generates its client.\" }},\n  {{ path = \"{third}\", sentence = \"One source makes them.\" }},\n]\n\n[[rollup.concern]]\nname = \"Wire types and schemas\"\nrow = \"Wire types\"\n"
        );
    Config::parse(&text).unwrap()
}

/// Four reports whose row reads stale, current, failing and absent.
fn row_reports() -> [Result<Report, Unread>; 4] {
    [
        vec![
            ("/rules/rust/a", "within", RUST),
            (UNBOUND, "not_reported", RUST),
        ],
        vec![
            ("/rules/rust/a", "within", RUST),
            (UNBOUND, "not_applicable", RUST),
        ],
        vec![
            ("/rules/rust/a", "over", RUST),
            (UNBOUND, "not_reported", RUST),
            ("/rules/pins/a", "within", PINS),
        ],
        vec![("/rules/pins/b", "within", PINS)],
    ]
    .map(|rules| {
        let mut report = report(&rules);
        // The profiles that the repository adopts leave the rule out, so no
        // declaration of its own draws a row for it.
        for rule in report["rules"].as_array_mut().unwrap() {
            if rule["result"] == "not_applicable" {
                rule["declared_by"] = json!("profile");
            }
        }
        read(&report)
    })
}

#[test]
fn an_unbound_rule_makes_its_row_and_the_concern_stale() {
    let document = document::build(
        &with_row("/rules/pins/a"),
        &row_reports().map(Read::from),
        &at_hours(1),
    );
    let [row] = document.named_rows.as_slice() else {
        panic!("{:?}", document.named_rows);
    };
    assert_eq!(row.title, "Wire types");
    assert_eq!(row.rules[1].id, UNBOUND);
    assert_eq!(row.rules[1].sentence, "A service generates its client.");
    assert_eq!(
        row.rules[1].states,
        [
            CellState::NotReported,
            CellState::NotApplicable,
            CellState::NotReported,
            CellState::Absent,
        ]
    );
    assert_eq!(
        row.states,
        [
            CellState::Stale,
            CellState::Current,
            CellState::Failing,
            CellState::Absent,
        ]
    );
    assert!(
        document.rows.iter().all(|row| row.id != UNBOUND),
        "no row draws a rule that no report binds"
    );
    let concerns = &document.rollups.as_ref().unwrap().concerns;
    let line = concerns.last().unwrap();
    assert_eq!(line.measure, LineMeasure::Row);
    assert_eq!(line.row.as_deref(), Some("Wire types"));
    assert_eq!(line.groups, [""; 0]);
    let states: Vec<LineState> = line.cells.iter().map(|cell| cell.state).collect();
    assert_eq!(
        states,
        [
            LineState::Stale,
            LineState::Compliant,
            LineState::Failing,
            LineState::NotCounted,
        ]
    );
    assert_eq!(document.warnings, []);
}

#[test]
fn a_row_reads_an_old_current_rule_as_stale_and_a_missing_report_as_not_readable() {
    let mut reports = row_reports();
    reports[3] = missing();
    let document = document::build(
        &with_row("/rules/pins/a"),
        &reports.map(Read::from),
        &at_days(30),
    );
    assert_eq!(
        document.named_rows[0].rules[0].states,
        [
            CellState::Stale,
            CellState::Stale,
            CellState::Failing,
            CellState::NotReadable,
        ]
    );
    let line = document.rollups.as_ref().unwrap().concerns.last().unwrap();
    assert_eq!(line.cells[3].state, LineState::Failing);
}

#[test]
fn a_rule_that_no_report_holds_gives_a_warning_once_every_report_is_read() {
    let warnings = |reports: [Result<Report, Unread>; 4]| {
        document::build(
            &with_row("/rules/rust/misspelt"),
            &reports.map(Read::from),
            &at_hours(1),
        )
        .warnings
    };
    let [warning] = &warnings(row_reports())[..] else {
        panic!("one warning");
    };
    assert_eq!(warning.code, RULE_UNKNOWN);
    assert_eq!(warning.rule.as_deref(), Some("/rules/rust/misspelt"));
    assert_eq!(warning.field, None);
    assert_eq!(warning.reports, [""; 0]);
    let mut reports = row_reports();
    reports[3] = missing();
    assert_eq!(warnings(reports), [], "the missing report may hold it");
}

#[test]
fn a_named_row_changes_no_row_and_no_count() {
    let document =
        |config: &Config| document::build(config, &row_reports().map(Read::from), &at_hours(1));
    let with = document(&with_row("/rules/pins/a"));
    let without = document(&Config::parse(CONFIG).unwrap());
    assert_eq!(with.rows, without.rows);
    assert_eq!(with.counts, without.counts);
    assert_eq!(with.repositories, without.repositories);
    let json = json_of(&without);
    assert_eq!(json.get("named_rows"), None, "a v2 config names no row");
    assert_eq!(json["rollups"]["concerns"][0].get("row"), None);
}

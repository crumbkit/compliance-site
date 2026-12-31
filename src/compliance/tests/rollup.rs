//! Unit tests of the summary's roll-ups: each state a line gives a
//! repository, the repositories a line does not count, and what a v1
//! document leaves out.

use serde_json::{Value, json};

use super::super::config::{Config, ProblemKind};
use super::super::document::{self, Inputs, Read};
use super::super::rollup::{self, LineMeasure, LineState, ReportSource, RollUps};
use super::{APP, at_days, at_hours, fetched, missing, read, run, value, with_record};
use crate::compliance::report::{Report, Unread};
use crate::compliance::{ComplianceDocument, Kind};

/// A v2 config of four repositories, whose lines are a language, Rust, a
/// language that nothing measures, the adoption concern and Pins.
pub(super) const CONFIG: &str = r#"schema = "compliance-site/config/v2"
title = "platform"

[source]
kind = "github-artifact"
workflow = "ci.yml"
artifact = "compliance"
branch = "main"

[imposed]
name = "controls"
from = "owner/controls"

[[repositories]]
name = "owner/app"
kind = "service"

[[repositories]]
name = "owner/api"
kind = "service"

[[repositories]]
name = "owner/lib"
kind = "library"
source = { kind = "path", path = "lib.json" }

[[repositories]]
name = "owner/rules"
kind = "standard"

[[rollup.language]]
name = "Rust"
detail = "rust-standards"
groups = ["/rules/groups/rust"]

[[rollup.language]]
name = "Shell"
not_measured = "No shell standard exists."

[[rollup.concern]]
name = "Adoption"
adoption = true

[[rollup.concern]]
name = "Pins"
groups = ["/rules/groups/pins"]

[[left_out]]
repositories = ["owner/old"]
reason = "It is archived."
"#;

/// The group of the Rust line.
pub(super) const RUST: &str = "/rules/groups/rust";

/// The group of the Pins line.
pub(super) const PINS: &str = "/rules/groups/pins";

/// owner/app's report as trew writes it, with only `rules`, each an imposed written rule by its
/// id, its result and its group, with no suite and no drift.
pub(super) fn report(rules: &[(&str, &str, &str)]) -> Value {
    let mut report = value(APP);
    let template = report["rules"]
        .as_array()
        .unwrap()
        .iter()
        .find(|rule| rule["id"] == "/rules/rust/docs")
        .unwrap()
        .clone();
    report["rules"] = rules
        .iter()
        .map(|(id, result, group)| {
            let mut rule = template.clone();
            rule["id"] = json!(id);
            rule["result"] = json!(result);
            rule["groups"] = json!([group]);
            let declared = matches!(*result, "opted_out" | "not_applicable");
            rule["reason"] = json!(declared.then_some("A reason."));
            rule["link"] = Value::Null;
            rule["declared_by"] = json!(declared.then_some("standards.toml"));
            rule
        })
        .collect();
    report["$type"] = json!("trew/compliance-report/v1");
    report["board"]["version"] = json!("trew 0.5.0");
    report["suites"] = json!([]);
    report["groups"] = json!([]);
    report["board"]["rules_from"] = json!("owner/controls");
    report["imposed"]["root"] = json!("/rules");
    report["drift"] = json!({"extra": [], "differs": [], "not_reached": []});
    report
}

/// A report whose one Rust rule and one pin are both met.
pub(super) fn clean() -> Value {
    report(&[
        ("/rules/rust/a", "within", RUST),
        ("/rules/pins/a", "within", PINS),
    ])
}

/// The document of the config over `reports`, in the config's order.
fn built(reports: [Result<Report, Unread>; 4], inputs: &Inputs) -> ComplianceDocument {
    document::build(
        &Config::parse(CONFIG).unwrap(),
        &reports.map(Read::from),
        inputs,
    )
}

/// The roll-ups of `app` beside three clean reports, an hour after they were
/// made.
fn beside_clean(app: &Value) -> RollUps {
    let clean = clean();
    built(
        [read(app), read(&clean), read(&clean), read(&clean)],
        &at_hours(1),
    )
    .rollups
    .unwrap()
}

/// owner/app's state on the Rust line, the Services line and the Pins line.
fn app_states(rollups: &RollUps) -> [LineState; 3] {
    [
        rollups.languages[0].cells[0].state,
        rollups.kinds[0].cells[0].state,
        rollups.concerns[1].cells[0].state,
    ]
}

#[test]
fn each_result_gives_its_state_on_the_lines_that_count_it() {
    for (result, expected) in [
        ("within", LineState::Compliant),
        ("over", LineState::Failing),
        ("unmeasured", LineState::Failing),
        ("no_run", LineState::Stale),
        ("not_reported", LineState::Stale),
        ("opted_out", LineState::OptedOut),
    ] {
        let app = report(&[
            ("/rules/rust/a", result, RUST),
            ("/rules/pins/a", "within", PINS),
        ]);
        assert_eq!(
            app_states(&beside_clean(&app)),
            [expected, expected, LineState::Compliant],
            "{result}"
        );
    }
}

#[test]
fn a_repository_takes_its_worst_counted_state() {
    let mut rules = vec![
        ("/rules/rust/a", "within", RUST),
        ("/rules/rust/b", "opted_out", RUST),
    ];
    assert_eq!(
        app_states(&beside_clean(&report(&rules)))[0],
        LineState::OptedOut
    );
    rules.push(("/rules/rust/c", "no_run", RUST));
    assert_eq!(
        app_states(&beside_clean(&report(&rules)))[0],
        LineState::Stale
    );
    rules.push(("/rules/rust/d", "over", RUST));
    assert_eq!(
        app_states(&beside_clean(&report(&rules)))[0],
        LineState::Failing
    );
}

#[test]
fn a_rule_that_does_not_apply_or_has_no_checker_leaves_the_repository_uncounted() {
    for result in ["not_applicable", "written"] {
        let app = report(&[
            ("/rules/rust/a", result, RUST),
            ("/rules/pins/a", "within", PINS),
        ]);
        assert_eq!(
            app_states(&beside_clean(&app)),
            [
                LineState::NotCounted,
                LineState::Compliant,
                LineState::Compliant
            ],
            "{result}"
        );
    }
}

#[test]
fn a_kind_counts_only_its_own_repositories() {
    let rollups = beside_clean(&clean());
    let states: Vec<(Kind, Vec<LineState>)> = rollups
        .kinds
        .iter()
        .map(|line| {
            (
                line.kind,
                line.cells.iter().map(|cell| cell.state).collect(),
            )
        })
        .collect();
    let (in_kind, out) = (LineState::Compliant, LineState::NotCounted);
    assert_eq!(
        states,
        [
            (Kind::Service, vec![in_kind, in_kind, out, out]),
            (Kind::Library, vec![out, out, in_kind, out]),
            (Kind::Standard, vec![out, out, out, in_kind]),
        ],
        "a kind that no repository has draws no line"
    );
}

#[test]
fn a_repository_with_no_report_fails_its_kind_and_every_concern_and_no_language() {
    let clean = clean();
    let rollups = built(
        [missing(), read(&clean), read(&clean), read(&clean)],
        &at_hours(1),
    )
    .rollups
    .unwrap();
    assert_eq!(
        app_states(&rollups),
        [
            LineState::NotCounted,
            LineState::Failing,
            LineState::Failing
        ]
    );
    assert_eq!(rollups.concerns[0].cells[0].state, LineState::Failing);
}

#[test]
fn a_language_still_counts_a_repository_whose_newest_run_uploaded_no_report() {
    let clean = clean();
    let older = run("owner/app", 9101, 11, &"d".repeat(40), true);
    let newest = run("owner/app", 9102, 12, &"e".repeat(40), false);
    let record = fetched("owner/app", Some(newest), Some(older), Some(0));
    let rollups = document::build(
        &Config::parse(CONFIG).unwrap(),
        &[
            with_record(read(&clean), record),
            read(&clean).into(),
            read(&clean).into(),
            read(&clean).into(),
        ],
        &at_hours(1),
    )
    .rollups
    .unwrap();
    assert_eq!(app_states(&rollups), [LineState::Failing; 3]);
}

#[test]
fn an_unreadable_report_reads_as_no_report() {
    let clean = clean();
    let unread = Err(Unread::Invalid {
        field: None,
        message: "not JSON".to_owned(),
    });
    let rollups = built(
        [unread, read(&clean), read(&clean), read(&clean)],
        &at_hours(1),
    )
    .rollups
    .unwrap();
    assert_eq!(
        app_states(&rollups),
        [
            LineState::NotCounted,
            LineState::Failing,
            LineState::Failing
        ]
    );
}

#[test]
fn an_old_report_is_stale_on_every_line_that_counts_it() {
    let clean = clean();
    let rollups = built([(); 4].map(|()| read(&clean)), &at_days(8))
        .rollups
        .unwrap();
    assert_eq!(app_states(&rollups), [LineState::Stale; 3]);
    assert_eq!(rollups.concerns[0].cells[0].state, LineState::Stale);
}

#[test]
fn adoption_fails_on_a_difference_and_is_stale_on_another_commit_of_the_set() {
    let adoption = |change: &dyn Fn(&mut Value)| {
        let mut app = clean();
        change(&mut app);
        beside_clean(&app).concerns[0].cells[0].state
    };
    assert_eq!(adoption(&|_| ()), LineState::Compliant);
    assert_eq!(
        adoption(&|app| app["drift"]["extra"] = json!(["/rules/own"])),
        LineState::Failing
    );
    assert_eq!(
        adoption(&|app| app["board"]["rules_from"] = json!("owner/other")),
        LineState::Failing
    );
    let clean = clean();
    let inputs = Inputs {
        rules_commit: crate::commit::Commit::new(&"0".repeat(40)),
        ..at_hours(1)
    };
    let mut other = clean.clone();
    other["board"]["rules_commit"] = json!("1".repeat(40));
    let mut named = clean;
    named["board"]["rules_commit"] = json!("0".repeat(40));
    let rollups = built(
        [read(&other), read(&named), read(&named), read(&named)],
        &inputs,
    )
    .rollups
    .unwrap();
    assert_eq!(rollups.concerns[0].cells[0].state, LineState::Stale);
    assert_eq!(rollups.concerns[0].cells[1].state, LineState::Compliant);
}

#[test]
fn a_rule_in_trial_counts_on_no_line() {
    let app = report(&[
        ("/rules/imposed/trial/rust", "over", RUST),
        ("/rules/rust/a", "within", RUST),
        ("/rules/pins/a", "within", PINS),
    ]);
    assert_eq!(app_states(&beside_clean(&app)), [LineState::Compliant; 3]);
}

#[test]
fn a_rule_in_trial_that_a_report_lacks_does_not_fail_the_adoption_line() {
    let trial = "/rules/imposed/trial/rust";
    let adoption = |lacked: &str| {
        let mut app = clean();
        app["drift"]["not_reached"] = json!([lacked]);
        let other = report(&[(trial, "within", RUST), ("/rules/pins/a", "within", PINS)]);
        built(
            [read(&app), read(&other), read(&other), read(&other)],
            &at_hours(1),
        )
        .rollups
        .unwrap()
        .concerns[0]
            .cells[0]
            .state
    };
    assert_eq!(adoption(trial), LineState::Compliant);
    assert_eq!(adoption("/rules/rust/z"), LineState::Failing);
}

#[test]
fn a_repositorys_own_rule_in_a_lines_group_counts_on_no_language_or_concern() {
    let mut app = report(&[
        ("/rules/rust/a", "within", RUST),
        ("/rules/pins/a", "within", PINS),
        ("/rules/own/rust", "over", RUST),
        ("/rules/own/pins", "over", PINS),
    ]);
    for at in [2, 3] {
        app["rules"][at]["source"] = json!("repository");
    }
    assert_eq!(
        app_states(&beside_clean(&app)),
        [
            LineState::Compliant,
            LineState::Failing,
            LineState::Compliant
        ]
    );
}

#[test]
fn a_line_that_nothing_measures_gives_its_reason_and_no_cell() {
    let rollups = beside_clean(&clean());
    let shell = &rollups.languages[1];
    assert_eq!(shell.measure, LineMeasure::Nothing);
    assert_eq!(shell.reason.as_deref(), Some("No shell standard exists."));
    assert!(shell.cells.is_empty());
    let rust = &rollups.languages[0];
    assert_eq!(rust.measure, LineMeasure::Groups);
    assert_eq!(rust.groups, [RUST]);
    assert_eq!(rust.reason, None);
}

#[test]
fn a_v2_document_names_each_kind_and_source_and_the_left_out_repositories() {
    let clean = clean();
    let document = built([(); 4].map(|()| read(&clean)), &at_hours(1));
    assert_eq!(document.repositories[2].kind, Some(Kind::Library));
    assert_eq!(
        document.repositories[0].source,
        Some(ReportSource {
            workflow: "ci.yml".to_owned(),
            artifact: "compliance".to_owned(),
            branch: "main".to_owned(),
        })
    );
    assert_eq!(document.repositories[2].source, None);
    assert_eq!(document.left_out[0].repositories, ["owner/old"]);
}

#[test]
fn a_v1_document_holds_nothing_that_v2_adds_and_the_same_cells() {
    let clean = clean();
    let start = CONFIG.find("[[rollup.language]]").unwrap();
    let mut v1 = CONFIG[..start].replace("config/v2", "config/v1");
    for kind in ["service", "library", "standard"] {
        v1 = v1.replace(&format!("kind = \"{kind}\"\n"), "");
    }
    let reads = || [(); 4].map(|()| Read::from(read(&clean)));
    let first = document::build(&Config::parse(&v1).unwrap(), &reads(), &at_hours(1));
    let second = document::build(&Config::parse(CONFIG).unwrap(), &reads(), &at_hours(1));
    let json = serde_json::to_value(&first).unwrap();
    for key in ["rollups", "left_out"] {
        assert_eq!(json.get(key), None, "{key}");
    }
    for key in ["kind", "source"] {
        assert_eq!(json["repositories"][0].get(key), None, "{key}");
    }
    assert_eq!(first.rows, second.rows);
    assert_eq!(first.counts, second.counts);
}

#[test]
fn a_group_no_report_carries_is_refused_at_its_line_once_every_report_is_read() {
    let plan = Config::parse(&CONFIG.replace(PINS, "/rules/groups/pin"))
        .unwrap()
        .rollups
        .unwrap();
    let report = read(&clean()).unwrap();
    let problem = rollup::check(&plan, &[&report], true).unwrap_err();
    assert_eq!(
        problem.kind,
        ProblemKind::GroupUnknown {
            group: "/rules/groups/pin".to_owned(),
        }
    );
    let line = 1 + CONFIG.lines().position(|line| line.contains(PINS)).unwrap();
    assert_eq!(problem.line, Some(line));
    assert!(
        problem.message.contains("[[rollup.concern]] \"Pins\""),
        "{}",
        problem.message
    );
    assert_eq!(rollup::check(&plan, &[&report], false), Ok(()));
}

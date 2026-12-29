//! Unit tests of what config v3 adds: a row of the matrix, a concern that
//! counts one, and each refusal at its line.

use super::{NamedRow, NamedRule};
use crate::compliance::config::rollup::Measure;
use crate::compliance::config::{Config, ProblemKind};

/// A v3 config of one repository on lines 1 to 8, with `rest` from line 9.
fn config(rest: &str) -> String {
    format!(
        "schema = \"compliance-site/config/v3\"\ntitle = \"platform\"\n[imposed]\nname = \"controls\"\nfrom = \"owner/controls\"\n[[repositories]]\nname = \"owner/app\"\nkind = \"service\"\n{rest}"
    )
}

/// A row with the title Wire types and one rule, on 3 lines.
const WIRE: &str = "[[matrix.row]]\ntitle = \"Wire types\"\nrules = [{ path = \"/rules/rust/SVC-3\", sentence = \"The binary prints its schemas.\" }]\n";

/// Checks that the v3 config that ends with `rest` is refused at `line` with
/// a message that holds `words`.
fn refused(rest: &str, line: usize, words: &str) {
    let problem = Config::parse(&config(rest)).unwrap_err();
    assert_eq!(problem.kind, ProblemKind::Invalid, "{rest}");
    assert_eq!(problem.line, Some(line), "{rest}: {}", problem.message);
    assert!(
        problem.message.contains(words),
        "{rest}: {}",
        problem.message
    );
}

#[test]
fn a_row_reads_its_title_and_each_rule_in_order() {
    let read = Config::parse(&config(
        "[[matrix.row]]\ntitle = \"Wire types\"\n[[matrix.row.rules]]\npath = \"/rules/ts/BASE-21\"\nsentence = \"One source generates the schemas.\"\n[[matrix.row.rules]]\npath = \"/rules/rust/SVC-3\"\nsentence = \"The binary prints its schemas.\"\n",
    ))
    .unwrap();
    assert_eq!(
        read.matrix.rows,
        [NamedRow {
            title: "Wire types".to_owned(),
            rules: vec![
                NamedRule {
                    path: "/rules/ts/BASE-21".to_owned(),
                    sentence: "One source generates the schemas.".to_owned(),
                },
                NamedRule {
                    path: "/rules/rust/SVC-3".to_owned(),
                    sentence: "The binary prints its schemas.".to_owned(),
                },
            ],
        }]
    );
}

#[test]
fn a_row_that_breaks_a_rule_is_refused_at_its_line() {
    refused(
        &WIRE.replace("Wire types", " "),
        9,
        "a [[matrix.row]] has an empty title",
    );
    refused(
        &format!("{WIRE}{WIRE}"),
        12,
        "two [[matrix.row]] tables have the title \"Wire types\"",
    );
    refused(
        "[[matrix.row]]\ntitle = \"Wire types\"\nrules = []\n",
        9,
        "[[matrix.row]] \"Wire types\" names no rule",
    );
}

#[test]
fn a_rule_that_breaks_a_rule_is_refused_at_its_line() {
    refused(
        &WIRE.replace("/rules/rust/SVC-3", "SVC-3"),
        11,
        "\"SVC-3\" which is not a full path",
    );
    refused(
        &WIRE.replace("The binary prints its schemas.", ""),
        11,
        "whose sentence is empty",
    );
    refused(
        "[[matrix.row]]\ntitle = \"Wire types\"\nrules = [\n  { path = \"/rules/rust/SVC-3\", sentence = \"One.\" },\n  { path = \"/rules/rust/SVC-3\", sentence = \"Two.\" },\n]\n",
        13,
        "\"/rules/rust/SVC-3\" twice",
    );
    refused(
        &WIRE.replace("/rules/rust/SVC-3", "/rules/imposed/trial/SVC-3"),
        11,
        "which is in trial",
    );
}

#[test]
fn a_concern_counts_a_row_by_its_title() {
    let read = Config::parse(&config(&format!(
        "{WIRE}[[rollup.concern]]\nname = \"Wire types and schemas\"\nrow = \"Wire types\"\n"
    )))
    .unwrap();
    assert_eq!(
        read.rollups.unwrap().concerns[0].measure,
        Measure::Row("Wire types".to_owned())
    );
}

#[test]
fn a_concern_that_names_no_row_or_two_measures_is_refused_at_its_table() {
    refused(
        &format!("{WIRE}[[rollup.concern]]\nname = \"Wire\"\nrow = \"Wire type\"\n"),
        12,
        "\"Wire type\"",
    );
    refused(
        &format!(
            "{WIRE}[[rollup.concern]]\nname = \"Wire\"\nrow = \"Wire types\"\nadoption = true\n"
        ),
        12,
        "row or not_measured",
    );
}

#[test]
fn a_language_cannot_name_a_row() {
    let problem = Config::parse(&config(&format!(
        "{WIRE}[[rollup.language]]\nname = \"Rust\"\nrow = \"Wire types\"\n"
    )))
    .unwrap_err();
    assert_eq!(problem.line, Some(14), "{}", problem.message);
}

#[test]
fn a_v1_and_a_v2_config_refuse_a_row() {
    for version in ["v1", "v2"] {
        let mut text = config(WIRE).replace("config/v3", &format!("config/{version}"));
        let mut line = 9;
        if version == "v1" {
            text = text.replace("kind = \"service\"\n", "");
            line = 8;
        }
        let problem = Config::parse(&text).unwrap_err();
        assert_eq!(problem.kind, ProblemKind::Invalid, "{version}");
        assert_eq!(problem.line, Some(line), "{version}: {}", problem.message);
    }
}

#[test]
fn a_v2_config_reads_the_same_as_v3() {
    let rest = "group = \"Platform\"\n[matrix]\none_row = [\"/rules/groups/tests\"]\n[[rollup.concern]]\nname = \"Pins\"\ngroups = [\"/rules/groups/pins\"]\n[[left_out]]\nprivate = 5\n";
    let third = Config::parse(&config(rest)).unwrap();
    let second = Config::parse(&config(rest).replace("config/v3", "config/v2")).unwrap();
    assert_eq!(second, third);
}

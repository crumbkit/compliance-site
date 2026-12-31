//! Unit tests of the checker, kind and show reader.

use serde_json::{Value, json};

use super::{CheckKind, Checker, Quote, RuleKind, Show};

/// Reads `value` as a checker.
fn checker(value: &Value) -> Checker {
    serde_json::from_value(value.clone()).unwrap()
}

#[test]
fn each_known_check_kind_reads_as_its_variant_and_keeps_the_raw_checker() {
    for (text, kind) in [
        ("budget", CheckKind::Budget),
        ("pattern", CheckKind::Pattern),
        ("judged", CheckKind::Judged),
        ("version", CheckKind::Version),
        ("zero", CheckKind::Zero),
        ("tree", CheckKind::Tree),
        ("exists", CheckKind::Exists),
        ("contains", CheckKind::Contains),
    ] {
        let raw = json!({"check": text, "unit": "bytes"});
        let read = checker(&raw);
        assert_eq!(read.check, kind, "{text}");
        assert_eq!(read.quote, None, "{text}");
        assert_eq!(read.raw, raw, "{text}");
    }
}

#[test]
fn an_unlisted_missing_or_non_text_check_reads_as_unknown_json() {
    for (raw, text) in [
        (json!({"check": "budgit"}), "\"budgit\""),
        (json!({"check": "Budget"}), "\"Budget\""),
        (json!({"max": 60}), "null"),
        (json!({"check": 3}), "3"),
        (json!("budget"), "null"),
    ] {
        assert_eq!(
            checker(&raw).check,
            CheckKind::Unknown(text.to_owned()),
            "{raw}"
        );
    }
}

#[test]
fn a_quote_reads_as_its_variant_none_or_unknown() {
    for (raw, quote) in [
        (
            json!({"check": "pattern", "quote": "match-only"}),
            Some(Quote::MatchOnly),
        ),
        (
            json!({"check": "pattern", "quote": "pattern"}),
            Some(Quote::Pattern),
        ),
        (json!({"check": "pattern"}), None),
        (json!({"check": "pattern", "quote": null}), None),
        (
            json!({"check": "pattern", "quote": "everything"}),
            Some(Quote::Unknown("\"everything\"".to_owned())),
        ),
    ] {
        assert_eq!(checker(&raw).quote, quote, "{raw}");
    }
}

#[test]
fn kind_and_show_read_their_values_and_keep_any_other_text() {
    for (text, kind) in [
        ("standing", RuleKind::Standing),
        ("obligation", RuleKind::Obligation),
        ("duty", RuleKind::Unknown("duty".to_owned())),
    ] {
        let read: RuleKind = serde_json::from_value(json!(text)).unwrap();
        assert_eq!(read, kind);
        assert_eq!(read.as_str(), text);
    }
    for (text, show) in [
        ("start", Show::Start),
        ("edit", Show::Edit),
        ("failing", Show::Failing),
        ("never", Show::Unknown("never".to_owned())),
    ] {
        let read: Show = serde_json::from_value(json!(text)).unwrap();
        assert_eq!(read, show);
        assert_eq!(read.as_str(), text);
    }
}

#[test]
fn a_kind_or_show_that_is_not_text_fails_as_before() {
    assert!(serde_json::from_value::<RuleKind>(json!(1)).is_err());
    assert!(serde_json::from_value::<Show>(json!(null)).is_err());
}

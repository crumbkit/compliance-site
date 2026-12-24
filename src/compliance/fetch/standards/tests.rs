//! Unit tests of the standards record: which release a pin names, how many
//! came after it, and what the build reads. `tests/pins.rs` runs the
//! fetch itself against a fake gh.

#![expect(
    clippy::disallowed_methods,
    reason = "BASE-5: the tests write a record into a temporary directory"
)]

use serde_json::json;

use super::questions::{ReleaseJson, lines, releases_after, version_of};
use super::{FILE, StandardsRecord, read, write};
use crate::compliance::report::Unread;

/// Three full releases and a prerelease, not in the order of publication,
/// because a patch of an old version can come after a new version.
fn releases() -> Vec<ReleaseJson> {
    let printed = [
        json!({"tag_name": "v1.1.0", "published_at": "2026-12-03T00:00:00Z", "prerelease": false}),
        json!({"tag_name": "v2.0.0-rc.1", "published_at": "2026-12-04T00:00:00Z", "prerelease": true}),
        json!({"tag_name": "v1.0.1", "published_at": "2026-12-05T00:00:00Z", "prerelease": false}),
        json!({"tag_name": "v1.0.0", "published_at": "2026-12-01T00:00:00Z", "prerelease": false}),
    ]
    .map(|release| release.to_string())
    .join("\n");
    lines(printed.as_bytes(), "a list of releases").unwrap()
}

#[test]
fn a_tags_version_leaves_out_a_v_before_a_digit_alone() {
    for (tag, version) in [
        ("v0.6.19", "0.6.19"),
        ("0.6.19", "0.6.19"),
        ("vault-1", "vault-1"),
        ("v", "v"),
    ] {
        assert_eq!(version_of(tag), version);
    }
}

#[test]
fn a_pin_is_behind_by_the_full_releases_published_after_it() {
    let releases = releases();
    for (version, behind) in [
        ("1.0.0", Some(2)),
        ("v1.0.0", Some(2)),
        ("1.1.0", Some(1)),
        ("1.0.1", Some(0)),
        ("2.0.0-rc.1", Some(1)),
        ("draft", None),
    ] {
        assert_eq!(releases_after(version, &releases), behind, "{version}");
    }
}

/// A record of one fetch that read no pin.
fn record() -> StandardsRecord {
    StandardsRecord {
        schema: "compliance-site/standards/v1".to_owned(),
        fetched_at: "2026-12-24T10:00:00Z".to_owned(),
        sources: Vec::new(),
    }
}

#[test]
fn a_written_record_reads_back_and_a_second_one_replaces_it() {
    let reports = tempfile::tempdir().unwrap();
    assert_eq!(read(reports.path()), Ok(None));
    let first = record();
    write(reports.path(), &first).unwrap();
    assert_eq!(read(reports.path()), Ok(Some(first)));
    let mut second = record();
    second.fetched_at = "2026-12-25T10:00:00Z".to_owned();
    write(reports.path(), &second).unwrap();
    assert_eq!(read(reports.path()), Ok(Some(second)));
}

#[test]
fn a_record_that_is_no_json_or_of_another_schema_is_invalid() {
    let reports = tempfile::tempdir().unwrap();
    for (text, words) in [
        ("{".to_owned(), "the standards record"),
        (
            json!({"schema": "compliance-site/standards/v9", "fetched_at": "", "sources": []})
                .to_string(),
            "the standards record's schema is compliance-site/standards/v9",
        ),
    ] {
        std::fs::write(reports.path().join(FILE), text).unwrap();
        let Err(Unread::Invalid { message, .. }) = read(reports.path()) else {
            panic!("the record {words} reads");
        };
        assert!(message.contains(words), "{message}");
    }
}

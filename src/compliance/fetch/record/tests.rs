use super::{SCHEMA, parse, whole_seconds};
use crate::compliance::RepositoryName;
use crate::compliance::report::Unread;

/// A record of `repository` with no runs.
fn record_of(repository: &str) -> Vec<u8> {
    serde_json::to_vec(&serde_json::json!({
        "schema": SCHEMA,
        "repository": repository,
        "fetched_at": "2026-12-02T06:00:00Z",
        "workflow": "ci.yml",
        "branch": "main",
        "artifact": "rules-report",
        "newest_run": null,
        "report_run": null,
        "commits_since": null,
        "commits_since_code": null,
    }))
    .unwrap()
}

#[test]
fn a_record_that_names_its_repository_in_another_case_is_its_record() {
    let expected = RepositoryName::parse("Owner/CI").unwrap();
    for named in ["owner/ci", "OWNER/ci", "Owner/CI"] {
        assert!(parse(&record_of(named), &expected).is_ok(), "{named}");
    }
}

#[test]
fn a_record_of_another_repository_or_no_repository_name_is_refused() {
    let expected = RepositoryName::parse("owner/ci").unwrap();
    for named in ["owner/cid", "owner/c", "ownerci", "other/ci", "owner/ci/x"] {
        assert!(parse(&record_of(named), &expected).is_err(), "{named}");
    }
}

/// owner/ci's record whose newest and report run is a run with `commit`,
/// started at `started_at`, fetched at `fetched_at`.
fn record_with(commit: &str, started_at: &str, fetched_at: &str) -> Vec<u8> {
    let run = serde_json::json!({
        "run_id": 9001,
        "run_number": 7,
        "commit": commit,
        "branch": "main",
        "started_at": started_at,
        "url": "https://github.com/owner/ci/actions/runs/9001",
        "uploaded": true,
    });
    let mut record: serde_json::Value = serde_json::from_slice(&record_of("owner/ci")).unwrap();
    record["fetched_at"] = serde_json::json!(fetched_at);
    record["newest_run"] = run.clone();
    record["report_run"] = run;
    serde_json::to_vec(&record).unwrap()
}

/// A full commit and a time that the record reads.
const COMMIT: &str = "a490ff2267ff563eb643b56d11123fbf7be1d251";
const STARTED: &str = "2026-12-02T05:32:00Z";
const FETCHED: &str = "2026-12-02T06:00:00Z";

/// The field at which `parse` refuses `bytes`, or `None` when it reads them.
fn refused_at(bytes: &[u8]) -> Option<String> {
    let expected = RepositoryName::parse("owner/ci").unwrap();
    match parse(bytes, &expected) {
        Ok(_) => None,
        Err(Unread::Invalid { field, .. }) => Some(field.unwrap_or_default()),
        Err(other) => panic!("{other:?}"),
    }
}

#[test]
fn a_record_whose_run_started_at_is_not_a_time_is_refused_at_that_field() {
    for started in ["yesterday", "", "2026-12-02 05:32", "2026-12-02T05:32:00"] {
        assert_eq!(
            refused_at(&record_with(COMMIT, started, FETCHED)).as_deref(),
            Some("newest_run.started_at"),
            "{started:?}"
        );
    }
}

#[test]
fn a_record_whose_run_commit_is_not_a_full_commit_is_refused_at_that_field() {
    let upper = COMMIT.to_ascii_uppercase();
    for commit in ["HEAD", &COMMIT[..39], upper.as_str(), ""] {
        let mut record: serde_json::Value =
            serde_json::from_slice(&record_with(COMMIT, STARTED, FETCHED)).unwrap();
        record["report_run"]["commit"] = serde_json::json!(commit);
        assert_eq!(
            refused_at(&serde_json::to_vec(&record).unwrap()).as_deref(),
            Some("report_run.commit"),
            "{commit:?}"
        );
    }
}

#[test]
fn a_record_whose_fetched_at_is_not_a_time_is_refused_at_that_field() {
    assert_eq!(
        refused_at(&record_with(COMMIT, STARTED, "soon")).as_deref(),
        Some("fetched_at")
    );
}

#[test]
fn a_record_with_a_full_commit_and_times_with_a_fraction_or_an_offset_reads() {
    for started in [
        STARTED,
        "2026-12-02T05:32:00.25Z",
        "2026-12-02T06:32:00+01:00",
    ] {
        assert_eq!(refused_at(&record_with(COMMIT, started, FETCHED)), None);
    }
}

#[test]
fn a_record_written_from_a_read_record_keeps_github_s_text() {
    let expected = RepositoryName::parse("owner/ci").unwrap();
    let bytes = record_with(COMMIT, STARTED, FETCHED);
    let record = parse(&bytes, &expected).unwrap();
    let written = serde_json::to_value(&record).unwrap();
    assert_eq!(
        written,
        serde_json::from_slice::<serde_json::Value>(&bytes).unwrap()
    );
}

#[test]
fn a_fetch_time_is_kept_to_the_whole_second_with_the_text_the_fetch_always_wrote() {
    let at: jiff::Timestamp = "2026-12-02T06:00:00.987654321Z".parse().unwrap();
    let kept = whole_seconds(at);
    assert_eq!(kept.to_string(), format!("{at:.0}"));
    assert_eq!(
        serde_json::to_value(kept).unwrap(),
        serde_json::json!(FETCHED)
    );
}

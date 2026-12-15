use super::{SCHEMA, parse};
use crate::compliance::RepositoryName;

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

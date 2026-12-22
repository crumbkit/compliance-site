#![expect(
    clippy::disallowed_methods,
    reason = "BASE-5: the tests build an owner's directory and its parked report in a temporary directory"
)]

use serde_json::json;

use super::{Failed, PARKED_PREFIX, WRITE_FAILED, put_back, report_commit};

/// Returns the commit that a report naming `commit` gives the fetch.
fn read(commit: &str) -> Option<String> {
    let report = json!({"repository": {"commit": commit}}).to_string();
    report_commit(report.as_bytes()).map(|commit| commit.to_string())
}

#[test]
fn a_report_commit_of_40_or_64_lowercase_hex_digits_is_read() {
    let sha1 = "07dee52642e50bb3f69169d5cafff3e30de876b2";
    let sha256 = "07dee52642e50bb3f69169d5cafff3e30de876b207dee52642e50bb3f69169d5";

    assert_eq!(read(sha1).as_deref(), Some(sha1));
    assert_eq!(read(sha256).as_deref(), Some(sha256));
}

#[test]
fn a_report_commit_with_uppercase_digits_is_read_as_no_commit() {
    assert_eq!(read("07DEE52642E50BB3F69169D5CAFFF3E30DE876B2"), None);
}

#[test]
fn an_old_report_that_cannot_be_put_back_is_kept_and_named() {
    let owner = tempfile::tempdir().unwrap();
    let parked = tempfile::Builder::new()
        .prefix(PARKED_PREFIX)
        .tempdir_in(owner.path())
        .unwrap();
    let old = parked.path().join("ci.json");
    std::fs::write(&old, "old report\n").unwrap();
    // A directory that holds a file where the report goes, which no file
    // can be renamed over.
    let report = owner.path().join("ci.json");
    std::fs::create_dir(&report).unwrap();
    std::fs::write(report.join("held"), "a file\n").unwrap();

    // The same rename fails the same way, so its error is the one that
    // put_back names.
    let error = std::fs::rename(&old, &report).unwrap_err();

    let failed = put_back(
        parked,
        &old,
        &report,
        Failed::new(WRITE_FAILED, "the record failed"),
    );

    assert_eq!(std::fs::read_to_string(&old).unwrap(), "old report\n");
    assert_eq!(failed.code, WRITE_FAILED);
    assert_eq!(
        failed.message,
        format!(
            "the record failed; the old report could not be put back ({error}); it remains at {} and the next fetch will restore it if no report exists, or delete it if a new report is present",
            old.display()
        )
    );
}

use std::io::{Cursor, Write as _};

use zip::write::SimpleFileOptions;

use super::{listed, newest, report_in};
use crate::compliance::fetch::{ARTIFACT_UNEXPECTED, GH_FAILED};

/// One line of gh's list of artifacts.
fn line(id: u64, name: &str, expired: bool, created_at: &str) -> String {
    format!(r#"{{"created_at":"{created_at}","expired":{expired},"id":{id},"name":"{name}"}}"#)
}

/// The id that the fetch reads from `lines`, named `name`.
fn chosen(lines: &[String], name: &str) -> Option<u64> {
    let text = lines.join("\n");
    newest(&listed(text.as_bytes()).unwrap(), name, 51_798_198_764).unwrap()
}

/// A zip that holds `files`, each a name and its bytes; a name that ends in
/// `/` is a directory.
fn zip_of(files: &[(&str, &[u8])]) -> Vec<u8> {
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default();
    for (name, bytes) in files {
        if let Some(dir) = name.strip_suffix('/') {
            writer.add_directory(dir, options).unwrap();
        } else {
            writer.start_file(*name, options).unwrap();
            writer.write_all(bytes).unwrap();
        }
    }
    writer.finish().unwrap().into_inner()
}

#[test]
fn of_two_artifacts_of_one_name_the_later_created_is_read_though_the_earlier_has_the_higher_id() {
    // The rerun seen on a real run: attempt 1's artifact is listed first
    // and has the higher id, and attempt 2's passed.
    let attempt_1 = line(17_853_881_986, "compliance", false, "2026-12-25T14:31:03Z");
    let attempt_2 = line(17_853_589_190, "compliance", false, "2026-12-25T14:34:08Z");

    assert_eq!(
        chosen(&[attempt_1.clone(), attempt_2.clone()], "compliance"),
        Some(17_853_589_190)
    );
    assert_eq!(
        chosen(&[attempt_2, attempt_1], "compliance"),
        Some(17_853_589_190)
    );
}

#[test]
fn every_artifact_name_is_read_by_the_same_rule() {
    for name in ["compliance", "rules-report", "report_v2.json"] {
        let older = line(9, name, false, "2026-12-25T10:00:00Z");
        let newer = line(3, name, false, "2026-12-25T10:00:01Z");
        let other = line(99, "other", false, "2026-12-25T11:00:00Z");

        assert_eq!(chosen(&[older, newer, other], name), Some(3), "{name}");
    }
}

#[test]
fn artifacts_from_more_than_one_page_are_all_compared() {
    // gh --paginate prints the lines of each page one after another.
    let first_page: Vec<String> = (1..=100)
        .map(|id| line(id, "rules-report", false, "2026-12-25T10:00:00Z"))
        .collect();
    let mut lines = first_page;
    lines.push(String::new());
    lines.push(line(7, "rules-report", false, "2026-12-25T10:05:00Z"));

    assert_eq!(chosen(&lines, "rules-report"), Some(7));
}

#[test]
fn an_expired_artifact_or_another_name_is_passed_over() {
    let expired = line(1, "compliance", true, "2026-12-25T12:00:00Z");
    let held = line(2, "compliance", false, "2026-12-25T11:00:00Z");
    let other = line(3, "compliance-ui", false, "2026-12-25T13:00:00Z");

    assert_eq!(
        chosen(&[expired.clone(), held, other.clone()], "compliance"),
        Some(2)
    );
    assert_eq!(chosen(&[expired, other], "compliance"), None);
    assert_eq!(chosen(&[], "compliance"), None);
}

#[test]
fn two_newest_artifacts_created_at_the_same_time_are_refused() {
    let lines = [
        line(40, "compliance", false, "2026-12-25T14:31:03Z"),
        line(41, "compliance", false, "2026-12-25T14:34:08Z"),
        line(39, "compliance", false, "2026-12-25T14:34:08Z"),
    ]
    .join("\n");

    let failed = newest(&listed(lines.as_bytes()).unwrap(), "compliance", 5).unwrap_err();

    assert_eq!(failed.code, ARTIFACT_UNEXPECTED);
    assert_eq!(
        failed.message,
        "run 5 holds artifacts 39 and 41 named compliance, both created at 2026-12-25T14:34:08Z, so the fetch cannot tell which is newer"
    );
}

#[test]
fn a_tie_older_than_the_newest_artifact_is_no_refusal() {
    let lines = [
        line(1, "compliance", false, "2026-12-25T14:31:03Z"),
        line(2, "compliance", false, "2026-12-25T14:31:03Z"),
        line(3, "compliance", false, "2026-12-25T14:34:08Z"),
    ];

    assert_eq!(chosen(&lines, "compliance"), Some(3));
}

#[test]
fn a_line_that_is_not_an_artifact_fails_as_gh_failed() {
    let failed = listed(b"{\"id\": 1}\n").unwrap_err();

    assert_eq!(failed.code, GH_FAILED);
    assert!(
        failed.message.starts_with("gh printed a list of artifacts"),
        "{}",
        failed.message
    );
}

#[test]
fn the_one_file_of_an_artifacts_zip_is_its_report() {
    let zip = zip_of(&[("compliance.json", b"{\"report\": true}\n")]);

    assert_eq!(
        report_in(&zip, "compliance", 5).unwrap(),
        b"{\"report\": true}\n"
    );
}

#[test]
fn an_artifact_of_more_than_one_file_is_refused() {
    let zip = zip_of(&[("a.json", b"{}"), ("b.json", b"{}"), ("c.json", b"{}")]);

    let failed = report_in(&zip, "compliance", 5).unwrap_err();

    assert_eq!(failed.code, ARTIFACT_UNEXPECTED);
    assert_eq!(
        failed.message,
        "the artifact compliance of run 5 holds 3 files, and the fetch reads one report"
    );
}

#[test]
fn an_artifact_of_a_directory_is_refused() {
    for files in [
        &[("reports/", b"" as &[u8])][..],
        &[("reports/ci.json", b"{}" as &[u8])][..],
    ] {
        let failed = report_in(&zip_of(files), "compliance", 5).unwrap_err();

        assert_eq!(failed.code, ARTIFACT_UNEXPECTED);
        assert_eq!(
            failed.message,
            "the artifact compliance of run 5 holds a directory, and the fetch reads one report"
        );
    }
}

#[test]
fn bytes_that_are_not_a_zip_are_refused() {
    let failed = report_in(b"not a zip", "compliance", 5).unwrap_err();

    assert_eq!(failed.code, ARTIFACT_UNEXPECTED);
    assert!(
        failed
            .message
            .starts_with("the artifact compliance of run 5 cannot be unpacked: "),
        "{}",
        failed.message
    );
}

#[test]
fn a_report_over_the_limit_is_refused() {
    let large = vec![b' '; 16 * 1024 * 1024 + 1];
    let zip = zip_of(&[("compliance.json", large.as_slice())]);

    let failed = report_in(&zip, "compliance", 5).unwrap_err();

    assert_eq!(failed.code, ARTIFACT_UNEXPECTED);
    assert_eq!(
        failed.message,
        "the artifact compliance of run 5 holds a file larger than 16777216 bytes"
    );
}

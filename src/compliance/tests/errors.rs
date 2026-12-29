//! Unit tests of [`ComplianceError`](super::super::ComplianceError): the
//! recovery that each failure states, the line that each one prints, and
//! the reason that an `--out` write gives.

/// Returns the recovery that `error` states: a repair, then the same
/// command again, or for `NoPage` the program step that rebuilds the page.
/// The match names every variant, so a new variant must state one here.
fn stated_recovery(error: &super::super::ComplianceError) -> crumbkit::Recovery {
    use super::super::ComplianceError as E;
    use crumbkit::{Program, Recovery, Then};
    let repair = match error {
        E::ConfigInvalid { .. } => "fix the config at the line named",
        E::ConfigOldSchema { .. } => {
            "write schema = \"compliance-site/config/v1\" at the line named"
        }
        E::ConfigBoardSource { .. } => {
            "name the report's file with kind = \"path\" and path, or its CI artifact with kind = \"github-artifact\", workflow, artifact and branch"
        }
        E::TrialOutsideRoot { .. } => {
            "name a folder under [imposed] root in [imposed] trial, or leave it out for <root>/imposed/trial"
        }
        E::GroupUnknown { .. } => "fix the group's path in the config, or write the group record",
        E::GroupOverlap { .. } => {
            "narrow one group's members so each rule and suite draws in one row"
        }
        E::OutFailed { .. } => "create the directory or make it writable",
        E::NoPage => {
            return Recovery::program(Program::new("pnpm"), ["--dir", "ui", "run", "build"]);
        }
        E::NoConfig { .. } => "put the config record in the board, or name the one it holds",
        E::NoBoard { .. } => "install Board, or set COMPLIANCE_SITE_BOARD_PROGRAM to its path",
        E::NoGh { .. } => {
            "install gh on PATH, give it a token with Actions read on each repository in GH_TOKEN"
        }
        E::FetchBusy { .. } => "wait for the other fetch to end",
        E::FetchLockUnwritable { .. } | E::StandardsUnwritable { .. } => {
            "make the reports directory writable"
        }
    };
    Recovery::after(repair, Then::Retry)
}

#[test]
fn each_compliance_error_states_its_repair_and_a_retry_or_the_program_step() {
    use super::super::ComplianceError as E;
    use crumbkit::Failure as _;
    let message = || "wrong".to_owned();
    let lock = || std::path::PathBuf::from("reports/.fetch.lock");
    let errors = [
        E::ConfigInvalid {
            line: Some(1),
            message: message(),
        },
        E::ConfigOldSchema {
            line: 1,
            message: message(),
        },
        E::ConfigBoardSource {
            line: 1,
            message: message(),
        },
        E::TrialOutsideRoot {
            line: None,
            trial: "/trial".to_owned(),
            root: "/rules".to_owned(),
            message: message(),
        },
        E::GroupUnknown {
            line: None,
            group: "/rules/groups/a".to_owned(),
            message: message(),
        },
        E::GroupOverlap {
            line: None,
            member: "/rules/a".to_owned(),
            groups: ["/rules/groups/a".to_owned(), "/rules/groups/b".to_owned()],
            message: message(),
        },
        E::OutFailed {
            path: std::path::PathBuf::from("out/compliance.json"),
            message: message(),
        },
        E::NoPage,
        E::NoConfig {
            code: None,
            record: "/c".to_owned(),
            board: None,
            message: message(),
        },
        E::NoBoard { message: message() },
        E::NoGh { message: message() },
        E::FetchBusy { lock: lock() },
        E::FetchLockUnwritable {
            lock: lock(),
            message: message(),
        },
        E::StandardsUnwritable { message: message() },
    ];
    for error in &errors {
        assert_eq!(error.recovery(), stated_recovery(error), "{error:?}");
    }
}

#[test]
fn each_compliance_error_line_ends_on_what_happened_to_the_files() {
    use super::super::ComplianceError as E;
    let lock = std::path::PathBuf::from("reports/.fetch.lock");
    let cases = [
        (
            E::ConfigOldSchema {
                line: 3,
                message: "old".to_owned(),
            },
            "the config is invalid at line 3: old; nothing was written",
        ),
        (
            E::ConfigInvalid {
                line: Some(3),
                message: "bad".to_owned(),
            },
            "the config is invalid at line 3: bad",
        ),
        (
            E::GroupOverlap {
                line: None,
                member: "/rules/a".to_owned(),
                groups: ["/rules/groups/a".to_owned(), "/rules/groups/b".to_owned()],
                message: "shared".to_owned(),
            },
            "the config is invalid: shared; nothing was written",
        ),
        (
            E::OutFailed {
                path: std::path::PathBuf::from("out/compliance.json"),
                message: "denied".to_owned(),
            },
            "cannot write the site: denied; the earlier file that failed to be replaced is unchanged",
        ),
        (
            E::StandardsUnwritable {
                message: "denied".to_owned(),
            },
            "the fetch cannot write the standards record: denied; the reports are written, and an earlier record is unchanged",
        ),
        (
            E::NoPage,
            "the page embedded in compliance-site has no place for the document, so only compliance.json was written; build compliance-site again after the page is rebuilt",
        ),
        (
            E::NoConfig {
                code: None,
                record: "/c".to_owned(),
                board: None,
                message: "nothing is at /c".to_owned(),
            },
            "nothing is at /c; nothing was written",
        ),
        (
            E::NoBoard {
                message: "not found".to_owned(),
            },
            "Board does not start: not found; nothing was written",
        ),
        (
            E::NoGh {
                message: "not found".to_owned(),
            },
            "gh does not start: not found; nothing was written",
        ),
        (
            E::FetchBusy { lock: lock.clone() },
            "another fetch holds reports/.fetch.lock, so this fetch did not start; nothing was written",
        ),
        (
            E::FetchLockUnwritable {
                lock,
                message: "denied".to_owned(),
            },
            "the fetch cannot open its lock reports/.fetch.lock: denied; nothing was written",
        ),
    ];
    for (error, line) in cases {
        assert_eq!(error.to_string(), line);
    }
}

#[test]
fn an_out_write_names_why_it_failed_without_the_temporary_file() {
    let base = crate::files::temporary_dir_in(&std::env::temp_dir(), "errors-").unwrap();
    let missing = base.path().join("missing");
    let prefix = super::super::TEMPORARY_PREFIX;
    let error =
        crate::files::write_whole(&missing, prefix, &missing.join("a.json"), b"").unwrap_err();
    let text = error.to_string();
    let (why, temporary) = text
        .rsplit_once(" at path ")
        .expect("tempfile names the file");
    assert!(temporary.contains(super::super::TEMPORARY_PREFIX), "{text}");
    assert_eq!(super::super::reason(&error), why);
}

#[test]
fn an_error_that_names_another_file_keeps_its_path() {
    let error = std::io::Error::other("denied at path \"/srv/other.json\"");
    assert_eq!(
        super::super::reason(&error),
        "denied at path \"/srv/other.json\""
    );
}

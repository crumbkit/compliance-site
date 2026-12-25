//! Each format that compliance-site publishes keeps its shape under its id.
//! `tests/released/` holds a frozen copy of the JSON Schema of each
//! released id, named after the id with `/` written as `-`. This test reads
//! those copies and never writes them, so `SNAPSHOTS=overwrite`, which
//! rewrites the golden copies in `tests/golden/`, cannot change them.
//!
//! The test fails when a published schema differs from its frozen copy, when
//! a published id has no frozen copy and is not on [`UNFROZEN`], and when a
//! frozen copy names an id that compliance-site no longer publishes. A frozen
//! copy that is removed while its id is still published fails as an id with
//! no copy. A changed shape takes a new id, such as `compliance-site/config/v4`,
//! with a new frozen copy beside the old one.
//!
//! The documents that crumbkit mounts in every tool, such as
//! `compliance-site/failure/v1`, and those of crumbkit-usage's `self`
//! commands are left out: crumbkit versions them.

#![cfg(test)]
#![expect(
    clippy::disallowed_methods,
    reason = "BASE-5: the tests read the frozen copies and copy them to a temporary directory"
)]

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

/// The published ids that have no frozen copy yet. A new format goes here
/// until it is released.
const UNFROZEN: &[&str] = &[];

/// The documents that crumbkit, and crumbkit-usage's `self` commands, mount
/// in every tool under the tool's name.
const CRUMBKIT_DOCUMENTS: &[&str] = &[
    "compliance-site/failure/v1",
    "compliance-site/commands-list/v1",
    "compliance-site/schemas-list/v1",
    "compliance-site/schemas-show/v1",
    "compliance-site/completion-install/v1",
    "compliance-site/completion-check/v1",
    "compliance-site/completion-print/v1",
    "compliance-site/self-environment-list/v1",
    "compliance-site/self-usage/v1",
    "compliance-site/self-figures-list/v1",
    "compliance-site/self-runs-list/v1",
    "compliance-site/self-runs-export/v1",
];

/// Runs the `schemas` command `verb` with `--json` on `ids`, and returns its
/// `data`.
fn schemas(verb: &str, ids: &[&str]) -> Value {
    let state = tempfile::tempdir().unwrap();
    #[expect(
        clippy::disallowed_methods,
        reason = "the test runs the built binary to read the schemas it publishes"
    )]
    let output = Command::new(env!("CARGO_BIN_EXE_compliance-site"))
        .args(["schemas", verb, "--json", "--no-input"])
        .args(if ids.is_empty() { &[][..] } else { &["--"] })
        .args(ids)
        .env_clear()
        .env("XDG_STATE_HOME", state.path())
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    let document: Value = serde_json::from_slice(&output.stdout).unwrap();
    document["data"].clone()
}

/// Returns each schema that compliance-site publishes, by id, leaving out
/// crumbkit's documents.
fn published() -> BTreeMap<String, Value> {
    let listed = schemas("list", &[]);
    listed
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| entry["id"].as_str().unwrap().to_owned())
        .filter(|id| !CRUMBKIT_DOCUMENTS.contains(&id.as_str()))
        .map(|id| {
            let shown = schemas("show", &[&id]);
            let schema = shown[0]["schema"].clone();
            (id, schema)
        })
        .collect()
}

/// The directory of the frozen copies.
fn released() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/released")
}

/// Returns the file name of `id`'s frozen copy.
fn file_name(id: &str) -> String {
    format!("{}.json", id.replace('/', "-"))
}

/// Returns each way `published` breaks the frozen copies in `directory`.
fn problems(published: &BTreeMap<String, Value>, directory: &Path) -> Vec<String> {
    let mut problems = Vec::new();
    for (id, schema) in published {
        let path = directory.join(file_name(id));
        match std::fs::read_to_string(&path) {
            Ok(text) => {
                let frozen: Value = serde_json::from_str(&text).unwrap();
                if &frozen != schema {
                    problems.push(format!(
                        "{id} differs from its frozen copy {}; a changed shape takes a new id",
                        path.display()
                    ));
                }
            }
            Err(_) if UNFROZEN.contains(&id.as_str()) => {}
            Err(_) => problems.push(format!(
                "{id} has no frozen copy at {}; copy its schema there once it is released",
                path.display()
            )),
        }
    }
    let names: Vec<String> = published.keys().map(|id| file_name(id)).collect();
    for entry in std::fs::read_dir(directory).unwrap() {
        let name = entry.unwrap().file_name().into_string().unwrap();
        if !names.contains(&name) {
            problems.push(format!(
                "{name} is the frozen copy of an id that compliance-site no longer publishes"
            ));
        }
    }
    problems
}

/// Copies the frozen copies into a new temporary directory.
fn copy_of_released() -> tempfile::TempDir {
    let copy = tempfile::tempdir().unwrap();
    for entry in std::fs::read_dir(released()).unwrap() {
        let entry = entry.unwrap();
        std::fs::copy(entry.path(), copy.path().join(entry.file_name())).unwrap();
    }
    copy
}

#[test]
fn each_published_schema_matches_its_frozen_copy() {
    let problems = problems(&published(), &released());
    assert!(problems.is_empty(), "{problems:#?}");
}

#[test]
fn the_compliance_formats_are_released() {
    let published = published();
    for id in [
        "compliance-site/compliance/v4",
        "compliance-site/config/v1",
        "compliance-site/config/v2",
        "compliance-site/config/v3",
        "compliance-site/fetch/v1",
        "compliance-site/fetched/v1",
        "compliance-site/standards/v1",
    ] {
        assert!(published.contains_key(id), "{id} is not published");
        assert!(
            released().join(file_name(id)).is_file(),
            "{id} is not frozen"
        );
    }
}

#[test]
fn the_check_fails_on_a_changed_frozen_copy() {
    let published = published();
    let copy = copy_of_released();
    let id = "compliance-site/config/v1";
    let path = copy.path().join(file_name(id));
    let mut frozen: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    frozen["title"] = Value::from("changed");
    std::fs::write(&path, frozen.to_string()).unwrap();
    let problems = problems(&published, copy.path());
    assert_eq!(problems.len(), 1, "{problems:#?}");
    assert!(
        problems[0].starts_with(&format!("{id} differs")),
        "{problems:#?}"
    );
}

#[test]
fn the_check_fails_on_a_removed_frozen_copy() {
    let published = published();
    let copy = copy_of_released();
    let id = "compliance-site/fetch/v1";
    std::fs::remove_file(copy.path().join(file_name(id))).unwrap();
    let problems = problems(&published, copy.path());
    assert_eq!(problems.len(), 1, "{problems:#?}");
    assert!(
        problems[0].starts_with(&format!("{id} has no frozen copy")),
        "{problems:#?}"
    );
}

#[test]
fn the_check_fails_on_a_frozen_copy_of_an_id_no_longer_published() {
    let mut published = published();
    let copy = copy_of_released();
    published.remove("compliance-site/fetched/v1");
    let problems = problems(&published, copy.path());
    assert_eq!(
        problems,
        [
            "compliance-site-fetched-v1.json is the frozen copy of an id that compliance-site no longer publishes"
        ]
    );
}

#[test]
fn the_check_passes_on_an_unchanged_copy_of_the_frozen_copies() {
    let copy = copy_of_released();
    let problems = problems(&published(), copy.path());
    assert!(problems.is_empty(), "{problems:#?}");
}

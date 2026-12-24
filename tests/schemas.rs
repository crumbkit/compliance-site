//! The JSON Schema of each document that compliance-site prints or reads
//! matches its golden copy in `tests/golden/schemas/`. The page's zod
//! schemas are generated from those copies (`pnpm run schemas` in ui/), so
//! a change to a document's Rust type that leaves its golden copy behind
//! fails here.
//!
//! RUST-10: the check compares parsed JSON, so it ignores key order and
//! whitespace, and it cannot rewrite a golden file. crumbkit-test's
//! convention suite, which flightdeck ran over these files, replaces it
//! once compliance-site adopts that suite.

#![cfg(test)]
#![expect(
    clippy::disallowed_methods,
    reason = "BASE-5: the tests read the golden copies and give the binary a temporary state directory"
)]

use std::path::Path;
use std::process::Command;

use serde_json::Value;

/// The documents whose schemas have a golden copy, by their ids.
const IDS: &[&str] = &[
    "compliance-site/compliance/v4",
    "compliance-site/config/v1",
    "compliance-site/config/v2",
    "compliance-site/config/v3",
    "compliance-site/fetch/v1",
    "compliance-site/fetched/v1",
    "compliance-site/standards/v1",
];

/// Returns the JSON Schema that `compliance-site schemas show` prints for
/// `id`.
fn shown(id: &str) -> Value {
    let state = tempfile::tempdir().unwrap();
    #[expect(
        clippy::disallowed_methods,
        reason = "the test runs the built binary to read the schema it publishes"
    )]
    let output = Command::new(env!("CARGO_BIN_EXE_compliance-site"))
        .args(["schemas", "show", "--json", "--no-input", "--", id])
        .env_clear()
        .env("XDG_STATE_HOME", state.path())
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    let document: Value = serde_json::from_slice(&output.stdout).unwrap();
    document["data"][0]["schema"].clone()
}

/// Returns the golden copy of `id`'s schema.
fn golden(id: &str) -> Value {
    let name = format!("{}.json", id.replace('/', "-"));
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/golden/schemas")
        .join(name);
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

#[test]
fn each_published_schema_matches_its_golden_copy() {
    for id in IDS {
        assert_eq!(shown(id), golden(id), "{id} differs from its golden copy");
    }
}

#[test]
fn every_golden_schema_names_a_document_that_compliance_site_publishes() {
    let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden/schemas");
    let mut names: Vec<String> = std::fs::read_dir(directory)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    let mut expected: Vec<String> = IDS
        .iter()
        .map(|id| format!("{}.json", id.replace('/', "-")))
        .collect();
    expected.sort();
    assert_eq!(names, expected);
}

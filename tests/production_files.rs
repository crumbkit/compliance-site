//! BASE-5 and BASE-21 over compliance-site's production code: every `.rs`
//! file under src/ except a file named `tests.rs` and the files under a
//! folder named `tests`.
//!
//! BASE-5: no production file reads the clock, because the crumbkit_clock
//! crate does. src/files.rs is the one production file that reaches the
//! file system, and the BASE-5 binding in rust-standards.toml lists exactly
//! that file. clippy.toml refuses each call outside its owner, but clippy
//! checks no call in code that an `expect(clippy::disallowed_methods)`
//! covers, so these tests also search the text of every production file.
//! src/lib.rs lifts that lint for test code alone with the one line
//! `TEST_CODE_ALLOWANCE`, which these tests require in its exact form.
//!
//! BASE-21: a production file has at most 1,000 lines, counting every line.

#![cfg(test)]
#![cfg_attr(test, allow(clippy::disallowed_methods, reason = "BASE-5: test code"))]

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

/// The line at the crate root that lets code compiled only for tests call
/// the methods that clippy.toml refuses (BASE-5).
const TEST_CODE_ALLOWANCE: &str =
    r#"#![cfg_attr(test, allow(clippy::disallowed_methods, reason = "BASE-5: test code"))]"#;

/// The most lines a production file may have (BASE-21).
const MAX_LINES: usize = 1_000;

/// Text that only code reading the clock holds.
const CLOCK_TEXTS: [&str; 5] = [
    "Instant::now",
    "SystemTime::now",
    "Timestamp::now",
    "ZonedDateTime::now",
    ".elapsed(",
];

/// Text that only code reaching the file system holds: the call forms of
/// the `std::fs` functions, of the constructors of `File`, `OpenOptions`
/// and tempfile's types, and of the `Path` methods that read the file
/// system and that no other type in compliance-site shares.
const FILE_SYSTEM_TEXTS: [&str; 30] = [
    "fs::read(",
    "fs::read_to_string(",
    "fs::read_dir(",
    "fs::read_link(",
    "fs::write(",
    "fs::copy(",
    "fs::create_dir(",
    "fs::create_dir_all(",
    "fs::remove_file(",
    "fs::remove_dir(",
    "fs::remove_dir_all(",
    "fs::rename(",
    "fs::hard_link(",
    "fs::metadata(",
    "fs::symlink_metadata(",
    "fs::canonicalize(",
    "fs::exists(",
    "fs::set_permissions(",
    "File::open(",
    "File::create(",
    "File::create_new(",
    "OpenOptions::new(",
    ".tempdir_in(",
    ".tempfile_in(",
    "tempfile::tempdir(",
    "tempfile::tempfile(",
    "NamedTempFile::new",
    "TempDir::new",
    ".try_exists(",
    ".canonicalize(",
];

/// The repository's root.
fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).to_path_buf()
}

/// Adds each production `.rs` file under `directory` to `files`, by its path
/// relative to the repository root, with its text.
fn collect(directory: &Path, files: &mut BTreeMap<String, String>) {
    let entries = std::fs::read_dir(directory)
        .unwrap_or_else(|error| panic!("{} is readable: {error}", directory.display()));
    for entry in entries {
        let path = entry.expect("a directory entry is readable").path();
        let name = path.file_name().unwrap_or_default();
        if path.is_dir() {
            if name != "tests" {
                collect(&path, files);
            }
        } else if path.extension().is_some_and(|extension| extension == "rs") && name != "tests.rs"
        {
            let text = std::fs::read_to_string(&path)
                .unwrap_or_else(|error| panic!("{} is readable: {error}", path.display()));
            let relative = path
                .strip_prefix(root())
                .expect("the file is in the repository");
            files.insert(relative.to_string_lossy().replace('\\', "/"), text);
        }
    }
}

/// Returns every production file with its text.
fn production_files() -> BTreeMap<String, String> {
    let mut files = BTreeMap::new();
    collect(&root().join("src"), &mut files);
    assert!(
        files.contains_key("src/lib.rs"),
        "the walk reaches src/lib.rs: {files:?}"
    );
    files
}

/// Returns the production files whose text holds one of `needles`.
fn files_holding(needles: &[&str]) -> BTreeSet<String> {
    production_files()
        .into_iter()
        .filter(|(_, text)| needles.iter().any(|needle| text.contains(needle)))
        .map(|(path, _)| path)
        .collect()
}

/// Returns the owners of the BASE-5 binding in rust-standards.toml.
fn base_5_owners() -> BTreeSet<String> {
    let text = std::fs::read_to_string(root().join("rust-standards.toml"))
        .expect("compliance-site commits rust-standards.toml");
    let map: toml::Table = toml::from_str(&text).expect("rust-standards.toml is TOML");
    let binding = map["binding"]
        .as_array()
        .expect("rust-standards.toml has bindings")
        .iter()
        .find(|binding| binding["rule"].as_str() == Some("BASE-5"))
        .expect("rust-standards.toml binds BASE-5");
    binding["owners"]
        .as_array()
        .expect("the BASE-5 binding lists its owners")
        .iter()
        .map(|owner| owner.as_str().expect("an owner is a path").to_owned())
        .collect()
}

#[test]
fn the_base_5_binding_lists_exactly_the_files_that_allow_an_effect() {
    let allowance = format!("reason = \"{}:", "BASE-5");
    let allowing: BTreeSet<String> = production_files()
        .into_iter()
        .filter(|(_, text)| {
            text.lines()
                .any(|line| line != TEST_CODE_ALLOWANCE && line.contains(&allowance))
        })
        .map(|(path, _)| path)
        .collect();

    assert_eq!(
        allowing,
        base_5_owners(),
        "BASE-5: a production file allows a file-system call only when the binding's owners list it"
    );
}

#[test]
fn only_src_lib_rs_lifts_the_effect_lint_and_only_for_test_code() {
    // rustfmt splits a long attribute over lines, so the search ignores
    // whitespace.
    let lifting = "allow(clippy::disallowed_methods";
    let lifts = |text: &str| {
        let compact: String = text.chars().filter(|c| !c.is_whitespace()).collect();
        compact.matches(lifting).count()
    };
    let files = production_files();
    let lifters: BTreeMap<&str, usize> = files
        .iter()
        .map(|(path, text)| (path.as_str(), lifts(text)))
        .filter(|(_, count)| *count > 0)
        .collect();

    assert_eq!(
        lifters,
        BTreeMap::from([("src/lib.rs", 1)]),
        "BASE-5: only the crate root lifts the lint, once, and only for test code"
    );
    assert!(
        files["src/lib.rs"]
            .lines()
            .any(|line| line == TEST_CODE_ALLOWANCE),
        "src/lib.rs lifts the lint with exactly {TEST_CODE_ALLOWANCE}"
    );
}

#[test]
fn no_production_file_reads_the_clock() {
    assert_eq!(
        files_holding(&CLOCK_TEXTS),
        BTreeSet::new(),
        "BASE-5: read the time through crumbkit_clock"
    );
}

#[test]
fn src_files_rs_is_the_one_production_file_that_reaches_the_file_system() {
    let callers = files_holding(&FILE_SYSTEM_TEXTS);

    assert_eq!(
        callers,
        BTreeSet::from(["src/files.rs".to_owned()]),
        "BASE-5: only src/files.rs reaches the file system"
    );
    assert!(callers.is_subset(&base_5_owners()));
}

#[test]
fn every_production_file_has_at_most_1000_lines() {
    let over: BTreeMap<String, usize> = production_files()
        .into_iter()
        .map(|(path, text)| (path, text.lines().count()))
        .filter(|(_, lines)| *lines > MAX_LINES)
        .collect();

    assert!(
        over.is_empty(),
        "BASE-21: these production files are over {MAX_LINES} lines; split each by responsibility: {over:?}"
    );
}

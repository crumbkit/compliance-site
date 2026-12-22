//! BASE-50: src/lock.rs is the one module that takes, waits on and
//! recovers a `std::sync` lock, and the BASE-50 binding in
//! rust-standards.toml lists exactly the files that do.
//!
//! clippy.toml refuses the lock, wait and poison methods outside src/lock.rs,
//! but clippy checks no call in code that an
//! `expect(clippy::disallowed_methods)` covers, and several test files carry
//! a file-wide one. So the second test here also searches the text of every
//! Rust file under src/ and tests/.

#![cfg(test)]
#![expect(
    clippy::disallowed_methods,
    reason = "BASE-5: the tests read the text of each Rust file and of rust-standards.toml"
)]

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// The repository's root.
fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).to_path_buf()
}

/// Returns the files under `directory`, relative to the repository root,
/// whose text `matches` accepts.
fn files_whose_text(directory: &Path, matches: &dyn Fn(&str) -> bool) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    let entries = std::fs::read_dir(directory)
        .unwrap_or_else(|error| panic!("{} is readable: {error}", directory.display()));
    for entry in entries {
        let path = entry.expect("a directory entry is readable").path();
        if path.is_dir() {
            found.extend(files_whose_text(&path, matches));
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            let text = std::fs::read_to_string(&path)
                .unwrap_or_else(|error| panic!("{} is readable: {error}", path.display()));
            if matches(&text) {
                let relative = path
                    .strip_prefix(root())
                    .expect("the file is in the repository");
                found.insert(relative.to_string_lossy().replace('\\', "/"));
            }
        }
    }
    found
}

/// Returns the files under src/ and tests/ whose text `matches` accepts.
fn source_files_whose_text(matches: &dyn Fn(&str) -> bool) -> BTreeSet<String> {
    let mut files = files_whose_text(&root().join("src"), matches);
    files.extend(files_whose_text(&root().join("tests"), matches));
    files
}

/// Text that only code taking, waiting on or recovering a `std::sync` lock
/// holds: the names of the poison and guard types and of the read-write
/// lock, the path forms of the refused methods of the mutual-exclusion lock
/// and the condition variable, and the call forms of the refused methods
/// that no other type in compliance-site has. Each is split with `concat!`
/// so that this file's own text does not hold it.
const LOCK_TEXTS: [&str; 16] = [
    concat!("Poison", "Error"),
    concat!("Lock", "Result"),
    concat!("Mutex", "Guard"),
    concat!("Rw", "Lock"),
    concat!("Mutex::", "lock"),
    concat!("Mutex::", "try_lock"),
    concat!("Mutex::", "into_inner"),
    concat!("Mutex::", "get_mut"),
    concat!("Mutex::", "clear_poison"),
    concat!("Condvar::", "wait"),
    concat!(".", "lock()"),
    concat!(".", "clear_poison("),
    concat!(".", "try_read("),
    concat!(".", "try_write("),
    concat!(".", "wait_while("),
    concat!(".", "wait_timeout_while("),
];

/// The texts of refused lock calls that other types share, such as a
/// file's `try_lock` and its error type, which src/compliance/fetch.rs uses
/// for the fetch's file lock, and a parsed value's `into_inner`. The test
/// looks for them only in a file that names the mutual-exclusion lock or
/// the condition variable.
const SHARED_LOCK_TEXTS: [&str; 6] = [
    concat!("TryLock", "Error"),
    concat!(".", "try_lock("),
    concat!(".", "wait("),
    concat!(".", "wait_timeout("),
    concat!(".", "into_inner()"),
    concat!(".", "get_mut()"),
];

/// Whether `text` holds the text of a call that takes, waits on or
/// recovers a `std::sync` lock.
fn calls_a_lock_method(text: &str) -> bool {
    let names_a_lock = text.contains(concat!("Mu", "tex")) || text.contains(concat!("Cond", "var"));
    LOCK_TEXTS.iter().any(|needle| text.contains(needle))
        || (names_a_lock && SHARED_LOCK_TEXTS.iter().any(|needle| text.contains(needle)))
}

/// Returns the owners of the BASE-50 binding in rust-standards.toml.
fn base_50_owners() -> BTreeSet<String> {
    let text = std::fs::read_to_string(root().join("rust-standards.toml"))
        .expect("compliance-site commits rust-standards.toml");
    let map: toml::Table = toml::from_str(&text).expect("rust-standards.toml is TOML");
    let binding = map["binding"]
        .as_array()
        .expect("rust-standards.toml has bindings")
        .iter()
        .find(|binding| binding["rule"].as_str() == Some("BASE-50"))
        .expect("rust-standards.toml binds BASE-50");
    binding["owners"]
        .as_array()
        .expect("the BASE-50 binding lists its owners")
        .iter()
        .map(|owner| owner.as_str().expect("an owner is a path").to_owned())
        .collect()
}

#[test]
fn the_base_50_binding_lists_exactly_the_files_that_allow_a_lock_method() {
    let allowance = format!("reason = \"{}:", "BASE-50");

    assert_eq!(
        source_files_whose_text(&|text| text.contains(&allowance)),
        base_50_owners(),
        "BASE-50: a file allows a lock method only when the binding's owners list it"
    );
}

#[test]
fn the_base_50_binding_lists_exactly_the_files_that_call_a_lock_method() {
    assert_eq!(
        source_files_whose_text(&calls_a_lock_method),
        base_50_owners(),
        "BASE-50: a file takes, waits on or recovers a std::sync lock only when the binding's owners list it"
    );
}

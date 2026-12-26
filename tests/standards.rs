//! KIT-7: crumbkit-standards.toml adopts the profile of each crumbkit crate
//! that compliance-site names as a normal or build dependency, and no
//! other. Its `standards.version` is the version Cargo.lock holds of each of
//! those crates, so a crumbkit upgrade fails here until the map, and its
//! index, move with it.
//!
//! The index of the TypeScript standards is written at the commit that
//! ui/typescript-standards.toml adopts, and the index of the Rust standards
//! at the commit of the shared lane that CI calls.

#![cfg(test)]
#![expect(
    clippy::disallowed_methods,
    reason = "BASE-5: the tests read the adoption maps and Cargo.lock"
)]

use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::{Value, json};

/// The crumbkit crates that have a profile at crumbkit 0.9.2. A crumbkit
/// crate outside this list, such as crumbkit-starmap, has no rules for
/// compliance-site to adopt.
const PROFILED_CRATES: [&str; 5] = [
    "crumbkit",
    "crumbkit-durable",
    "crumbkit-process",
    "crumbkit-skills",
    "crumbkit-usage",
];

/// The repository's root.
fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).to_path_buf()
}

/// Returns the `profiles` that crumbkit-standards.toml adopts, sorted.
fn adopted_profiles() -> Vec<String> {
    let text = std::fs::read_to_string(root().join("crumbkit-standards.toml"))
        .expect("KIT-7: compliance-site commits crumbkit-standards.toml");
    let line = text
        .lines()
        .find(|line| line.starts_with("profiles = ["))
        .expect("crumbkit-standards.toml gives `profiles` on one line");
    let mut profiles: Vec<String> = line
        .split('"')
        .skip(1)
        .step_by(2)
        .map(str::to_owned)
        .collect();
    profiles.sort();
    profiles
}

/// Returns `cargo metadata --format-version 1 --no-deps --offline` for the
/// package.
fn package_metadata() -> Value {
    let cargo = env!("CARGO");
    #[expect(
        clippy::disallowed_methods,
        reason = "KIT-7's check reads the package's dependencies from cargo metadata"
    )]
    let output = Command::new(cargo)
        .args([
            "metadata",
            "--format-version",
            "1",
            "--no-deps",
            "--offline",
        ])
        .current_dir(root())
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    serde_json::from_slice(&output.stdout).unwrap()
}

/// Returns each crumbkit crate with a profile that a package of `metadata`
/// names as a normal or build dependency, sorted: the crates whose profiles
/// KIT-7 asks compliance-site to adopt. A dev-dependency such as
/// crumbkit-test needs none.
fn crumbkit_dependencies(metadata: &Value) -> Vec<String> {
    let mut crates: Vec<String> = metadata["packages"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|package| package["dependencies"].as_array().unwrap())
        .filter(|dependency| dependency["kind"].is_null() || dependency["kind"] == "build")
        .filter_map(|dependency| dependency["name"].as_str())
        .filter(|name| PROFILED_CRATES.contains(name))
        .map(str::to_owned)
        .collect();
    crates.sort();
    crates.dedup();
    crates
}

#[test]
fn crumbkit_standards_toml_adopts_the_profile_of_each_crumbkit_crate_compliance_site_uses() {
    assert_eq!(
        adopted_profiles(),
        crumbkit_dependencies(&package_metadata()),
        "KIT-7: crumbkit-standards.toml's `profiles` names each crumbkit crate \
         with a profile that Cargo.toml names as a normal or build dependency"
    );
}

#[test]
fn the_kit_7_check_counts_only_crumbkit_crates_with_a_profile_and_admits_each_kind_it_needs() {
    let metadata = json!({"packages": [
        {"dependencies": [
            {"name": "crumbkit", "kind": null},
            {"name": "crumbkit-starmap", "kind": null},
            {"name": "crumbkit-test", "kind": "dev"},
        ]},
        {"dependencies": [
            {"name": "crumbkit-durable", "kind": "build"},
            {"name": "crumbkit-process", "kind": null},
            {"name": "crumbkit-process", "kind": null},
            {"name": "serde", "kind": null},
        ]},
    ]});
    assert_eq!(
        crumbkit_dependencies(&metadata),
        ["crumbkit", "crumbkit-durable", "crumbkit-process"]
    );
}

/// Returns crumbkit-standards.toml's `standards.version`.
fn adopted_version() -> String {
    let text = std::fs::read_to_string(root().join("crumbkit-standards.toml")).unwrap();
    let map: toml::Table = toml::from_str(&text).unwrap();
    map["standards"]["version"].as_str().unwrap().to_owned()
}

#[test]
fn the_typescript_index_is_written_at_the_commit_that_the_map_adopts() {
    let read = |file: &str| -> toml::Table {
        toml::from_str(&std::fs::read_to_string(root().join(file)).unwrap()).unwrap()
    };
    assert_eq!(
        read("standards/typescript-standards.toml")["commit"],
        read("ui/typescript-standards.toml")["standards"]["commit"],
        "write the index again with trew's scripts/write-index at the map's standards.commit"
    );
}

/// The shared lane's `debug profile` and `rebuild` steps check BASE-59 and
/// BASE-60, so the `lane` job in ci.yml runs the commit of the Rust
/// standards that the index is written at, the index lists both rules, and
/// the map's `lane-commit` decision names the same commit.
#[test]
fn the_lane_runs_the_rust_standards_commit_that_the_index_and_the_lane_commit_decision_name() {
    let read = |file: &str| -> toml::Table {
        toml::from_str(&std::fs::read_to_string(root().join(file)).unwrap()).unwrap()
    };
    let workflow = std::fs::read_to_string(root().join(".github/workflows/ci.yml")).unwrap();
    let lane_commit = workflow
        .lines()
        .find_map(|line| {
            line.trim()
                .strip_prefix("uses: crumbkit/rust-standards/.github/workflows/rust-lane.yml@")
        })
        .expect("the `lane` job calls the shared lane");
    let index = read("standards/rust-standards.toml");
    assert_eq!(
        index["commit"].as_str(),
        Some(lane_commit),
        "write the index again with trew's scripts/write-index at the lane's commit"
    );
    for rule in ["BASE-59", "BASE-60"] {
        assert!(index["rules"].get(rule).is_some(), "the index lists {rule}");
    }
    let map = read("rust-standards.toml");
    let requirement = map["decision"]
        .as_array()
        .unwrap()
        .iter()
        .find(|decision| decision["id"].as_str() == Some("lane-commit"))
        .and_then(|decision| decision["requirement"].as_str())
        .expect("rust-standards.toml has a `lane-commit` decision");
    assert!(
        requirement.contains(&format!("commit {lane_commit},")),
        "the `lane-commit` decision names {lane_commit}: {requirement}"
    );
}

/// Returns, for each crate of `crates`, each version that the Cargo.lock
/// text `lock` holds of it, as `(crate, version)` in the lock's order, and
/// `(crate, "none")` for a crate the lock does not hold.
fn locked_versions(lock: &str, crates: &[String]) -> Vec<(String, String)> {
    let lock: toml::Table = toml::from_str(lock).unwrap();
    let packages = lock["package"].as_array().unwrap();
    crates
        .iter()
        .flat_map(|name| {
            let versions: Vec<(String, String)> = packages
                .iter()
                .filter(|package| package["name"].as_str() == Some(name.as_str()))
                .map(|package| {
                    (
                        name.clone(),
                        package["version"].as_str().unwrap().to_owned(),
                    )
                })
                .collect();
            if versions.is_empty() {
                vec![(name.clone(), "none".to_owned())]
            } else {
                versions
            }
        })
        .collect()
}

/// Returns each `(crate, version)` of `locked` whose version is not
/// `adopted`.
fn off_version(locked: &[(String, String)], adopted: &str) -> Vec<(String, String)> {
    locked
        .iter()
        .filter(|(_, version)| version != adopted)
        .cloned()
        .collect()
}

#[test]
fn cargo_lock_holds_each_adopted_crumbkit_crate_at_the_maps_standards_version() {
    let crates = crumbkit_dependencies(&package_metadata());
    let lock = std::fs::read_to_string(root().join("Cargo.lock")).unwrap();
    let adopted = adopted_version();
    let off = off_version(&locked_versions(&lock, &crates), &adopted);
    assert!(
        off.is_empty(),
        "crumbkit-standards.toml's standards.version is {adopted}, and Cargo.lock holds \
         {off:?}; move standards.version, its commit and standards/crumbkit.toml with the \
         crumbkit release"
    );
}

#[test]
fn the_version_check_refuses_a_lock_that_moved_past_the_map_and_admits_one_at_it() {
    let crates = ["crumbkit".to_owned(), "crumbkit-process".to_owned()];
    let at = r#"
[[package]]
name = "crumbkit"
version = "0.6.5"

[[package]]
name = "crumbkit-process"
version = "0.6.5"

[[package]]
name = "crumbkit-starmap"
version = "0.4.2"
"#;
    assert_eq!(
        off_version(&locked_versions(at, &crates), "0.6.5"),
        Vec::<(String, String)>::new()
    );
    let moved = at.replacen("0.6.5", "0.6.6", 1);
    assert_eq!(
        off_version(&locked_versions(&moved, &crates), "0.6.5"),
        [("crumbkit".to_owned(), "0.6.6".to_owned())]
    );
    let missing = r#"
[[package]]
name = "crumbkit"
version = "0.6.5"
"#;
    assert_eq!(
        off_version(&locked_versions(missing, &crates), "0.6.5"),
        [("crumbkit-process".to_owned(), "none".to_owned())]
    );
}

/// Returns the version that each `cargo install cargo-crumbkit --version
/// <version>` step of the CI workflow `text` installs, in order, whether
/// the step's `run:` starts its list item or follows a `name:`.
fn installed_cargo_crumbkit(text: &str) -> Vec<String> {
    text.lines()
        .map(|line| line.trim().trim_start_matches("- "))
        .filter_map(|line| line.strip_prefix("run: cargo install cargo-crumbkit --version "))
        .filter_map(|rest| rest.split_whitespace().next())
        .map(str::to_owned)
        .collect()
}

#[test]
fn ci_installs_the_cargo_crumbkit_of_the_adopted_crumbkit_release() {
    let ci = std::fs::read_to_string(root().join(".github/workflows/ci.yml")).unwrap();
    assert_eq!(
        installed_cargo_crumbkit(&ci),
        [adopted_version()],
        "ci.yml installs cargo-crumbkit once, at crumbkit-standards.toml's standards.version"
    );
}

#[test]
fn the_install_check_reads_each_cargo_crumbkit_install_step() {
    let ci = [
        "      - run: cargo install cargo-crumbkit --version 0.6.19 --locked",
        "      - name: install cargo-crumbkit",
        "        run: cargo install cargo-crumbkit --version 0.6.5 --locked",
        "        run: cargo install cargo-nextest --version 0.9.140",
    ]
    .join("\n");
    assert_eq!(installed_cargo_crumbkit(&ci), ["0.6.19", "0.6.5"]);
}

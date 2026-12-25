//! The pinned standards through the binary: `compliance-site fetch` asks a
//! fake `gh` on `PATH` for the newest version of each pinned standard whose
//! source the config names and writes `standards.fetch.json`, and
//! `compliance-site build` puts them in the document with no `gh` at all.
//!
//! Each test says what gh answers, and the fake gh refuses any other
//! question, so no test reaches the network. The fake gh is a shell script,
//! so these tests run on Unix alone.

#![cfg(test)]
#![cfg(unix)]
#![expect(
    clippy::disallowed_methods,
    reason = "BASE-5: the tests start the binary and write gh's answers and the reports into a temporary directory"
)]

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

use serde_json::{Value, json};

/// The newest commit of a standard without releases.
const HEAD: &str = "ffffffffffffffffffffffffffffffffffffffff";

/// What GitHub answers for a repository that is gone or not visible.
const NOT_FOUND: &str = "gh: Not Found (HTTP 404)\n";

/// Returns the path of `relative` in the repository.
fn here(relative: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(relative)
}

/// The words of the question for the releases of `source`.
fn releases(source: &str) -> String {
    format!(
        "api --paginate repos/{source}/releases?per_page=100 --jq .[] | select(.draft | not) | {{tag_name, published_at, prerelease}}"
    )
}

/// The words of the question for the newest commit of `source`.
fn main_commit(source: &str) -> String {
    format!("api repos/{source}/commits/main --jq .sha")
}

/// The words of the question for the commits of `source` that touch
/// `profiles/` and are no merge.
fn profile_commits(source: &str) -> String {
    format!(
        "api --paginate repos/{source}/commits?sha={HEAD}&path=profiles&per_page=100 --jq .[] | select((.parents | length) < 2) | .sha"
    )
}

/// The words of the question for the commits of `source` after `base`.
fn commits_after(source: &str, base: &str) -> String {
    format!(
        "api --paginate repos/{source}/compare/{base}...{HEAD}?per_page=100 --jq {{status, total_commits, commits: [.commits[].sha]}}"
    )
}

/// One entry of a report's list `standards`.
fn pin(standard: &str, source: &str, version: &str, commit: &str) -> Value {
    json!({"standard": standard, "source": source, "version": version, "commit": commit})
}

/// Repositories whose reports are files, and what gh answers.
struct Place {
    root: tempfile::TempDir,
    answers: String,
    answered: usize,
}

impl Place {
    /// A place with a repository `acme/<name>` for each of `pins`, whose
    /// report has the list `standards` it gives, or none for `None`. Its v3
    /// config lists every source that a test asks gh about.
    fn new(pins: &[(&str, Option<Value>)]) -> Self {
        Self::configured(
            3,
            "acme/controls",
            &[
                "acme/crumbs",
                "acme/rust-standards",
                "acme/gone",
                "acme/lost",
            ],
            pins,
        )
    }

    /// The same place with a config of `version` whose `[imposed] from` is
    /// `from` and whose `[standards] sources` is `sources`, left out when that
    /// is empty.
    fn configured(
        version: u8,
        from: &str,
        sources: &[&str],
        pins: &[(&str, Option<Value>)],
    ) -> Self {
        let root = tempfile::tempdir().unwrap();
        let mut config = format!(
            "schema = \"compliance-site/config/v{version}\"\ntitle = \"Compliance\"\n\n[imposed]\nname = \"acme\"\nfrom = \"{from}\"\n"
        );
        if !sources.is_empty() {
            write!(config, "\n[standards]\nsources = {sources:?}\n").unwrap();
        }
        let kind = if version == 1 {
            ""
        } else {
            "kind = \"library\"\n"
        };
        let report: Value = serde_json::from_slice(
            &std::fs::read(here("tests/fixtures/trew/report.json")).unwrap(),
        )
        .unwrap();
        for (name, standards) in pins {
            write!(
                config,
                "\n[[repositories]]\nname = \"acme/{name}\"\n{kind}source = {{ kind = \"path\", path = \"{name}.json\" }}\n"
            )
            .unwrap();
            let mut report = report.clone();
            report["repository"]["name"] = json!(format!("acme/{name}"));
            let object = report.as_object_mut().unwrap();
            object.remove("standards");
            if let Some(standards) = standards {
                object.insert("standards".to_owned(), standards.clone());
            }
            std::fs::write(root.path().join(format!("{name}.json")), report.to_string()).unwrap();
        }
        std::fs::write(root.path().join("compliance.toml"), config).unwrap();
        std::fs::create_dir(root.path().join("reports")).unwrap();
        std::fs::create_dir(root.path().join("answers")).unwrap();
        let mut place = Self {
            root,
            answers: String::new(),
            answered: 0,
        };
        place.answer("--version", 0, "gh version 2.80.0 (2026-01-01)\n");
        place
    }

    /// Makes gh answer `words` with `text` on standard output, or on
    /// standard error with the exit code `code` when that is not 0.
    fn answer(&mut self, words: &str, code: i32, text: &str) {
        self.answered += 1;
        let file = format!("{}.txt", self.answered);
        writeln!(self.answers, "{words}\t{code}\t{file}").unwrap();
        let answers = self.root.path().join("answers");
        std::fs::write(answers.join(file), text).unwrap();
        std::fs::write(answers.join("answers.tsv"), &self.answers).unwrap();
    }

    /// Runs the binary with `args`, with the fake gh on `PATH` when
    /// `with_gh` is true and an empty directory otherwise.
    fn run(&self, args: &[&str], with_gh: bool) -> Output {
        let path = if with_gh {
            format!("{}:/usr/bin:/bin", here("tests/fixtures/gh/bin").display())
        } else {
            let empty = self.root.path().join("empty-bin");
            std::fs::create_dir_all(&empty).unwrap();
            empty.display().to_string()
        };
        Command::new(env!("CARGO_BIN_EXE_compliance-site"))
            .args(args)
            .current_dir(self.root.path())
            .env_clear()
            .env("PATH", path)
            .env("XDG_STATE_HOME", self.root.path().join("state"))
            .env("GH_ANSWERS", self.root.path().join("answers"))
            .env("GH_LOG", self.root.path().join("gh.log"))
            .stdin(Stdio::null())
            .output()
            .unwrap()
    }

    /// Fetches, checks that the fetch succeeds, and returns the record.
    fn fetch(&self, with_gh: bool) -> Value {
        self.fetched(with_gh).0
    }

    /// Fetches, checks that the fetch succeeds, and returns the record and
    /// what the fetch printed on standard error.
    fn fetched(&self, with_gh: bool) -> (Value, String) {
        let output = self.run(
            &[
                "fetch",
                "--config",
                "compliance.toml",
                "--reports",
                "reports",
            ],
            with_gh,
        );
        assert!(output.status.success(), "{output:?}");
        let text = std::fs::read_to_string(self.record()).unwrap();
        (
            serde_json::from_str(&text).unwrap(),
            String::from_utf8(output.stderr).unwrap(),
        )
    }

    /// Builds with no gh, checks that the build succeeds, and returns the
    /// document's data.
    fn build(&self) -> Value {
        let output = self.run(
            &[
                "build",
                "--config",
                "compliance.toml",
                "--reports",
                "reports",
                "--built-at",
                "2026-12-06T13:00:00Z",
                "--json",
                "--full",
            ],
            false,
        );
        assert!(output.status.success(), "{output:?}");
        let document: Value = serde_json::from_slice(&output.stdout).unwrap();
        document["data"].clone()
    }

    /// The path of the standards record.
    fn record(&self) -> PathBuf {
        self.root.path().join("reports/standards.fetch.json")
    }

    /// The questions that gh was asked, without the check of its version.
    fn questions(&self) -> Vec<String> {
        std::fs::read_to_string(self.root.path().join("gh.log"))
            .unwrap_or_default()
            .lines()
            .filter(|line| *line != "--version")
            .map(str::to_owned)
            .collect()
    }
}

/// One release as gh prints it.
fn release(tag: &str, day: u8, prerelease: bool) -> String {
    json!({
        "tag_name": tag,
        "published_at": format!("2026-12-{day:02}T00:00:00Z"),
        "prerelease": prerelease,
    })
    .to_string()
        + "\n"
}

/// One page of a comparison that counts `total` commits and holds `commits`.
fn page(status: &str, total: usize, commits: &[&str]) -> String {
    json!({"status": status, "total_commits": total, "commits": commits}).to_string() + "\n"
}

/// The pins of `document`'s repository at `index`, each its version and how
/// far it is behind.
fn behind(document: &Value, index: usize) -> Vec<(Value, Value)> {
    document["repositories"][index]["standards"]
        .as_array()
        .unwrap()
        .iter()
        .map(|pin| (pin["version"].clone(), pin["behind"].clone()))
        .collect()
}

#[test]
fn a_standard_with_releases_is_judged_by_them_and_asked_about_once() {
    let mut place = Place::new(&[
        (
            "app",
            Some(json!([pin("crumbs", "acme/crumbs", "1.0.0", "1234567")])),
        ),
        (
            "api",
            Some(json!([pin("crumbs", "Acme/Crumbs", "1.2.0", "89abcde")])),
        ),
    ]);
    // gh prints the pages of the list one after another.
    let list = release("v1.3.0-rc.1", 5, true)
        + &release("v1.2.0", 4, false)
        + &release("v1.1.0", 3, false)
        + &release("v1.0.0", 2, false);
    place.answer(&releases("acme/crumbs"), 0, &list);
    let record = place.fetch(true);
    assert_eq!(record["schema"], "compliance-site/standards/v1");
    assert_eq!(
        record["sources"],
        json!([{
            "source": "acme/crumbs",
            "newest": {"by": "release", "name": "1.2.0"},
            "pins": [
                {"version": "1.0.0", "commit": "1234567", "behind": 2},
                {"version": "1.2.0", "commit": "89abcde", "behind": 0},
            ],
        }])
    );
    assert_eq!(place.questions(), [releases("acme/crumbs")]);

    let document = place.build();
    assert_eq!(behind(&document, 0), [(json!("1.0.0"), json!(2))]);
    assert_eq!(behind(&document, 1), [(json!("1.2.0"), json!(0))]);
    for standard in document["standards"].as_array().unwrap() {
        assert_eq!(standard["newest"]["name"], "1.2.0");
    }
    assert_eq!(document.get("warnings"), None);
}

#[test]
fn a_standard_without_releases_counts_the_commits_to_profiles_that_are_no_merge() {
    let source = "acme/rust-standards";
    let mut place = Place::new(&[
        (
            "app",
            Some(json!([pin("rust-standards", source, "draft", "1234567")])),
        ),
        (
            "api",
            Some(json!([pin("rust-standards", source, "0.1.0", "1234567")])),
        ),
        (
            "web",
            Some(json!([pin("rust-standards", source, "draft", &HEAD[..7])])),
        ),
    ]);
    place.answer(&releases(source), 0, "");
    place.answer(&main_commit(source), 0, &format!("{HEAD}\n"));
    // `old` came before the pin. `merge` is not in the list, because gh
    // leaves a commit with two parents out.
    place.answer(
        &profile_commits(source),
        0,
        &format!("{HEAD}\nrule-b\nrule-a\nold\n"),
    );
    // Two pages of one comparison, with a merge and a change to a document.
    place.answer(
        &commits_after(source, "1234567"),
        0,
        &(page("ahead", 5, &["rule-a", "readme", "rule-b"]) + &page("ahead", 5, &["merge", HEAD])),
    );
    let record = place.fetch(true);
    assert_eq!(
        record["sources"],
        json!([{
            "source": source,
            "newest": {"by": "commit", "name": HEAD},
            "pins": [
                {"version": "0.1.0", "commit": "1234567", "behind": 3},
                {"version": "draft", "commit": "1234567", "behind": 3},
                {"version": "draft", "commit": "fffffff", "behind": 0},
            ],
        }])
    );
    // One commit under two version names is one pin, and the newest commit
    // needs no comparison.
    assert_eq!(
        place.questions(),
        [
            releases(source),
            main_commit(source),
            profile_commits(source),
            commits_after(source, "1234567"),
        ]
    );

    let document = place.build();
    assert_eq!(behind(&document, 0), [(json!("draft"), json!(3))]);
    assert_eq!(behind(&document, 1), [(json!("0.1.0"), json!(3))]);
    assert_eq!(behind(&document, 2), [(json!("draft"), json!(0))]);
    assert_eq!(document["standards"].as_array().unwrap().len(), 1);
}

#[test]
fn a_comparison_that_fails_or_lacks_a_page_never_says_how_far_a_pin_is_behind() {
    let source = "acme/rust-standards";
    let mut place = Place::new(&[(
        "app",
        Some(json!([
            pin("rust-standards", source, "refused", "1111111"),
            pin("rust-standards", source, "off main", "2222222"),
            pin("rust-standards", source, "short", "3333333"),
        ])),
    )]);
    place.answer(&releases(source), 0, "");
    place.answer(&main_commit(source), 0, &format!("{HEAD}\n"));
    place.answer(&profile_commits(source), 0, &format!("{HEAD}\n"));
    place.answer(&commits_after(source, "1111111"), 1, NOT_FOUND);
    place.answer(
        &commits_after(source, "2222222"),
        0,
        &page("diverged", 1, &[HEAD]),
    );
    place.answer(
        &commits_after(source, "3333333"),
        0,
        &page("ahead", 300, &[HEAD]),
    );
    let record = place.fetch(true);
    for pin in record["sources"][0]["pins"].as_array().unwrap() {
        assert_eq!(pin["behind"], Value::Null, "{pin}");
    }

    let document = place.build();
    for (version, behind) in behind(&document, 0) {
        assert_eq!(behind, Value::Null, "{version}");
    }
    assert_eq!(document["standards"][0]["newest"]["name"], HEAD);
    let warnings = document["warnings"].as_array().unwrap();
    assert_eq!(warnings.len(), 1, "{warnings:?}");
}

#[test]
fn a_source_that_answers_404_leaves_its_newest_unknown_with_one_warning() {
    let mut place = Place::new(&[
        (
            "app",
            Some(json!([
                pin("crumbs", "acme/crumbs", "1.0.0", "1234567"),
                pin("gone", "acme/gone", "1.0.0", "1234567"),
                pin("lost", "acme/lost", "1.0.0", "1234567"),
            ])),
        ),
        (
            "api",
            Some(json!([pin("gone", "acme/gone", "1.0.0", "1234567")])),
        ),
    ]);
    place.answer(&releases("acme/crumbs"), 0, &release("v1.0.0", 2, false));
    place.answer(&releases("acme/gone"), 1, NOT_FOUND);
    // GitHub answers the list of releases and then refuses the commit.
    place.answer(&releases("acme/lost"), 0, "");
    place.answer(&main_commit("acme/lost"), 1, NOT_FOUND);
    let record = place.fetch(true);
    let sources = record["sources"].as_array().unwrap();
    assert_eq!(sources[0]["newest"]["name"], "1.0.0");
    for source in &sources[1..] {
        assert_eq!(source["newest"], Value::Null, "{source}");
    }

    let document = place.build();
    let [warning] = &document["warnings"].as_array().unwrap()[..] else {
        panic!("{}", document["warnings"]);
    };
    assert_eq!(
        warning["code"],
        "compliance-site::compliance::newest_unknown"
    );
    assert_eq!(warning["reports"], json!(["acme/app", "acme/api"]));
    assert!(
        warning["message"]
            .as_str()
            .unwrap()
            .contains("acme/gone, acme/lost"),
        "{warning}"
    );
}

#[test]
fn an_answer_that_is_no_list_of_releases_leaves_the_newest_unknown() {
    let mut place = Place::new(&[(
        "app",
        Some(json!([pin("crumbs", "acme/crumbs", "1.0.0", "1234567")])),
    )]);
    place.answer(&releases("acme/crumbs"), 0, "<html>\n");
    let record = place.fetch(true);
    assert_eq!(record["sources"][0]["newest"], Value::Null);
}

#[test]
fn a_fetch_of_files_alone_succeeds_without_gh_and_leaves_the_newest_unknown() {
    let place = Place::new(&[(
        "app",
        Some(json!([pin("crumbs", "acme/crumbs", "1.0.0", "1234567")])),
    )]);
    let record = place.fetch(false);
    assert_eq!(record["sources"][0]["newest"], Value::Null);
}

#[test]
fn a_report_with_no_askable_pin_asks_github_nothing() {
    let place = Place::new(&[
        ("app", None),
        ("api", Some(json!([]))),
        (
            "web",
            Some(json!([
                {"standard": "a", "source": null, "version": "1.0.0", "commit": "1234567"},
                {"standard": "b", "source": "acme/b", "version": null, "commit": null},
            ])),
        ),
    ]);
    let record = place.fetch(true);
    assert_eq!(record["sources"], json!([]));
    assert!(
        !place.root.path().join("gh.log").exists(),
        "gh is not started"
    );

    let document = place.build();
    assert_eq!(document["repositories"][0]["standards"], Value::Null);
    assert_eq!(document["repositories"][1]["standards"], json!([]));
    assert_eq!(behind(&document, 2).len(), 2);
    assert_eq!(document.get("warnings"), None);
}

#[test]
fn a_missing_record_leaves_the_newest_unknown_and_the_next_fetch_replaces_an_old_one() {
    let mut place = Place::new(&[(
        "app",
        Some(json!([pin("crumbs", "acme/crumbs", "1.0.0", "1234567")])),
    )]);
    place.answer(&releases("acme/crumbs"), 0, &release("v1.0.0", 2, false));
    place.fetch(true);
    std::fs::remove_file(place.record()).unwrap();
    let document = place.build();
    assert_eq!(document["standards"][0]["newest"], Value::Null);
    assert_eq!(document["warnings"].as_array().unwrap().len(), 1);

    std::fs::write(place.record(), "an old record\n").unwrap();
    assert_eq!(
        place.build()["warnings"].as_array().unwrap().len(),
        1,
        "a record that cannot be read fails no build"
    );
    let record = place.fetch(true);
    assert_eq!(record["sources"][0]["newest"]["name"], "1.0.0");
    assert_eq!(place.build().get("warnings"), None);
}

#[test]
fn a_record_that_cannot_be_read_builds_the_document_of_a_missing_one() {
    let mut place = Place::new(&one_pin());
    place.answer(&releases("acme/crumbs"), 0, &release("v1.0.0", 2, false));
    let record = place.fetch(true);
    assert_eq!(place.build()["standards"][0]["newest"]["name"], "1.0.0");
    std::fs::remove_file(place.record()).unwrap();
    let missing = place.build();
    assert_eq!(missing["standards"][0]["newest"], Value::Null);
    assert_eq!(behind(&missing, 0), [(json!("1.0.0"), Value::Null)]);

    let mut another_schema = record;
    another_schema["schema"] = json!("compliance-site/standards/v2");
    for text in [
        "no JSON\n",
        "{\"schema\": \"compliance-site/standards/v1\"}\n",
        &another_schema.to_string(),
    ] {
        std::fs::write(place.record(), text).unwrap();
        assert_eq!(place.build(), missing, "{text}");
    }
}

/// The one repository `acme/app`, which pins `acme/crumbs` 1.0.0.
fn one_pin() -> [(&'static str, Option<Value>); 1] {
    [(
        "app",
        Some(json!([pin("crumbs", "acme/crumbs", "1.0.0", "1234567")])),
    )]
}

#[test]
fn a_source_the_config_does_not_name_causes_no_gh_call_and_is_named_once() {
    // `acme/app` is one of `[[repositories]]`, which names no source.
    let own = pin("app", "acme/app", "1.0.0", "1234567");
    let place = Place::configured(
        3,
        "acme/controls",
        &["acme/other"],
        &[
            (
                "app",
                Some(json!([
                    pin("crumbs", "acme/crumbs", "1.0.0", "1234567"),
                    own
                ])),
            ),
            (
                "api",
                Some(json!([pin("crumbs", "Acme/Crumbs", "1.0.0", "1234567")])),
            ),
        ],
    );
    let (record, printed) = place.fetched(true);
    assert!(
        !place.root.path().join("gh.log").exists(),
        "gh is not started"
    );
    let pins = json!([{"version": "1.0.0", "commit": "1234567", "behind": null}]);
    assert_eq!(
        record["sources"],
        json!([
            {"source": "acme/app", "newest": null, "pins": pins},
            {"source": "acme/crumbs", "newest": null, "pins": pins},
        ])
    );
    assert_eq!(
        printed,
        "note: the fetch asked GitHub nothing about these sources of pinned standards, because the config does not name them: acme/app, acme/crumbs. A compliance-site/config/v3 file names a source in [standards] sources.\n"
    );

    let document = place.build();
    assert_eq!(behind(&document, 0), vec![(json!("1.0.0"), Value::Null); 2]);
    for standard in document["standards"].as_array().unwrap() {
        assert_eq!(standard["newest"], Value::Null, "{standard}");
    }
}

#[test]
fn a_named_source_is_asked_beside_one_that_is_not() {
    let mut place = Place::configured(
        3,
        "acme/controls",
        &["ACME/crumbs"],
        &[(
            "app",
            Some(json!([
                pin("crumbs", "acme/Crumbs", "1.0.0", "1234567"),
                pin("else", "acme/else", "1.0.0", "1234567"),
            ])),
        )],
    );
    place.answer(&releases("acme/Crumbs"), 0, &release("v1.0.0", 2, false));
    let (record, printed) = place.fetched(true);
    assert_eq!(place.questions(), [releases("acme/Crumbs")]);
    assert_eq!(record["sources"][0]["newest"]["name"], "1.0.0");
    assert_eq!(record["sources"][1]["newest"], Value::Null);
    assert!(printed.contains("name them: acme/else. "), "{printed}");
}

#[test]
fn the_imposed_sets_repository_is_asked_under_each_config_version() {
    for version in [1, 2, 3] {
        let mut place = Place::configured(version, "Acme/crumbs", &[], &one_pin());
        place.answer(&releases("acme/crumbs"), 0, &release("v1.0.0", 2, false));
        let (record, printed) = place.fetched(true);
        assert_eq!(
            place.questions(),
            [releases("acme/crumbs")],
            "config v{version}"
        );
        assert_eq!(record["sources"][0]["newest"]["name"], "1.0.0");
        assert_eq!(printed, "", "config v{version}");
    }
}

#[test]
fn the_document_is_the_same_for_a_404_a_refusal_no_gh_and_a_source_not_named() {
    let answered = |code: &str| {
        let mut place = Place::new(&one_pin());
        place.answer(&releases("acme/crumbs"), 1, code);
        let record = place.fetch(true);
        assert_eq!(place.questions(), [releases("acme/crumbs")]);
        (record["sources"].clone(), place.build())
    };
    let unnamed = Place::configured(3, "acme/controls", &[], &one_pin());
    let without_gh = Place::new(&one_pin());
    let expected = (unnamed.fetch(true)["sources"].clone(), unnamed.build());
    assert_eq!(answered(NOT_FOUND), expected);
    assert_eq!(answered("gh: Forbidden (HTTP 403)\n"), expected);
    assert_eq!(
        (
            without_gh.fetch(false)["sources"].clone(),
            without_gh.build()
        ),
        expected
    );
    // A build with no record says the same as one that learned nothing.
    std::fs::remove_file(unnamed.record()).unwrap();
    assert_eq!(unnamed.build(), expected.1);
}

#[test]
fn the_note_leaves_the_printed_rows_as_they_are_with_json() {
    let place = Place::configured(3, "acme/controls", &[], &one_pin());
    let output = place.run(
        &[
            "fetch",
            "--config",
            "compliance.toml",
            "--reports",
            "reports",
            "--json",
        ],
        true,
    );
    let printed: Value = serde_json::from_slice(&output.stdout).unwrap();
    let keys: Vec<&String> = printed.as_object().unwrap().keys().collect();
    assert_eq!(keys, ["data", "schema"]);
    assert_eq!(printed["schema"], "compliance-site/fetched/v1");
    let note = String::from_utf8(output.stderr).unwrap();
    assert!(note.starts_with("note: "), "{note}");
}

//! `compliance-site fetch` through the binary, against a fake `gh` on
//! `PATH` that replays the GitHub answers recorded in
//! `tests/fixtures/gh/github/`, then `compliance build` over what it wrote.
//!
//! The recorded repositories are:
//!
//! - owner/ci, whose newest run (#7) uploaded its report, which is
//!   `tests/fixtures/compliance/reports/owner/ci.json`, with 3 commits on
//!   main since;
//! - owner/app, whose three newest runs (#15, #14 and #13) ran code from a
//!   fork or for a pull request and uploaded a report, whose next run (#12)
//!   uploaded nothing and whose earlier run (#11) uploaded owner/app's
//!   fixture report, and whose compare GitHub refuses;
//! - owner/api, whose one run's artifact has expired;
//! - owner/gone, whose runs GitHub refuses with HTTP 404;
//! - owner/bad, whose one run's address is not a GitHub page;
//! - owner/rerun, whose one run was rerun and holds two artifacts of the
//!   name, the earlier listed first and with the higher id;
//! - owner/tied, whose one run holds two artifacts of the name created in
//!   the same second;
//! - owner/many, whose one run's artifact holds three files.
//!
//! Each test writes the artifacts' zips, which hold the fixture reports, so
//! no zip is checked in. The fake gh is a shell script, so these tests run
//! on Unix alone.

#![cfg(test)]
#![cfg(unix)]
#![cfg_attr(test, allow(clippy::disallowed_methods, reason = "BASE-5: test code"))]

use std::io::{Cursor, Write as _};
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

use serde_json::Value;
use zip::write::SimpleFileOptions;

/// The token the tests give gh, which nothing flightdeck writes may hold.
const TOKEN: &str = "fixture-token-that-must-not-leak-0123456789";

/// Returns the path of `relative` in the repository.
fn here(relative: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(relative)
}

/// The config of the fetch tests: the recorded repositories, a path source
/// and a url source.
const CONFIG: &str = r#"schema = "compliance-site/config/v1"
title = "Compliance"

[source]
kind = "github-artifact"
workflow = "ci.yml"
artifact = "rules-report"
branch = "main"
every_hours = 24

[imposed]
name = "controls"
from = "owner/controls"

[[repositories]]
name = "owner/ci"

[[repositories]]
name = "owner/app"

[[repositories]]
name = "owner/api"

[[repositories]]
name = "owner/gone"

[[repositories]]
name = "owner/local"
source = { kind = "path", path = "local.json" }

[[repositories]]
name = "owner/web"
source = { kind = "url", url = "https://reports.example.invalid/web.json" }
"#;

/// A directory with the config, the path source's report and an empty
/// reports directory, and the file the fake gh logs its arguments to.
struct Place {
    root: tempfile::TempDir,
}

impl Place {
    /// Returns a place whose config is `config`.
    fn new(config: &str) -> Self {
        let root = tempfile::tempdir().unwrap();
        std::fs::write(root.path().join("compliance.toml"), config).unwrap();
        std::fs::write(root.path().join("local.json"), b"{\"local\": true}\n").unwrap();
        std::fs::create_dir(root.path().join("reports")).unwrap();
        let zips = root.path().join("zips");
        std::fs::create_dir(&zips).unwrap();
        let ci = fixture_report("ci");
        let app = fixture_report("app");
        for (name, files) in [
            ("ci.zip", vec![("rules-report.json", ci.as_slice())]),
            ("app.zip", vec![("rules-report.json", app.as_slice())]),
            // One file named old-report, the name the fetch once parked the
            // old report under.
            ("old-report.zip", vec![("old-report", ci.as_slice())]),
            (
                "many.zip",
                vec![
                    ("a.json", ci.as_slice()),
                    ("b.json", ci.as_slice()),
                    ("c.json", ci.as_slice()),
                ],
            ),
        ] {
            std::fs::write(zips.join(name), zip_of(&files)).unwrap();
        }
        Self { root }
    }

    /// The config's path.
    fn config(&self) -> PathBuf {
        self.root.path().join("compliance.toml")
    }

    /// The reports directory.
    fn reports(&self) -> PathBuf {
        self.root.path().join("reports")
    }

    /// The path of `relative` in the reports directory.
    fn report(&self, relative: &str) -> PathBuf {
        self.reports().join(relative)
    }

    /// Writes `text` to `relative` in the reports directory.
    fn seed(&self, relative: &str, text: &str) {
        let path = self.report(relative);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    /// The arguments the fake gh was started with, one run per line.
    fn gh_log(&self) -> String {
        std::fs::read_to_string(self.root.path().join("gh.log")).unwrap_or_default()
    }

    /// Runs flightdeck with `args`, with the fake gh on `PATH` when `with_gh`
    /// is true. Without it, `PATH` names only an empty directory, because a
    /// CI runner installs a real gh in `/usr/bin`.
    fn flightdeck(&self, args: &[&str], with_gh: bool) -> Output {
        let state = self.root.path().join("state");
        let path = if with_gh {
            format!("{}:/usr/bin:/bin", here("tests/fixtures/gh/bin").display())
        } else {
            let empty = self.root.path().join("empty-bin");
            std::fs::create_dir_all(&empty).unwrap();
            empty.display().to_string()
        };
        Command::new(env!("CARGO_BIN_EXE_compliance-site"))
            .args(args)
            .env_clear()
            .env("PATH", path)
            .env("XDG_STATE_HOME", state)
            .env("GH_TOKEN", TOKEN)
            .env("GH_ANSWERS", here("tests/fixtures/gh/github"))
            .env("GH_ZIPS", self.root.path().join("zips"))
            .env("GH_LOG", self.root.path().join("gh.log"))
            .stdin(Stdio::null())
            .output()
            .unwrap()
    }

    /// Runs `compliance-site fetch --json --full` over the place.
    fn fetch(&self, with_gh: bool) -> Output {
        let config = self.config();
        let reports = self.reports();
        self.flightdeck(
            &[
                "fetch",
                "--config",
                config.to_str().unwrap(),
                "--reports",
                reports.to_str().unwrap(),
                "--json",
                "--full",
            ],
            with_gh,
        )
    }

    /// Reads the JSON file at `relative` in the reports directory.
    fn json(&self, relative: &str) -> Value {
        serde_json::from_slice(&std::fs::read(self.report(relative)).unwrap()).unwrap()
    }
}

/// A zip that holds `files`, each a name and its bytes, as GitHub serves an
/// artifact.
fn zip_of(files: &[(&str, &[u8])]) -> Vec<u8> {
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (name, bytes) in files {
        writer
            .start_file(*name, SimpleFileOptions::default())
            .unwrap();
        writer.write_all(bytes).unwrap();
    }
    writer.finish().unwrap().into_inner()
}

/// Fails with the standard error unless `output` exited with `code`.
fn assert_exit(output: &Output, code: i32) {
    assert_eq!(
        output.status.code(),
        Some(code),
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}

/// The rows that a `--json` fetch printed.
fn rows(output: &Output) -> Vec<Value> {
    let document: Value = serde_json::from_slice(&output.stdout).unwrap();
    document["data"].as_array().unwrap().clone()
}

/// The row of `repository` among `rows`.
fn row<'a>(rows: &'a [Value], repository: &str) -> &'a Value {
    rows.iter()
        .find(|row| row["repository"] == repository)
        .unwrap_or_else(|| panic!("no row of {repository} in {rows:?}"))
}

/// The bytes of the fixture report of `name`.
fn fixture_report(name: &str) -> Vec<u8> {
    std::fs::read(here(&format!(
        "tests/fixtures/compliance/reports/owner/{name}.json"
    )))
    .unwrap()
}

#[test]
fn fetch_writes_the_report_and_its_fetch_record_for_a_run_that_uploaded() {
    let place = Place::new(CONFIG);
    let output = place.fetch(true);
    assert_exit(&output, 1);
    assert_eq!(
        std::fs::read(place.report("owner/ci.json")).unwrap(),
        fixture_report("ci"),
        "the report is written unchanged"
    );
    let record = place.json("owner/ci.fetch.json");
    assert_eq!(record["schema"], "compliance-site/fetch/v1");
    assert_eq!(record["repository"], "owner/ci");
    assert_eq!(record["newest_run"]["run_number"], 7);
    assert_eq!(record["newest_run"]["uploaded"], true);
    assert_eq!(
        record["newest_run"]["url"],
        "https://github.com/owner/ci/actions/runs/9001"
    );
    assert_eq!(record["report_run"]["run_id"], 9001);
    assert_eq!(record["commits_since"], 3);
    assert_eq!(record["commits_since_code"], Value::Null);
    let ci = rows(&output);
    let ci = row(&ci, "owner/ci");
    assert_eq!(ci["state"], "fetched");
    assert_eq!(
        (&ci["newest_run"], &ci["report_run"]),
        (&7.into(), &7.into())
    );
}

#[test]
fn fetch_names_the_newest_run_when_only_an_earlier_run_uploaded() {
    let place = Place::new(CONFIG);
    let output = place.fetch(true);
    assert_exit(&output, 1);
    assert_eq!(
        std::fs::read(place.report("owner/app.json")).unwrap(),
        fixture_report("app")
    );
    let record = place.json("owner/app.fetch.json");
    assert_eq!(record["newest_run"]["run_number"], 12);
    assert_eq!(record["newest_run"]["uploaded"], false);
    assert_eq!(
        record["newest_run"]["commit"],
        "e19b04f0e5a3c2d1b0a9f8e7d6c5b4a3f2e1d0c9"
    );
    assert_eq!(record["report_run"]["run_number"], 11);
    // GitHub refused the compare, so the count is left out with its code.
    assert_eq!(record["commits_since"], Value::Null);
    assert_eq!(
        record["commits_since_code"],
        "compliance-site::compliance::compare_failed"
    );
    let rows = rows(&output);
    assert_eq!(row(&rows, "owner/app")["state"], "no_report");
}

#[test]
fn an_expired_artifact_leaves_a_fetch_record_with_no_report_and_removes_the_old_report() {
    let place = Place::new(CONFIG);
    place.seed("owner/api.json", "old report\n");
    let output = place.fetch(true);
    assert_exit(&output, 1);
    assert!(!place.report("owner/api.json").exists());
    let record = place.json("owner/api.fetch.json");
    assert_eq!(record["newest_run"]["run_number"], 3);
    assert_eq!(record["newest_run"]["uploaded"], false);
    assert_eq!(record["report_run"], Value::Null);
    let rows = rows(&output);
    assert_eq!(row(&rows, "owner/api")["state"], "no_report");
}

#[test]
fn a_refused_run_list_fails_its_row_with_ghs_message_and_leaves_its_old_files() {
    let place = Place::new(CONFIG);
    place.seed("owner/gone.json", "old report\n");
    place.seed("owner/gone.fetch.json", "old record\n");
    let output = place.fetch(true);
    assert_exit(&output, 1);
    let rows = rows(&output);
    let gone = row(&rows, "owner/gone");
    assert_eq!(gone["state"], "failed");
    assert_eq!(gone["code"], "compliance-site::compliance::gh_failed");
    assert!(
        gone["message"].as_str().unwrap().contains("HTTP 404"),
        "{gone}"
    );
    assert_eq!(
        std::fs::read_to_string(place.report("owner/gone.json")).unwrap(),
        "old report\n"
    );
    assert_eq!(
        std::fs::read_to_string(place.report("owner/gone.fetch.json")).unwrap(),
        "old record\n"
    );
}

#[test]
fn a_path_source_is_copied_and_a_url_source_is_refused() {
    let place = Place::new(CONFIG);
    place.seed(
        "owner/local.fetch.json",
        "a record of runs the copy does not have\n",
    );
    let output = place.fetch(true);
    assert_exit(&output, 1);
    assert_eq!(
        std::fs::read_to_string(place.report("owner/local.json")).unwrap(),
        "{\"local\": true}\n"
    );
    assert!(!place.report("owner/local.fetch.json").exists());
    let rows = rows(&output);
    assert_eq!(row(&rows, "owner/local")["state"], "copied");
    let web = row(&rows, "owner/web");
    assert_eq!(web["state"], "failed");
    assert_eq!(
        web["code"],
        "compliance-site::compliance::url_source_unsupported"
    );
    assert!(!place.report("owner/web.json").exists());
}

#[test]
fn fetch_prints_failed_rows_first_and_the_rest_in_the_configs_order() {
    let place = Place::new(CONFIG);
    let output = place.fetch(true);
    assert_exit(&output, 1);
    let order: Vec<String> = rows(&output)
        .iter()
        .map(|row| {
            format!(
                "{} {}",
                row["repository"].as_str().unwrap(),
                row["state"].as_str().unwrap()
            )
        })
        .collect();
    assert_eq!(
        order,
        [
            "owner/gone failed",
            "owner/web failed",
            "owner/ci fetched",
            "owner/app no_report",
            "owner/api no_report",
            "owner/local copied",
        ]
    );
}

#[test]
fn fetch_exits_0_when_no_repository_failed() {
    let config = CONFIG
        .split("[[repositories]]")
        .take(3)
        .collect::<Vec<_>>()
        .join("[[repositories]]");
    let place = Place::new(&config);
    let output = place.fetch(true);
    assert_exit(&output, 0);
    assert_eq!(rows(&output).len(), 2);
}

#[test]
fn neither_a_fetch_record_nor_ghs_arguments_hold_the_token_or_the_runs_actor() {
    let place = Place::new(CONFIG);
    let output = place.fetch(true);
    assert_exit(&output, 1);
    let log = place.gh_log();
    assert!(log.contains("repos/owner/ci/actions"), "{log}");
    let mut texts = vec![log, String::from_utf8_lossy(&output.stdout).into_owned()];
    for name in ["ci", "app", "api"] {
        texts.push(
            std::fs::read_to_string(place.report(&format!("owner/{name}.fetch.json"))).unwrap(),
        );
    }
    for text in texts {
        assert!(!text.contains(TOKEN), "{text}");
        assert!(!text.contains("actor"), "{text}");
        assert!(!text.contains("a-person"), "{text}");
    }
}

#[test]
fn without_gh_on_path_fetch_fails_with_no_gh_and_writes_nothing() {
    let place = Place::new(CONFIG);
    let output = place.fetch(false);
    assert_exit(&output, 1);
    let failure: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(failure["code"], "compliance-site::compliance::no_gh");
    assert_eq!(std::fs::read_dir(place.reports()).unwrap().count(), 0);
}

#[test]
fn a_failed_write_fails_its_row_and_leaves_the_old_files_intact() {
    use std::os::unix::fs::PermissionsExt as _;

    let config = CONFIG
        .split("[[repositories]]")
        .take(2)
        .collect::<Vec<_>>()
        .join("[[repositories]]");
    let place = Place::new(&config);
    place.seed("owner/ci.json", "old report\n");
    let owner = place.report("owner");
    std::fs::set_permissions(&owner, std::fs::Permissions::from_mode(0o555)).unwrap();
    let output = place.fetch(true);
    std::fs::set_permissions(&owner, std::fs::Permissions::from_mode(0o755)).unwrap();
    assert_exit(&output, 1);
    let rows = rows(&output);
    let ci = row(&rows, "owner/ci");
    assert_eq!(
        ci["code"], "compliance-site::compliance::write_failed",
        "{ci}"
    );
    assert_eq!(
        std::fs::read_to_string(place.report("owner/ci.json")).unwrap(),
        "old report\n"
    );
    assert!(!place.report("owner/ci.fetch.json").exists());
}

#[test]
fn a_build_over_the_fetched_reports_names_each_columns_runs_and_the_rules_branch() {
    let place = Place::new(CONFIG);
    assert_exit(&place.fetch(true), 1);
    let config = place.config();
    let reports = place.reports();
    let output = place.flightdeck(
        &[
            "build",
            "--config",
            config.to_str().unwrap(),
            "--reports",
            reports.to_str().unwrap(),
            "--built-at",
            "2026-11-26T06:00:00Z",
            "--rules-branch",
            "main",
            "--json",
        ],
        false,
    );
    assert_exit(&output, 0);
    let document: Value = serde_json::from_slice(&output.stdout).unwrap();
    let data = &document["data"];
    assert_eq!(data["imposed"]["branch"], "main");
    let column = |name: &str| {
        data["repositories"]
            .as_array()
            .unwrap()
            .iter()
            .find(|column| column["name"] == name)
            .unwrap()
            .clone()
    };
    let ci = column("owner/ci");
    assert_eq!(ci["report"], "current");
    assert_eq!(ci["commits_since"], 3);
    assert_eq!(ci["every_hours"], 24);
    assert_eq!(ci["newest_run"]["age_s"], 7 * 3600 + 50 * 60);
    let app = column("owner/app");
    assert_eq!(app["report"], "no_report");
    assert_eq!(app["newest_run"]["run_number"], 12);
    assert_eq!(app["report_run"]["run_number"], 11);
    let handlers = data["rows"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["id"] == "/rules/app/handlers")
        .expect("owner/app's earlier report still makes its rows");
    let app_index = data["repositories"]
        .as_array()
        .unwrap()
        .iter()
        .position(|column| column["name"] == "owner/app")
        .unwrap();
    assert_eq!(handlers["cells"][app_index]["state"], "not_readable");
    assert_eq!(
        handlers["cells"][app_index]["code"],
        "compliance-site::compliance::no_report"
    );
    let api = column("owner/api");
    assert_eq!(api["report"], "no_report");
    assert_eq!(api["newest_run"]["uploaded"], false);
    let schema: Value = serde_json::from_slice(
        &std::fs::read(here(
            "tests/golden/schemas/compliance-site-compliance-v4.json",
        ))
        .unwrap(),
    )
    .unwrap();
    let validator = jsonschema::validator_for(&schema).unwrap();
    let problems: Vec<String> = validator
        .iter_errors(&document)
        .map(|error| format!("{error} at {}", error.instance_path()))
        .collect();
    assert!(problems.is_empty(), "{problems:#?}");
}

/// The config of `CONFIG` with only its first `count` repositories.
fn first_repositories(count: usize) -> String {
    CONFIG
        .split("[[repositories]]")
        .take(count + 1)
        .collect::<Vec<_>>()
        .join("[[repositories]]")
}

#[test]
fn fetch_passes_over_runs_from_a_fork_or_for_a_pull_request_for_the_report_and_the_newest_run() {
    let place = Place::new(CONFIG);
    let output = place.fetch(true);
    assert_exit(&output, 1);
    let record = place.json("owner/app.fetch.json");
    assert_eq!(record["newest_run"]["run_number"], 12, "{record}");
    assert_eq!(record["report_run"]["run_number"], 11, "{record}");
    assert_eq!(
        std::fs::read(place.report("owner/app.json")).unwrap(),
        fixture_report("app")
    );
    let log = place.gh_log();
    for run in ["9103", "9104", "9105"] {
        assert!(!log.contains(&format!("runs/{run}/")), "{log}");
    }
    // 61009 is the artifact the fork's runs would have given.
    assert!(!log.contains("artifacts/61009/zip"), "{log}");
    assert!(log.contains("runs/9102/artifacts"), "{log}");
}

#[test]
fn a_run_whose_address_is_not_a_github_page_fails_its_row_and_writes_nothing() {
    let place = Place::new(&CONFIG.replace("name = \"owner/ci\"", "name = \"owner/bad\""));
    let output = place.fetch(true);
    assert_exit(&output, 1);
    let rows = rows(&output);
    let bad = row(&rows, "owner/bad");
    assert_eq!(bad["state"], "failed");
    assert_eq!(bad["code"], "compliance-site::compliance::gh_failed");
    assert!(
        bad["message"]
            .as_str()
            .unwrap()
            .contains("https://github.com/"),
        "{bad}"
    );
    assert!(!place.report("owner/bad.json").exists());
    assert!(!place.report("owner/bad.fetch.json").exists());
}

#[test]
fn a_run_whose_commit_is_not_a_full_commit_fails_its_row_and_writes_nothing() {
    let place = Place::new(&CONFIG.replace("name = \"owner/ci\"", "name = \"owner/shortsha\""));
    let output = place.fetch(true);
    assert_exit(&output, 1);
    let rows = rows(&output);
    let short = row(&rows, "owner/shortsha");
    assert_eq!(short["state"], "failed");
    assert_eq!(short["code"], "compliance-site::compliance::gh_failed");
    assert!(
        short["message"]
            .as_str()
            .unwrap()
            .contains("40 or 64 lowercase hexadecimal digits"),
        "{short}"
    );
    assert!(!place.report("owner/shortsha.json").exists());
    assert!(!place.report("owner/shortsha.fetch.json").exists());
}

#[test]
fn a_fetch_record_names_its_fetch_time_to_the_whole_second() {
    let place = Place::new(&first_repositories(1));
    assert_exit(&place.fetch(true), 0);
    let record = place.json("owner/ci.fetch.json");
    let fetched_at = record["fetched_at"].as_str().unwrap();
    assert_eq!(
        fetched_at.len(),
        "2026-12-02T06:00:00Z".len(),
        "{fetched_at}"
    );
    assert!(fetched_at.ends_with('Z'), "{fetched_at}");
    assert!(
        fetched_at.parse::<jiff::Timestamp>().is_ok(),
        "{fetched_at}"
    );
}

#[test]
fn a_record_that_cannot_be_written_puts_the_old_report_back() {
    let place = Place::new(&first_repositories(1));
    place.seed("owner/ci.json", "old report\n");
    // A directory where the record goes, which no file can be renamed over.
    place.seed("owner/ci.fetch.json/held", "a file\n");
    let output = place.fetch(true);
    assert_exit(&output, 1);
    let rows = rows(&output);
    let ci = row(&rows, "owner/ci");
    assert_eq!(ci["state"], "failed", "{ci}");
    assert_eq!(
        ci["code"], "compliance-site::compliance::write_failed",
        "{ci}"
    );
    assert_eq!(
        std::fs::read_to_string(place.report("owner/ci.json")).unwrap(),
        "old report\n"
    );
    assert!(place.report("owner/ci.fetch.json/held").exists());
}

#[test]
fn a_record_that_cannot_be_written_leaves_no_report_where_there_was_none() {
    let place = Place::new(&first_repositories(1));
    place.seed("owner/ci.fetch.json/held", "a file\n");
    let output = place.fetch(true);
    assert_exit(&output, 1);
    assert!(!place.report("owner/ci.json").exists());
}

#[test]
fn an_artifact_whose_file_is_named_old_report_replaces_the_old_report() {
    // owner/odd's artifact holds one file named old-report, the name the
    // fetch once parked the old report under.
    let config = format!(
        "{}[[repositories]]\nname = \"owner/odd\"\n",
        first_repositories(0)
    );
    let place = Place::new(&config);
    place.seed("owner/odd.json", "old report\n");
    let output = place.fetch(true);
    assert_exit(&output, 0);
    assert_eq!(
        std::fs::read(place.report("owner/odd.json")).unwrap(),
        fixture_report("ci"),
        "the new report replaces the old one"
    );
    let record = place.json("owner/odd.fetch.json");
    assert_eq!(record["report_run"]["run_id"], 9401);
    let rows = rows(&output);
    assert_eq!(row(&rows, "owner/odd")["state"], "fetched");
}

#[test]
fn fetch_removes_the_temporary_files_a_killed_fetch_left_in_an_owners_directory() {
    let place = Place::new(&first_repositories(1));
    place.seed("owner/.fetch-AbC123/rules-report.json", "half a report\n");
    place.seed("owner/.fetch-XyZ789", "half a record\n");
    place.seed("owner/keep.json", "another file\n");
    let output = place.fetch(true);
    assert_exit(&output, 0);
    let left: Vec<String> = std::fs::read_dir(place.report("owner"))
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|name| name.starts_with(".fetch-"))
        .collect();
    assert!(left.is_empty(), "{left:?}");
    assert!(place.report("owner/keep.json").exists());
}

// The states a killed fetch leaves, which the next fetch recovers from, and
// a fetch that another holds the lock against.

/// The names in owner's directory that start with the fetch's temporary
/// prefix.
fn temporaries(place: &Place) -> Vec<String> {
    std::fs::read_dir(place.report("owner"))
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|name| name.starts_with(".fetch-"))
        .collect()
}

/// The column of `name` in what `compliance-site build --json` makes of the
/// place's reports.
fn column(place: &Place, name: &str) -> Value {
    let config = place.config();
    let reports = place.reports();
    let output = place.flightdeck(
        &[
            "build",
            "--config",
            config.to_str().unwrap(),
            "--reports",
            reports.to_str().unwrap(),
            "--built-at",
            "2026-11-26T06:00:00Z",
            "--json",
        ],
        false,
    );
    assert_exit(&output, 0);
    let document: Value = serde_json::from_slice(&output.stdout).unwrap();
    document["data"]["repositories"]
        .as_array()
        .unwrap()
        .iter()
        .find(|column| column["name"] == name)
        .unwrap_or_else(|| panic!("no column of {name} in {document}"))
        .clone()
}

#[test]
fn a_fetch_killed_after_parking_the_old_report_gets_it_back_even_when_the_next_fetch_fails() {
    let place = Place::new(&first_repositories(1));
    // The fetch was killed after it moved the old report aside and before
    // it moved the new one into place.
    place.seed("owner/.fetch-parked-AbC123/ci.json", "old report\n");
    assert_eq!(column(&place, "owner/ci")["report"], "no_report");
    // A directory where the record goes, so the next fetch fails after it
    // has moved the old report aside again.
    place.seed("owner/ci.fetch.json/held", "a file\n");
    let output = place.fetch(true);
    assert_exit(&output, 1);
    let rows = rows(&output);
    let ci = row(&rows, "owner/ci");
    assert_eq!(ci["state"], "failed", "{ci}");
    assert_eq!(
        std::fs::read_to_string(place.report("owner/ci.json")).unwrap(),
        "old report\n"
    );
    assert!(temporaries(&place).is_empty(), "{:?}", temporaries(&place));
}

#[test]
fn a_fetch_killed_before_its_record_is_rewritten_by_the_next_fetch() {
    let place = Place::new(&first_repositories(1));
    assert_exit(&place.fetch(true), 0);
    // The fetch was killed after the new report was in place and before
    // its record was: the record is an earlier run's, and the old report
    // is still parked.
    let mut record = place.json("owner/ci.fetch.json");
    record["newest_run"]["run_id"] = 8001.into();
    record["report_run"]["run_id"] = 8001.into();
    std::fs::write(place.report("owner/ci.fetch.json"), record.to_string()).unwrap();
    place.seed("owner/.fetch-parked-AbC123/ci.json", "old report\n");
    let read = column(&place, "owner/ci");
    assert_eq!(read["report"], "invalid_report", "{read}");
    assert_eq!(read["field"], "report_run.run_id", "{read}");
    assert_exit(&place.fetch(true), 0);
    assert_eq!(
        std::fs::read(place.report("owner/ci.json")).unwrap(),
        fixture_report("ci")
    );
    assert_eq!(
        place.json("owner/ci.fetch.json")["report_run"]["run_id"],
        9001
    );
    assert!(temporaries(&place).is_empty(), "{:?}", temporaries(&place));
    assert_eq!(column(&place, "owner/ci")["report"], "current");
}

#[test]
fn a_parked_report_beside_a_report_in_place_is_swept() {
    let place = Place::new(&first_repositories(1));
    assert_exit(&place.fetch(true), 0);
    // The fetch was killed after it wrote the record and before it removed
    // the parked old report.
    place.seed("owner/.fetch-parked-AbC123/ci.json", "old report\n");
    assert_eq!(column(&place, "owner/ci")["report"], "current");
    assert_exit(&place.fetch(true), 0);
    assert_eq!(
        std::fs::read(place.report("owner/ci.json")).unwrap(),
        fixture_report("ci")
    );
    assert!(temporaries(&place).is_empty(), "{:?}", temporaries(&place));
}

#[test]
fn a_copy_whose_record_cannot_be_removed_leaves_the_old_report() {
    let config = format!(
        "{}[[repositories]]\nname = \"owner/ci\"\nsource = {{ kind = \"path\", path = \"local.json\" }}\n",
        first_repositories(0)
    );
    let place = Place::new(&config);
    let old = String::from_utf8(fixture_report("ci")).unwrap();
    place.seed("owner/ci.json", &old);
    // A directory where the record is, which the copy cannot remove.
    place.seed("owner/ci.fetch.json/held", "a file\n");
    let output = place.fetch(true);
    assert_exit(&output, 1);
    let rows = rows(&output);
    let ci = row(&rows, "owner/ci");
    assert_eq!(
        ci["code"], "compliance-site::compliance::write_failed",
        "{ci}"
    );
    assert!(
        std::fs::read_to_string(place.report("owner/ci.json")).unwrap() == old,
        "the old report was replaced"
    );
    // A copy killed after it removed the record and before it wrote the
    // report leaves the old report as a plain report.
    std::fs::remove_dir_all(place.report("owner/ci.fetch.json")).unwrap();
    let read = column(&place, "owner/ci");
    assert_eq!(read["report"], "current", "{read}");
    assert_eq!(read["report_run"], Value::Null, "{read}");
    assert_exit(&place.fetch(true), 0);
    assert_eq!(
        std::fs::read_to_string(place.report("owner/ci.json")).unwrap(),
        "{\"local\": true}\n"
    );
}

#[test]
fn a_fetch_refuses_while_another_holds_the_lock() {
    let place = Place::new(&first_repositories(1));
    place.seed("owner/ci.json", "old report\n");
    let path = place.report(".fetch.lock");
    let lock = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(&path)
        .unwrap();
    lock.try_lock().unwrap();
    let output = place.fetch(true);
    assert_exit(&output, 1);
    let failure: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(failure["code"], "compliance-site::compliance::fetch_busy");
    assert_eq!(
        failure["message"],
        format!(
            "another fetch holds {}, so this fetch did not start; nothing was written",
            path.display()
        )
    );
    assert_eq!(
        failure["recovery"],
        serde_json::json!({
            "kind": "after",
            "repair": "wait for the other fetch to end",
            "then": {"kind": "retry"},
        })
    );
    assert_eq!(
        std::fs::read_to_string(place.report("owner/ci.json")).unwrap(),
        "old report\n"
    );
    assert!(!place.report("owner/ci.fetch.json").exists());
    assert!(!place.gh_log().contains("runs"), "{}", place.gh_log());
    lock.unlock().unwrap();
    drop(lock);
    assert_exit(&place.fetch(true), 0);
    assert_eq!(
        std::fs::read(place.report("owner/ci.json")).unwrap(),
        fixture_report("ci")
    );
}

// A board source, which is refused, and a config record, which the fake board
// in tests/fixtures/compliance/board/bin holds.

/// A config whose last repository reads its report from a board, which
/// compliance-site no longer does. Its source is on line 14.
const BOARD_SOURCE: &str = r#"schema = "compliance-site/config/v1"
title = "Compliance"

[imposed]
name = "controls"
from = "owner/controls"

[[repositories]]
name = "owner/app"
source = { kind = "path", path = "local.json" }

[[repositories]]
name = "owner/home"
source = { kind = "board", board = "home" }
"#;

/// [`BOARD_SOURCE`] with a `path` source in place of the board.
fn path_source() -> String {
    BOARD_SOURCE.replace(
        "kind = \"board\", board = \"home\"",
        "kind = \"path\", path = \"local.json\"",
    )
}

/// A config whose `[source]`, on lines 4 to 6, is a board that its one
/// repository does not use.
const BOARD_DEFAULT_SOURCE: &str = r#"schema = "compliance-site/config/v1"
title = "Compliance"

[source]
board = "home"
kind = "board"

[imposed]
name = "controls"
from = "owner/controls"

[[repositories]]
name = "owner/home"
source = { kind = "path", path = "local.json" }
"#;

/// [`BOARD_DEFAULT_SOURCE`] with a `path` source in place of the board.
fn path_default_source() -> String {
    BOARD_DEFAULT_SOURCE.replace(
        "board = \"home\"\nkind = \"board\"",
        "path = \"local.json\"\nkind = \"path\"",
    )
}

/// The repair that the refusal of a `board` source names.
const BOARD_SOURCE_REPAIR: &str = "name the report's file with kind = \"path\" and path, or its CI artifact with kind = \"github-artifact\", workflow, artifact and branch";

/// The config record the fake board holds.
const CONFIG_RECORD: &str = "board:/projects/flightdeck/compliance/crumbverse.toml";

/// Writes a line to a child's standard input that the child must never
/// read. A child that has already exited, such as one that refuses its
/// config at once, leaves the pipe with no reader, and the write fails with
/// `BrokenPipe`. That one error is expected, and the caller still checks the
/// child's exit code and output. Every other error fails the test.
fn offer_unread_line(stdin: &mut impl std::io::Write) {
    match stdin.write_all(b"a line no child may read\n") {
        Err(error) if error.kind() == std::io::ErrorKind::BrokenPipe => {}
        written => written.unwrap(),
    }
}

#[test]
fn a_child_that_exits_before_it_reads_its_input_still_gets_the_line_offered() {
    let mut child = Command::new("/bin/sh")
        .args(["-c", "exit 0"])
        .stdin(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    // The child has exited, so the pipe has no reader when the line is
    // written. nextest runs each test in a process of its own, so no other
    // test's child can hold the pipe's read end.
    assert!(child.wait().unwrap().success());

    offer_unread_line(&mut stdin);
}

/// A writer whose every write fails with `kind`.
struct Failing(std::io::ErrorKind);

impl std::io::Write for Failing {
    fn write(&mut self, _: &[u8]) -> std::io::Result<usize> {
        Err(self.0.into())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

#[test]
#[should_panic(expected = "PermissionDenied")]
fn an_offered_line_that_fails_other_than_on_a_closed_pipe_fails_the_test() {
    offer_unread_line(&mut Failing(std::io::ErrorKind::PermissionDenied));
}

/// The config record the fake board holds whose source is a board, on line
/// 10.
const BOARD_SOURCE_RECORD: &str = "board:/projects/flightdeck/compliance/board-source.toml";

impl Place {
    /// The arguments the fake board was started with, one run per line,
    /// each ending with the bytes it read on standard input.
    fn board_log(&self) -> String {
        std::fs::read_to_string(self.root.path().join("board.log")).unwrap_or_default()
    }

    /// Runs flightdeck with `args` in the place's directory, with the fake
    /// board on `PATH` when `with_board` is true, and the place's directory
    /// as `COMPLIANCE_SITE_BOARD`. Its standard input holds a line it never
    /// closes before flightdeck ends, which a child that inherited it would
    /// read.
    fn with_board(&self, args: &[&str], with_board: bool) -> Output {
        let bin = if with_board {
            here("tests/fixtures/compliance/board/bin")
        } else {
            let empty = self.root.path().join("empty-bin");
            std::fs::create_dir_all(&empty).unwrap();
            empty
        };
        let mut child = Command::new(env!("CARGO_BIN_EXE_compliance-site"))
            .args(args)
            .current_dir(self.root.path())
            .env_clear()
            .env("PATH", format!("{}:/usr/bin:/bin", bin.display()))
            .env("XDG_STATE_HOME", self.root.path().join("state"))
            .env("COMPLIANCE_SITE_BOARD", self.root.path())
            .env("BOARD_LOG", self.root.path().join("board.log"))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let mut stdin = child.stdin.take().unwrap();
        offer_unread_line(&mut stdin);
        let output = child.wait_with_output().unwrap();
        drop(stdin);
        output
    }

    /// Runs `compliance-site fetch` with `config`, the place's file or a
    /// `board:` record, and `extra`.
    fn board_fetch(&self, config: &str, extra: &[&str], with_board: bool) -> Output {
        let mut args = vec!["fetch", "--config", config, "--reports", "reports"];
        args.extend(extra);
        self.with_board(&args, with_board)
    }

    /// Runs `compliance-site build --out site` with `config` and `extra`.
    fn board_build(&self, config: &str, extra: &[&str]) -> Output {
        std::fs::create_dir_all(self.site()).unwrap();
        let mut args = vec![
            "build",
            "--config",
            config,
            "--reports",
            "reports",
            "--out",
            "site",
            "--built-at",
            "2026-12-02T06:00:00Z",
        ];
        args.extend(extra);
        self.with_board(&args, true)
    }

    /// The directory that [`Self::board_build`] writes the site into.
    fn site(&self) -> PathBuf {
        self.root.path().join("site")
    }
}

/// Returns how many files `directory` holds.
fn files_in(directory: &Path) -> usize {
    std::fs::read_dir(directory).unwrap().count()
}

/// Fails unless a fetch and a build of `config` in `place` are both refused
/// for a `board` source at `line`, in text and as JSON, and write nothing.
fn assert_refuses_board_source(place: &Place, config: &str, line: u64) {
    let message = format!(
        "the config is invalid at line {line}: the source's kind is board, which compliance-site no longer reads; nothing was written"
    );
    for output in [
        place.board_fetch(config, &[], true),
        place.board_build(config, &[]),
    ] {
        assert_exit(&output, 1);
        assert_eq!(
            String::from_utf8_lossy(&output.stderr),
            format!(
                "error: {message}\n  help:  {BOARD_SOURCE_REPAIR}, then run the same command again\n  code:  compliance-site::compliance::config_invalid\n"
            )
        );
        assert!(output.stdout.is_empty(), "{output:?}");
    }
    for output in [
        place.board_fetch(config, &["--json"], true),
        place.board_build(config, &["--json"]),
    ] {
        assert_exit(&output, 1);
        let failure: Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(
            failure,
            serde_json::json!({
                "schema": "compliance-site/failure/v1",
                "code": "compliance-site::compliance::config_invalid",
                "message": message,
                "fields": {"line": line},
                "recovery": {
                    "kind": "after",
                    "repair": BOARD_SOURCE_REPAIR,
                    "then": {"kind": "retry"},
                },
            })
        );
    }
    assert_eq!(files_in(&place.reports()), 0);
    assert_eq!(files_in(&place.site()), 0);
}

/// Fails unless a fetch and a build of `config` in `place` both succeed and
/// write their files.
fn assert_reads(place: &Place, config: &str) {
    assert_exit(&place.board_fetch(config, &[], true), 0);
    assert!(place.report("owner/home.json").is_file());
    assert_exit(&place.board_build(config, &[]), 0);
    assert!(place.site().join("compliance.html").is_file());
}

#[test]
fn a_repositorys_board_source_is_refused_at_the_line_of_its_kind_and_writes_nothing() {
    let place = Place::new(BOARD_SOURCE);
    assert_refuses_board_source(&place, "compliance.toml", 14);
    assert_eq!(place.board_log(), "", "no Board starts");
}

#[test]
fn the_same_repository_with_a_path_source_is_fetched_and_built() {
    assert_reads(&Place::new(&path_source()), "compliance.toml");
}

#[test]
fn a_board_in_the_configs_source_is_refused_at_the_line_of_its_kind_and_writes_nothing() {
    let place = Place::new(BOARD_DEFAULT_SOURCE);
    assert_refuses_board_source(&place, "compliance.toml", 6);
    assert_eq!(place.board_log(), "", "no Board starts");
}

#[test]
fn the_same_config_with_a_path_in_its_source_is_fetched_and_built() {
    assert_reads(&Place::new(&path_default_source()), "compliance.toml");
}

#[test]
fn a_refused_board_source_leaves_the_last_reports_and_page_as_they_were() {
    let place = Place::new(BOARD_SOURCE);
    place.seed("owner/home.json", "old report\n");
    std::fs::create_dir(place.site()).unwrap();
    let page = place.site().join("compliance.html");
    std::fs::write(&page, "old page\n").unwrap();
    for output in [
        place.board_fetch("compliance.toml", &[], true),
        place.board_build("compliance.toml", &[]),
    ] {
        assert_exit(&output, 1);
        assert_eq!(
            String::from_utf8_lossy(&output.stderr),
            format!(
                "error: the config is invalid at line 14: the source's kind is board, which compliance-site no longer reads; nothing was written\n  help:  {BOARD_SOURCE_REPAIR}, then run the same command again\n  code:  compliance-site::compliance::config_invalid\n"
            )
        );
    }
    assert_eq!(
        std::fs::read_to_string(place.report("owner/home.json")).unwrap(),
        "old report\n"
    );
    assert!(!place.report("owner/app.json").exists());
    assert_eq!(std::fs::read_to_string(page).unwrap(), "old page\n");
    assert_eq!(files_in(&place.site()), 1);
}

#[test]
fn a_config_record_with_a_board_source_is_refused_alike() {
    let place = Place::new("not the config\n");
    assert_refuses_board_source(&place, BOARD_SOURCE_RECORD, 10);
    assert!(
        place.board_log().lines().all(|line| line.contains(" get ")),
        "Board reads the config record and nothing else: {}",
        place.board_log()
    );
}

#[test]
fn a_config_record_in_the_board_configures_the_fetch_and_the_build() {
    let place = Place::new("not the config\n");
    assert_exit(&place.board_fetch(CONFIG_RECORD, &[], true), 0);
    assert_eq!(
        std::fs::read_to_string(place.report("owner/home.json")).unwrap(),
        "{\"local\": true}\n",
        "a path source is read from the directory flightdeck started in"
    );
    let get = format!(
        "-C {} get /projects/flightdeck/compliance/crumbverse.toml --json --no-input stdin=0\n",
        place.root.path().display()
    );
    assert_eq!(place.board_log(), get);
    let built = place.board_build(CONFIG_RECORD, &["--json"]);
    assert_exit(&built, 0);
    let document: Value = serde_json::from_slice(&built.stdout).unwrap();
    assert_eq!(
        document["data"]["config"],
        "/projects/flightdeck/compliance/crumbverse.toml"
    );
}

#[test]
fn a_config_of_the_old_id_with_a_board_source_gets_the_old_id_refusal() {
    for config in [BOARD_SOURCE, BOARD_DEFAULT_SOURCE] {
        let place = Place::new(&config.replace(
            "compliance-site/config/v1",
            "flightdeck/compliance-config/v1",
        ));
        for output in [
            place.board_fetch("compliance.toml", &["--json"], true),
            place.board_build("compliance.toml", &["--json"]),
        ] {
            assert_exit(&output, 1);
            let failure: Value = serde_json::from_slice(&output.stdout).unwrap();
            assert_eq!(
                failure["message"],
                "the config is invalid at line 1: schema is flightdeck/compliance-config/v1, and compliance-site reads compliance-site/config/v1, compliance-site/config/v2 and compliance-site/config/v3; nothing was written"
            );
            assert_eq!(
                failure["recovery"],
                serde_json::json!({
                    "kind": "after",
                    "repair": "write schema = \"compliance-site/config/v1\" at the line named",
                    "then": {"kind": "retry"},
                })
            );
        }
        assert_eq!(files_in(&place.reports()), 0);
        assert_eq!(files_in(&place.site()), 0);
    }
}

#[test]
fn a_source_kind_that_never_existed_is_refused_with_the_kinds_that_do() {
    let place = Place::new(&BOARD_SOURCE.replace("kind = \"board\", board", "kind = \"ftp\", url"));
    for output in [
        place.board_fetch("compliance.toml", &[], true),
        place.board_build("compliance.toml", &[]),
    ] {
        assert_exit(&output, 1);
        assert_eq!(
            String::from_utf8_lossy(&output.stderr),
            "error: the config is invalid at line 14: unknown variant `ftp`, expected one of `github-artifact`, `path`, `url`\n  help:  fix the config at the line named, then run the same command again\n  code:  compliance-site::compliance::config_invalid\n"
        );
    }
}

/// The config record the fake board holds whose source names the workflow
/// `-x`, on line 10.
const BAD_WORKFLOW_RECORD: &str = "board:/projects/flightdeck/compliance/bad-workflow.toml";

#[test]
fn a_config_record_whose_workflow_starts_with_a_dash_fails_build_and_fetch_at_that_line_and_writes_nothing()
 {
    let place = Place::new("not the config\n");
    let message = "the config is invalid at line 10: the source of repository owner/home names the workflow \"-x\", and a workflow is 1 to 255 letters, digits, dots, dashes and underscores that does not start with a dash";
    for output in [
        place.board_fetch(BAD_WORKFLOW_RECORD, &["--json"], true),
        place.board_build(BAD_WORKFLOW_RECORD, &["--json"]),
    ] {
        assert_exit(&output, 1);
        let failure: Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(
            failure,
            serde_json::json!({
                "schema": "compliance-site/failure/v1",
                "code": "compliance-site::compliance::config_invalid",
                "message": message,
                "fields": {"line": 10},
                "recovery": {
                    "kind": "after",
                    "repair": "fix the config at the line named",
                    "then": {"kind": "retry"},
                },
            })
        );
    }
    assert_eq!(files_in(&place.reports()), 0);
    assert_eq!(files_in(&place.site()), 0);
    assert_eq!(place.gh_log(), "", "gh never starts");
    assert!(
        place.board_log().lines().all(|line| line.contains(" get ")),
        "Board reads the config record and nothing else: {}",
        place.board_log()
    );
}

#[test]
fn a_config_record_the_board_does_not_hold_fails_with_no_config_and_writes_nothing() {
    let place = Place::new(&path_source());
    let missing = "board:/projects/flightdeck/compliance/gone.toml";
    for output in [
        place.board_fetch(missing, &["--json"], true),
        place.board_build(missing, &["--json"]),
    ] {
        assert_exit(&output, 1);
        let failure: Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(
            failure["code"], "compliance-site::compliance::no_config",
            "{failure}"
        );
        assert!(
            failure["message"]
                .as_str()
                .unwrap()
                .contains("/projects/flightdeck/compliance/gone.toml"),
            "{failure}"
        );
    }
    assert_eq!(files_in(&place.reports()), 0);
    assert_eq!(files_in(&place.site()), 0);
}

#[test]
fn a_config_record_without_board_on_path_fails_with_no_board_and_writes_nothing() {
    let place = Place::new(&path_source());
    let output = place.board_fetch(CONFIG_RECORD, &["--json"], false);
    assert_exit(&output, 1);
    let failure: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(
        failure["code"], "compliance-site::compliance::no_board",
        "{failure}"
    );
    assert_eq!(files_in(&place.reports()), 0);
}

#[test]
fn a_build_from_a_config_file_ignores_a_flightdeck_variable_it_does_not_need() {
    let place = Place::new(&path_source());
    let output = Command::new(env!("CARGO_BIN_EXE_compliance-site"))
        .args(["build", "--config"])
        .arg(place.config())
        .arg("--reports")
        .arg(place.reports())
        .arg("--json")
        .env("FLIGHTDECK_PORT", "abc")
        // The run keeps the rest of the test's environment, so the usage
        // log is off, or it would write to the home folder's state
        // directory.
        .env("COMPLIANCE_SITE_USAGE_LOG", "off")
        .output()
        .unwrap();
    assert_exit(&output, 0);
}

#[test]
fn a_build_counts_repositories_without_a_report_in_its_text() {
    let place = Place::new(&path_source());
    let output = place.board_build("compliance.toml", &[]);
    assert_exit(&output, 0);
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(
        text.lines()
            .next()
            .unwrap_or_default()
            .ends_with("2 of 2 repositories without a report"),
        "{text}"
    );
}

#[test]
fn a_board_fetch_record_beside_a_report_reads_invalid_until_a_fetch_removes_it() {
    for schema in [
        "compliance-site/board-fetch/v1",
        "flightdeck/compliance-board-fetch/v1",
    ] {
        let place = Place::new(&path_source());
        std::fs::write(place.root.path().join("local.json"), fixture_report("app")).unwrap();
        assert_exit(&place.board_fetch("compliance.toml", &[], true), 0);
        place.seed(
            "owner/app.fetch.json",
            &format!(
                "{{\"schema\": \"{schema}\", \"repository\": \"owner/app\", \"fetched_at\": \"2026-12-01T06:00:00Z\", \"path\": \"/\"}}\n"
            ),
        );
        let app = || {
            let output = place.board_build("compliance.toml", &["--json"]);
            assert_exit(&output, 0);
            let document: Value = serde_json::from_slice(&output.stdout).unwrap();
            document["data"]["repositories"][0].clone()
        };
        let refused = app();
        assert_eq!(refused["report"], "invalid_report", "{refused}");
        assert_eq!(refused["field"], "schema");
        let message = refused["message"].as_str().unwrap();
        assert!(
            message.contains(schema) && message.ends_with("run compliance-site fetch again"),
            "{message}"
        );
        assert_exit(&place.board_fetch("compliance.toml", &[], true), 0);
        assert!(!place.report("owner/app.fetch.json").exists());
        assert_ne!(app()["report"], "invalid_report");
    }
}

/// A config whose source names `artifact`, with the one repository `name`.
fn config_of(artifact: &str, name: &str) -> String {
    format!(
        "{}[[repositories]]\nname = \"{name}\"\n",
        first_repositories(0).replace(
            "artifact = \"rules-report\"",
            &format!("artifact = \"{artifact}\"")
        )
    )
}

#[test]
fn of_a_reruns_two_artifacts_fetch_reads_the_later_created_one_for_every_artifact_name() {
    // owner/rerun's run lists attempt 1's artifact (63002) first, with the
    // higher id, and attempt 2's (63001) after it.
    for artifact in ["rules-report", "compliance"] {
        let place = Place::new(&config_of(artifact, "owner/rerun"));
        let output = place.fetch(true);
        assert_exit(&output, 0);
        assert_eq!(
            std::fs::read(place.report("owner/rerun.json")).unwrap(),
            fixture_report("ci"),
            "attempt 2's report is written for {artifact}"
        );
        let record = place.json("owner/rerun.fetch.json");
        assert_eq!(record["artifact"], artifact);
        assert_eq!(record["report_run"]["run_id"], 9501);
        assert_eq!(record["newest_run"]["uploaded"], true);
        let log = place.gh_log();
        assert!(
            log.contains("api repos/owner/rerun/actions/artifacts/63001/zip"),
            "{log}"
        );
        assert!(!log.contains("artifacts/63002"), "{log}");
        assert_eq!(row(&rows(&output), "owner/rerun")["state"], "fetched");
    }
}

#[test]
fn two_artifacts_of_one_name_created_at_the_same_time_fail_the_row_and_write_nothing() {
    let place = Place::new(&config_of("rules-report", "owner/tied"));
    place.seed("owner/tied.json", "old report\n");
    let output = place.fetch(true);
    assert_exit(&output, 1);
    let rows = rows(&output);
    let tied = row(&rows, "owner/tied");
    assert_eq!(tied["state"], "failed");
    assert_eq!(
        tied["code"],
        "compliance-site::compliance::artifact_unexpected"
    );
    assert_eq!(
        tied["message"],
        "run 9601 holds artifacts 64001 and 64002 named rules-report, both created at 2026-12-25T14:34:08Z, so the fetch cannot tell which is newer"
    );
    assert!(!place.gh_log().contains("/zip"), "{}", place.gh_log());
    assert_eq!(
        std::fs::read_to_string(place.report("owner/tied.json")).unwrap(),
        "old report\n"
    );
    assert!(!place.report("owner/tied.fetch.json").exists());
}

#[test]
fn an_artifact_of_more_than_one_file_fails_the_row_and_leaves_the_old_report() {
    let place = Place::new(&config_of("rules-report", "owner/many"));
    place.seed("owner/many.json", "old report\n");
    let output = place.fetch(true);
    assert_exit(&output, 1);
    let rows = rows(&output);
    let many = row(&rows, "owner/many");
    assert_eq!(many["state"], "failed");
    assert_eq!(
        many["code"],
        "compliance-site::compliance::artifact_unexpected"
    );
    assert_eq!(
        many["message"],
        "the artifact rules-report of run 9701 holds 3 files, and the fetch reads one report"
    );
    assert_eq!(
        std::fs::read_to_string(place.report("owner/many.json")).unwrap(),
        "old report\n"
    );
    assert!(temporaries(&place).is_empty(), "{:?}", temporaries(&place));
}

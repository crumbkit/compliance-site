//! The `[[job]]` entries of standards.toml, through which CI's `compliance`
//! job gives each rule and case the result of the job that checks it. It
//! passes GitHub's `needs` to trew's compliance.yml, whose `trew results
//! from-jobs` gives each rule that the `lane` job's Clippy and tests check
//! that job's result, each rule that a step of the `ui` job checks that
//! one's, and each case of the suite `gates` its own job's. The `file-size`
//! job checks REPO-12 at the commit of the repo-standards index, and its
//! `[[job]]` gives REPO-12 that job's result.

#![cfg(test)]
#![cfg_attr(test, allow(clippy::disallowed_methods, reason = "BASE-5: test code"))]

use std::path::{Path, PathBuf};

/// The rules that the `lane` job checks, in the order of its `[[job]]`'s
/// `judges`.
const LANE_RULES: [&str; 14] = [
    "crumbkit/KIT-2",
    "crumbkit/KIT-4",
    "crumbkit/KIT-5",
    "crumbkit/KIT-6",
    "crumbkit/KIT-7",
    "crumbkit/KIT-8",
    "crumbkit/KIT-9",
    "crumbkit/KIT-PROC-1",
    "crumbkit/KIT-USE-2",
    "rust-standards/BASE-5",
    "rust-standards/BASE-21",
    "rust-standards/BASE-50",
    "rust-standards/PROC-1",
    "typescript-standards/EMB-5",
];

/// The rules that the `ui` job checks, in the order of its `[[job]]`'s
/// `judges`, each with the line of ci.yml that runs its check.
const UI_RULES: [(&str, &str); 3] = [
    ("typescript-standards/BASE-2", "run: pnpm run lint"),
    ("typescript-standards/BASE-11", "run: pnpm run knip"),
    (
        "typescript-standards/BASE-21",
        "run: pnpm run schemas --check",
    ),
];

/// The rules bound in rust-standards.toml and ui/typescript-standards.toml
/// that `trew report` judges by the version pin in their index.
const PINNED_RULES: [&str; 2] = ["rust-standards/BASE-58", "typescript-standards/BASE-35"];

/// The jobs that a `[[job]]` names and that are each a case of the suite
/// `gates`, in the order of the entries. The `file-size` job's entry comes
/// after them.
const JOBS: [&str; 3] = ["lane", "contract", "ui"];

/// trew's reusable workflow, which the `compliance` job calls.
const COMPLIANCE_YML: &str = "crumbkit/trew/.github/workflows/compliance.yml";

/// The commit of crumbkit/trew's tag v0.9.0, which the `compliance` job
/// pins. Its compliance.yml takes `needs` and reads `trew/standards/v3`.
const TREW_V0_9_0: &str = "16e6aa0a8a2824a3da36bc54a9dad624fff3eac2";

/// The repository's root.
fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).to_path_buf()
}

/// Returns standards.toml.
fn standards() -> toml::Table {
    let text = std::fs::read_to_string(root().join("standards.toml")).unwrap();
    toml::from_str(&text).unwrap()
}

/// Returns each `[[job]]` of standards.toml as its name and its `judges`,
/// in order.
fn jobs() -> Vec<(String, Vec<String>)> {
    standards()
        .get("job")
        .and_then(toml::Value::as_array)
        .map(|jobs| {
            jobs.iter()
                .map(|job| {
                    let judges: Vec<String> = job["judges"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(|id| id.as_str().unwrap().to_owned())
                        .collect();
                    (job["name"].as_str().unwrap().to_owned(), judges)
                })
                .collect()
        })
        .unwrap_or_default()
}

/// Returns every id that a `[[job]]` judges and that starts with `prefix`,
/// in the order of the entries.
fn judged(prefix: &str) -> Vec<String> {
    jobs()
        .into_iter()
        .flat_map(|(_, judges)| judges)
        .filter(|id| id.starts_with(prefix))
        .collect()
}

/// Returns ci.yml.
fn ci() -> String {
    std::fs::read_to_string(root().join(".github/workflows/ci.yml")).unwrap()
}

/// Returns the lines of the job `job` in ci.yml, trimmed and without
/// comments: the lines after its key, which is indented by two spaces, up
/// to the next line indented by less than four.
///
/// This reads lines because compliance-site has no YAML parser among its
/// dependencies. It misses a job key in quotes and any other indentation. A
/// YAML dev-dependency replaces it once a test needs more of the file.
fn job_lines(job: &str) -> Vec<String> {
    let key = format!("  {job}:");
    ci().lines()
        .skip_while(|line| *line != key)
        .skip(1)
        .take_while(|line| line.is_empty() || line.starts_with("    "))
        .map(|line| line.trim().to_owned())
        .filter(|line| !line.starts_with('#'))
        .collect()
}

#[test]
fn each_job_judges_the_rules_it_checks_and_each_gates_job_then_its_own_case() {
    assert_eq!(
        standards()["schema"].as_str(),
        Some("trew/standards/v3"),
        "`[[job]]` needs trew/standards/v3"
    );
    let mut lane: Vec<&str> = LANE_RULES.to_vec();
    lane.push("gates/lane");
    let mut ui: Vec<&str> = UI_RULES.map(|(rule, _)| rule).to_vec();
    ui.push("gates/ui");
    let expected = [
        ("lane", lane),
        ("contract", vec!["gates/contract"]),
        ("ui", ui),
        ("file-size", vec!["repo-standards/REPO-12"]),
    ];
    let owned = jobs();
    let entries: Vec<(&str, Vec<&str>)> = owned
        .iter()
        .map(|(job, ids)| (job.as_str(), ids.iter().map(String::as_str).collect()))
        .collect();
    assert_eq!(entries, expected);
}

#[test]
fn the_gates_cases_have_job_entries_before_file_size_and_gate_and_compliance_need_them() {
    let standards = standards();
    let [suite] = standards["suite"].as_array().unwrap().as_slice() else {
        panic!("one suite");
    };
    assert_eq!(suite["name"].as_str(), Some("gates"));
    let cases: Vec<&str> = suite["cases"]
        .as_array()
        .unwrap()
        .iter()
        .map(|case| case.as_str().unwrap())
        .collect();
    assert_eq!(cases, JOBS);
    let names: Vec<String> = jobs().into_iter().map(|(name, _)| name).collect();
    assert_eq!(names, [JOBS[0], JOBS[1], JOBS[2], "file-size"]);
    let gate = format!("needs: [{}, file-size]", JOBS.join(", "));
    assert!(job_lines("gate").contains(&gate), "gate has no `{gate}`");
    let compliance = format!("needs: [{}, file-size]", JOBS.join(", "));
    assert!(
        job_lines("compliance").contains(&compliance),
        "compliance has no `{compliance}`"
    );
}

/// Runs the script of the `gate` job's one step with `/bin/sh -e`, as
/// GitHub runs it with `bash -e`, with `results` as the results of `lane`,
/// `contract`, `ui` and `file-size` and `event` as the event's name, and
/// returns whether it passed.
#[cfg(unix)]
fn gate_passes(results: [&str; 4], event: &str) -> bool {
    let lines = job_lines("gate");
    let script: Vec<&str> = lines
        .iter()
        .skip_while(|line| *line != "run: |")
        .skip(1)
        .map(String::as_str)
        .collect();
    assert!(
        !script.is_empty(),
        "the `gate` job has no script: {lines:#?}"
    );
    let [lane, contract, ui, file_size] = results;
    std::process::Command::new("/bin/sh")
        .args(["-e", "-c", &script.join("\n")])
        .env("LANE", lane)
        .env("CONTRACT", contract)
        .env("UI", ui)
        .env("FILE_SIZE", file_size)
        .env("EVENT", event)
        .status()
        .unwrap()
        .success()
}

/// The ruleset requires `gate`, so `gate` fails unless `file-size`
/// succeeded: a failed, cancelled or skipped `file-size` job fails it on a
/// pull request and in a `merge_group` run. A skipped one passes only in
/// other runs, such as a run started by hand on a branch other than main,
/// which skips `file-size`.
#[cfg(unix)]
#[test]
fn the_gate_fails_on_a_pull_request_unless_file_size_succeeded() {
    let lines = job_lines("gate");
    for line in [
        "if: always() && github.event_name != 'schedule'",
        "FILE_SIZE: ${{ needs.file-size.result }}",
        "EVENT: ${{ github.event_name }}",
    ] {
        assert!(
            lines.iter().any(|each| each == line),
            "no `{line}` in {lines:#?}"
        );
    }
    let ok = "success";
    for event in ["pull_request", "merge_group", "push", "workflow_dispatch"] {
        assert!(
            gate_passes([ok, ok, ok, ok], event),
            "{event}: all succeeded"
        );
        for result in ["failure", "cancelled"] {
            assert!(
                !gate_passes([ok, ok, ok, result], event),
                "{event}: file-size {result}"
            );
            assert!(
                !gate_passes([result, ok, ok, ok], event),
                "{event}: lane {result}"
            );
        }
        assert!(
            !gate_passes([ok, ok, "skipped", ok], event),
            "{event}: ui skipped"
        );
    }
    for event in ["pull_request", "merge_group"] {
        assert!(
            !gate_passes([ok, ok, ok, "skipped"], event),
            "{event}: file-size skipped"
        );
    }
    for event in ["push", "workflow_dispatch"] {
        assert!(
            gate_passes([ok, ok, ok, "skipped"], event),
            "{event}: file-size skipped"
        );
    }
}

#[test]
fn the_compliance_job_passes_needs_to_trew_v0_9_0_in_each_run_on_main_outside_pull_requests() {
    let lines = job_lines("compliance");
    let uses = format!("uses: {COMPLIANCE_YML}@{TREW_V0_9_0} # v0.9.0");
    assert!(lines.contains(&uses), "no `{uses}` in {lines:#?}");
    for condition in [
        "if: >-",
        "!cancelled()",
        "&& github.event_name != 'pull_request'",
        "&& github.event_name != 'merge_group'",
        "&& github.ref == 'refs/heads/main'",
    ] {
        assert!(
            lines.iter().any(|line| line == condition),
            "no `{condition}` in {lines:#?}"
        );
    }
    let needs = "needs: ${{ toJSON(needs) }}";
    assert!(
        lines.iter().any(|line| line == needs),
        "no `{needs}` in {lines:#?}"
    );
    assert!(
        !lines.iter().any(|line| line.contains("results-artifact")),
        "the `compliance` job passes no results artifact: {lines:#?}"
    );
}

#[test]
fn no_job_or_script_of_compliance_site_writes_a_results_file() {
    assert!(
        job_lines("results").is_empty(),
        "ci.yml has no `results` job"
    );
    assert!(
        !ci().contains("compliance-results"),
        "ci.yml names no results script or artifact"
    );
    assert!(
        !root().join("scripts/compliance-results.sh").exists(),
        "trew's `results from-jobs` takes the place of scripts/compliance-results.sh"
    );
}

#[test]
fn each_job_of_the_gates_suite_runs_on_every_event_that_compliance_runs_on() {
    for job in JOBS {
        let condition = job_lines(job)
            .into_iter()
            .take_while(|line| line != "steps:")
            .find(|line| line.starts_with("if:"));
        assert_eq!(condition, None, "{job} would be skipped in some runs");
    }
}

/// Returns the rules that the adoption map `file` binds, each named with
/// its `standard`.
fn bound_rules(file: &str, standard: &str) -> Vec<String> {
    let text = std::fs::read_to_string(root().join(file)).unwrap();
    let map: toml::Table = toml::from_str(&text).unwrap();
    let mut rules: Vec<String> = map["binding"]
        .as_array()
        .unwrap()
        .iter()
        .map(|binding| format!("{standard}/{}", binding["rule"].as_str().unwrap()))
        .collect();
    rules.sort();
    rules
}

/// Returns the rules that a `[[review]]` of standards.toml judges.
fn reviewed_rules() -> Vec<String> {
    standards()
        .get("review")
        .and_then(toml::Value::as_array)
        .map(|reviews| {
            reviews
                .iter()
                .map(|review| review["rule"].as_str().unwrap().to_owned())
                .collect()
        })
        .unwrap_or_default()
}

#[test]
fn every_bound_crumbkit_rule_takes_the_lane_jobs_result_or_a_review_and_never_both() {
    let by_jobs = judged("crumbkit/");
    let reviewed: Vec<String> = reviewed_rules()
        .into_iter()
        .filter(|rule| rule.starts_with("crumbkit/"))
        .collect();
    for rule in &reviewed {
        assert!(
            !by_jobs.contains(rule),
            "{rule} takes both a review and the lane job's result"
        );
    }
    let mut covered: Vec<String> = by_jobs.into_iter().chain(reviewed).collect();
    covered.sort();
    assert_eq!(covered, bound_rules("crumbkit-standards.toml", "crumbkit"));
}

#[test]
fn every_bound_rust_or_typescript_rule_is_judged_once() {
    let mut covered: Vec<String> = ["rust-standards/", "typescript-standards/"]
        .into_iter()
        .flat_map(judged)
        .chain(
            reviewed_rules()
                .into_iter()
                .filter(|rule| !rule.starts_with("crumbkit/")),
        )
        .chain(PINNED_RULES.map(str::to_owned))
        .collect();
    covered.sort();
    let mut bound = bound_rules("rust-standards.toml", "rust-standards");
    bound.extend(bound_rules(
        "ui/typescript-standards.toml",
        "typescript-standards",
    ));
    assert_eq!(covered, bound);
}

#[test]
fn the_lane_job_calls_the_shared_lane_whose_clippy_and_tests_check_its_rules() {
    assert!(
        job_lines("lane").iter().any(|line| {
            line.starts_with("uses: crumbkit/rust-standards/.github/workflows/rust-lane.yml@")
        }),
        "the `lane` job calls the shared lane"
    );
}

/// Asserts that `lines`, a job of ci.yml, runs `run` in a step that can
/// neither fail without failing the job nor be skipped.
fn assert_step_decides_the_job(lines: &[String], rule: &str, run: &str) {
    assert!(
        !lines.iter().any(|line| line
            .trim_start_matches("- ")
            .starts_with("continue-on-error:")),
        "{rule}: a step may fail without failing the job: {lines:#?}"
    );
    let steps: Vec<&[String]> = lines
        .chunk_by(|_, next| !next.starts_with("- "))
        .filter(|step| step.iter().any(|line| line.trim_start_matches("- ") == run))
        .collect();
    let [step] = steps.as_slice() else {
        panic!("{rule}: not one step with `{run}` in {lines:#?}");
    };
    assert!(
        !step
            .iter()
            .any(|line| line.trim_start_matches("- ").starts_with("if:")),
        "{rule}: the step may be skipped: {step:#?}"
    );
}

#[test]
fn the_ui_job_runs_the_check_of_each_of_its_rules() {
    let lines = job_lines("ui");
    for (rule, run) in UI_RULES {
        assert_step_decides_the_job(&lines, rule, run);
    }
}

/// REPO-12: the `file-size` job runs crumbkit/standards' file-size.yml on
/// each pull request, in the merge queue and in each run on main. That
/// workflow downloads bin/file-size from the commit that
/// standards/repo-standards.toml names, so the job pins file-size.yml at the
/// same commit, and the index lists REPO-12.
#[test]
fn the_file_size_job_runs_on_pull_requests_in_the_merge_queue_and_on_main_at_the_index_commit() {
    let text = std::fs::read_to_string(root().join("standards/repo-standards.toml")).unwrap();
    let index: toml::Table = toml::from_str(&text).unwrap();
    let commit = index["commit"].as_str().expect("the index names a commit");
    assert!(
        index["rules"]
            .as_table()
            .is_some_and(|rules| rules.contains_key("REPO-12")),
        "the index lists REPO-12"
    );
    let lines = job_lines("file-size");
    assert!(
        lines.contains(
            &"if: github.event_name == 'pull_request' || github.event_name == 'merge_group' \
              || github.ref == 'refs/heads/main'"
                .to_owned()
        ),
        "the `file-size` job runs on pull requests, in the merge queue and on main: {lines:?}"
    );
    assert!(
        lines.contains(&format!(
            "uses: crumbkit/standards/.github/workflows/file-size.yml@{commit}"
        )),
        "the `file-size` job calls file-size.yml at the index's commit {commit}: {lines:?}"
    );
}

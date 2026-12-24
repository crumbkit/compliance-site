use std::path::PathBuf;

use super::{ArtifactName, BranchName, GH_DOWNLOAD_LIMIT, GH_TIME_LIMIT, GhQuery, WorkflowName};
use crate::commit::{Commit, PinCommit};
use crate::compliance::RepositoryName;

/// The names every query of the tests uses.
struct Names {
    repository: RepositoryName,
    workflow: WorkflowName,
    artifact: ArtifactName,
    branch: BranchName,
    commit: Commit,
    pin: PinCommit,
}

impl Names {
    fn new() -> Self {
        Self {
            repository: RepositoryName::parse("owner/app").unwrap(),
            workflow: WorkflowName::new("ci.yml").unwrap(),
            artifact: ArtifactName::new("rules-report").unwrap(),
            branch: BranchName::new("release/1.0").unwrap(),
            commit: Commit::new(&"a".repeat(40)).unwrap(),
            pin: PinCommit::new("d721385").unwrap(),
        }
    }

    /// Each query, with the words gh received for it before the names were
    /// typed, and its time limit.
    fn queries(&self) -> Vec<(GhQuery<'_>, Vec<String>, std::time::Duration)> {
        let words = |words: &[&str]| words.iter().map(|word| (*word).to_owned()).collect();
        vec![
            (GhQuery::Version, words(&["--version"]), GH_TIME_LIMIT),
            (
                GhQuery::Runs {
                    repository: &self.repository,
                    workflow: &self.workflow,
                    branch: &self.branch,
                },
                words(&[
                    "api",
                    "--method",
                    "GET",
                    "repos/owner/app/actions/workflows/ci.yml/runs",
                    "-f",
                    "branch=release/1.0",
                    "-f",
                    "status=completed",
                    "-f",
                    "per_page=10",
                ]),
                GH_TIME_LIMIT,
            ),
            (
                GhQuery::Artifacts {
                    repository: &self.repository,
                    run_id: 42,
                    artifact: &self.artifact,
                },
                words(&[
                    "api",
                    "--method",
                    "GET",
                    "repos/owner/app/actions/runs/42/artifacts",
                    "-f",
                    "name=rules-report",
                ]),
                GH_TIME_LIMIT,
            ),
            (
                GhQuery::Download {
                    repository: &self.repository,
                    run_id: 42,
                    artifact: &self.artifact,
                    dir: PathBuf::from("/reports/owner/.fetch-x"),
                },
                words(&[
                    "run",
                    "download",
                    "42",
                    "--repo=owner/app",
                    "--name=rules-report",
                    "--dir=/reports/owner/.fetch-x",
                ]),
                GH_DOWNLOAD_LIMIT,
            ),
            (
                GhQuery::Compare {
                    repository: &self.repository,
                    base: &self.commit,
                    branch: &self.branch,
                },
                vec![
                    "api".to_owned(),
                    format!("repos/owner/app/compare/{}...release%2F1.0", "a".repeat(40)),
                    "--jq".to_owned(),
                    ".ahead_by".to_owned(),
                ],
                GH_TIME_LIMIT,
            ),
            (
                GhQuery::Releases {
                    repository: &self.repository,
                },
                words(&[
                    "api",
                    "--paginate",
                    "repos/owner/app/releases?per_page=100",
                    "--jq",
                    ".[] | select(.draft | not) | {tag_name, published_at, prerelease}",
                ]),
                GH_TIME_LIMIT,
            ),
            (
                GhQuery::MainCommit {
                    repository: &self.repository,
                },
                words(&["api", "repos/owner/app/commits/main", "--jq", ".sha"]),
                GH_TIME_LIMIT,
            ),
            (
                GhQuery::ProfileCommits {
                    repository: &self.repository,
                    head: &self.commit,
                },
                vec![
                    "api".to_owned(),
                    "--paginate".to_owned(),
                    format!(
                        "repos/owner/app/commits?sha={}&path=profiles&per_page=100",
                        "a".repeat(40)
                    ),
                    "--jq".to_owned(),
                    ".[] | select((.parents | length) < 2) | .sha".to_owned(),
                ],
                GH_TIME_LIMIT,
            ),
            (
                GhQuery::CommitsAfter {
                    repository: &self.repository,
                    base: &self.pin,
                    head: &self.commit,
                },
                vec![
                    "api".to_owned(),
                    "--paginate".to_owned(),
                    format!(
                        "repos/owner/app/compare/d721385...{}?per_page=100",
                        "a".repeat(40)
                    ),
                    "--jq".to_owned(),
                    "{status, total_commits, commits: [.commits[].sha]}".to_owned(),
                ],
                GH_TIME_LIMIT,
            ),
        ]
    }
}

#[test]
fn every_query_gives_gh_its_own_words() {
    let names = Names::new();
    for (query, expected, _) in names.queries() {
        let words: Vec<String> = query
            .words()
            .into_iter()
            .map(|word| word.into_string().unwrap())
            .collect();
        assert_eq!(words, expected, "{query:?}");
    }
}

#[test]
fn a_download_has_its_own_time_limit_and_every_other_query_the_api_limit() {
    let names = Names::new();
    for (query, _, limit) in names.queries() {
        assert_eq!(query.limit(), limit, "{query:?}");
    }
}

#[test]
fn a_workflow_or_artifact_name_keeps_the_plain_name_rule() {
    for good in ["ci.yml", "rules-report", "a_b.c", &"a".repeat(255)] {
        assert!(WorkflowName::new(good).is_some(), "{good}");
        assert!(ArtifactName::new(good).is_some(), "{good}");
    }
    for bad in [
        "",
        "-x",
        "--jq",
        "../ci.yml",
        "a/b",
        "a b",
        "ci\n",
        "é",
        &"a".repeat(256),
    ] {
        assert!(WorkflowName::new(bad).is_none(), "{bad:?}");
        assert!(ArtifactName::new(bad).is_none(), "{bad:?}");
    }
}

#[test]
fn a_branch_keeps_the_branch_rule() {
    for good in ["main", "release/1.0", "feature/é", &"a".repeat(255)] {
        assert!(BranchName::new(good).is_some(), "{good}");
    }
    for bad in ["", "-main", "a b", "main\n", "main\u{1b}", &"a".repeat(256)] {
        assert!(BranchName::new(bad).is_none(), "{bad:?}");
    }
}

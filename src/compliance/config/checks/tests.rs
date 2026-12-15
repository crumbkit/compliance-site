use std::path::PathBuf;

use crate::compliance::config::{Config, Origin, ProblemKind, Source};

/// A config whose one repository's source is `source`, on line 8.
fn config(source: &str) -> String {
    format!(
        "schema = \"compliance-site/config/v1\"\ntitle = \"Compliance\"\n[imposed]\nname = \"controls\"\nfrom = \"owner/controls\"\n[[repositories]]\nname = \"owner/home\"\nsource = {source}\n"
    )
}

/// A config whose `[source]` table holds `lines`, from line 4, and whose one
/// repository names its own path source.
fn default_source(lines: &str) -> String {
    format!(
        "schema = \"compliance-site/config/v1\"\ntitle = \"Compliance\"\n[source]\n{lines}[imposed]\nname = \"controls\"\nfrom = \"owner/controls\"\n[[repositories]]\nname = \"owner/home\"\nsource = {{ kind = \"path\", path = \"home.json\" }}\n"
    )
}

/// Returns the line and message of the refusal of `text` from `origin`.
fn refused(text: &str, origin: Origin) -> (Option<usize>, String) {
    let problem = Config::parse_from(text, origin).unwrap_err();
    assert_eq!(problem.kind, ProblemKind::Invalid, "{}", problem.message);
    (problem.line, problem.message)
}

/// The sources that a config record may not name, because each reaches
/// outside the directory compliance-site started in.
const ESCAPING: [&str; 2] = [
    "{ kind = \"path\", path = \"/etc/hosts\" }",
    "{ kind = \"path\", path = \"reports/../../secret.json\" }",
];

#[test]
fn a_config_record_refuses_a_path_that_is_absolute_or_climbs_out_at_the_path_line() {
    for (source, value) in ESCAPING
        .iter()
        .zip(["/etc/hosts", "reports/../../secret.json"])
    {
        let (line, message) = refused(&config(source), Origin::Record);
        assert_eq!(line, Some(8), "{source}: {message}");
        assert_eq!(
            message,
            format!(
                "a config record's path is {value:?}, which is absolute or holds .., and a record's path names a place under the directory compliance-site started in"
            )
        );
    }
}

#[test]
fn a_config_record_refuses_an_escaping_path_in_the_source_table_at_its_own_line() {
    let text = default_source("kind = \"path\"\npath = \"/etc/hosts\"\n");
    assert_eq!(refused(&text, Origin::Record).0, Some(5));
}

#[test]
fn a_config_file_may_name_a_path_that_is_absolute_or_climbs_out() {
    for source in ESCAPING {
        assert!(
            Config::parse_from(&config(source), Origin::File).is_ok(),
            "{source}"
        );
    }
}

#[test]
fn a_config_record_accepts_a_path_under_the_launch_directory() {
    let source = "{ kind = \"path\", path = \"reports/home.json\" }";
    let config = Config::parse_from(&config(source), Origin::Record).unwrap();
    assert_eq!(
        config.repositories[0].source,
        Some(Source::Path {
            path: PathBuf::from("reports/home.json")
        })
    );
}

#[test]
fn a_github_artifact_source_is_read_into_its_names() {
    let source = "{ kind = \"github-artifact\", workflow = \"ci.yml\", artifact = \"rules-report\", branch = \"release/1.0\" }";
    let config = Config::parse(&config(source)).unwrap();
    let Some(Source::GithubArtifact {
        workflow,
        artifact,
        branch,
    }) = &config.repositories[0].source
    else {
        panic!("{:?}", config.repositories[0].source);
    };
    assert_eq!(
        (workflow.as_str(), artifact.as_str(), branch.as_str()),
        ("ci.yml", "rules-report", "release/1.0")
    );
}

#[test]
fn a_github_artifact_source_missing_a_key_is_refused_at_its_kind_line() {
    for (key, source) in [
        (
            "workflow",
            "{ kind = \"github-artifact\", artifact = \"r\", branch = \"main\" }",
        ),
        (
            "artifact",
            "{ kind = \"github-artifact\", workflow = \"ci.yml\", branch = \"main\" }",
        ),
        (
            "branch",
            "{ kind = \"github-artifact\", workflow = \"ci.yml\", artifact = \"r\" }",
        ),
    ] {
        assert_eq!(
            refused(&config(source), Origin::File),
            (
                Some(8),
                format!(
                    "the source of repository owner/home has kind github-artifact and names no {key}; a github-artifact source names its workflow, artifact and branch"
                )
            )
        );
    }
}

#[test]
fn a_source_table_missing_a_key_is_refused_at_its_kind_line_though_no_repository_uses_it() {
    let text =
        default_source("workflow = \"ci.yml\"\nkind = \"github-artifact\"\nartifact = \"r\"\n");
    assert_eq!(
        refused(&text, Origin::File),
        (
            Some(5),
            "[source] has kind github-artifact and names no branch; a github-artifact source names its workflow, artifact and branch".to_owned()
        )
    );
}

#[test]
fn a_workflow_or_artifact_that_breaks_the_name_rule_is_refused_at_its_line() {
    for (key, value) in [
        ("workflow", "-x"),
        ("workflow", "../ci.yml"),
        ("workflow", ""),
        ("artifact", "--jq"),
        ("artifact", "a b"),
    ] {
        // `kind` is on line 4, `workflow` on 5 and `artifact` on 6.
        let (workflow, artifact, line) = if key == "workflow" {
            (value, "r", 5)
        } else {
            ("ci.yml", value, 6)
        };
        let text = default_source(&format!(
            "kind = \"github-artifact\"\nworkflow = {workflow:?}\nartifact = {artifact:?}\nbranch = \"main\"\n"
        ));
        let article = if key == "artifact" { "an" } else { "a" };
        assert_eq!(
            refused(&text, Origin::File),
            (
                Some(line),
                format!(
                    "[source] names the {key} {value:?}, and {article} {key} is 1 to 255 letters, digits, dots, dashes and underscores that does not start with a dash"
                )
            ),
            "{key} = {value:?}"
        );
    }
}

#[test]
fn a_name_of_256_characters_is_refused_and_one_of_255_is_read() {
    let long = "a".repeat(256);
    let source = format!(
        "{{ kind = \"github-artifact\", workflow = \"{long}\", artifact = \"r\", branch = \"main\" }}"
    );
    assert_eq!(refused(&config(&source), Origin::File).0, Some(8));
    let source = source.replace(&long, &"a".repeat(255));
    assert!(Config::parse(&config(&source)).is_ok());
}

#[test]
fn a_branch_that_breaks_the_branch_rule_is_refused_at_its_line() {
    for value in ["-main", "a b", ""] {
        let source = format!(
            "{{ kind = \"github-artifact\", workflow = \"ci.yml\", artifact = \"r\", branch = {value:?} }}"
        );
        assert_eq!(
            refused(&config(&source), Origin::File),
            (
                Some(8),
                format!(
                    "the source of repository owner/home names the branch {value:?}, and a branch is 1 to 255 characters with no space or control character that does not start with a dash"
                )
            ),
        );
    }
}

#[test]
fn a_control_character_in_a_refused_value_prints_escaped() {
    let text = default_source(
        "kind = \"github-artifact\"\nworkflow = \"ci.yml\"\nartifact = \"r\"\nbranch = \"main\\u001b[2J\"\n",
    );
    let (line, message) = refused(&text, Origin::File);
    assert_eq!(line, Some(7));
    assert!(
        message.starts_with("[source] names the branch \"main\\u{1b}[2J\", "),
        "{message}"
    );
    assert!(!message.contains('\u{1b}'), "{message}");
}

#[test]
fn a_path_source_with_no_path_is_refused_at_its_kind_line() {
    assert_eq!(
        refused(&config("{ kind = \"path\" }"), Origin::File),
        (
            Some(8),
            "the source of repository owner/home has kind path and names no path".to_owned()
        )
    );
    let text = default_source("every_hours = 6\nkind = \"path\"\n");
    assert_eq!(
        refused(&text, Origin::File),
        (
            Some(5),
            "[source] has kind path and names no path".to_owned()
        )
    );
}

#[test]
fn a_url_source_is_read_without_its_url() {
    let config = Config::parse(&config("{ kind = \"url\" }")).unwrap();
    assert_eq!(config.repositories[0].source, Some(Source::Url));
}

#[test]
fn a_repository_without_a_source_of_its_own_takes_the_source_table() {
    let text = default_source(
        "kind = \"github-artifact\"\nworkflow = \"ci.yml\"\nartifact = \"r\"\nbranch = \"main\"\n",
    )
    .replace("source = { kind = \"path\", path = \"home.json\" }\n", "");
    let config = Config::parse(&text).unwrap();
    assert!(matches!(
        config.repositories[0].source,
        Some(Source::GithubArtifact { .. })
    ));
}

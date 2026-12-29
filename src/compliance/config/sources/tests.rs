//! Unit tests of the sources of pinned standards that a config names.

use crate::compliance::config::{Config, ProblemKind, RepositoryName};

/// A config of `version` with one repository on lines 1 to 8, or 7 for v1,
/// whose repository has no kind, and `rest` after them.
fn config(version: u8, rest: &str) -> String {
    let kind = if version == 1 {
        ""
    } else {
        "kind = \"service\"\n"
    };
    format!(
        "schema = \"compliance-site/config/v{version}\"\ntitle = \"platform\"\n[imposed]\nname = \"controls\"\nfrom = \"Acme/Controls\"\n[[repositories]]\nname = \"acme/app\"\n{kind}{rest}"
    )
}

/// Whether `config` names `source`.
fn names(config: &Config, source: &str) -> bool {
    config.names_source(&RepositoryName::parse(source).unwrap())
}

#[test]
fn a_config_names_the_imposed_sets_repository_in_every_version() {
    for version in [1, 2, 3] {
        let read = Config::parse(&config(version, "")).unwrap();
        assert!(names(&read, "acme/controls"), "config v{version}");
        assert!(!names(&read, "acme/app"), "a repository is no source");
        assert!(!names(&read, "acme/standards"), "config v{version}");
    }
}

#[test]
fn a_v3_config_names_each_listed_source_in_any_case() {
    let read = Config::parse(&config(
        3,
        "[standards]\nsources = [\"Acme/Standards\", \"acme/crumbs\"]\n",
    ))
    .unwrap();
    for source in [
        "acme/standards",
        "ACME/STANDARDS",
        "acme/crumbs",
        "acme/controls",
    ] {
        assert!(names(&read, source), "{source}");
    }
    assert!(!names(&read, "acme/standards.fetch"));
    assert!(!names(&read, "acme/app"));
}

#[test]
fn an_empty_table_names_no_source() {
    for rest in ["[standards]\n", "[standards]\nsources = []\n"] {
        let read = Config::parse(&config(3, rest)).unwrap();
        assert_eq!(read.standard_sources, []);
    }
}

#[test]
fn an_entry_that_breaks_a_rule_is_refused_at_its_line() {
    for (sources, line, words) in [
        (
            "[\"acme/a\",\n\"acme\"]",
            11,
            "names \"acme\", which is not a name of the form owner/repo",
        ),
        (
            "[\"https://github.com/acme/a\"]",
            10,
            "which is not a name of the form owner/repo",
        ),
        (
            "[\"acme/a\",\n\"acme/b\",\n\"Acme/A\"]",
            12,
            "names \"Acme/A\" twice",
        ),
    ] {
        let problem =
            Config::parse(&config(3, &format!("[standards]\nsources = {sources}\n"))).unwrap_err();
        assert_eq!(problem.kind, ProblemKind::Invalid, "{sources}");
        assert_eq!(problem.line, Some(line), "{sources}: {}", problem.message);
        assert!(problem.message.contains(words), "{}", problem.message);
    }
}

#[test]
fn an_older_config_has_no_such_table() {
    for version in [1, 2] {
        let problem = Config::parse(&config(version, "[standards]\nsources = []\n")).unwrap_err();
        assert!(
            problem.message.contains("unknown field `standards`"),
            "{}",
            problem.message
        );
    }
}

use crate::compliance::config::{Config, ProblemKind};

/// A config whose first line is `schema`, with `rest` after its other keys.
fn config(schema: &str, rest: &str) -> String {
    format!(
        "{schema}\ntitle = \"Compliance\"\nimposed = {{ name = \"controls\", from = \"owner/controls\" }}\n{rest}"
    )
}

/// The `schema` line of a config compliance-site reads.
const SCHEMA: &str = "schema = \"compliance-site/config/v1\"";

/// The `schema` line of a config compliance-site 0.1.0 read.
const OLD_SCHEMA: &str = "schema = \"flightdeck/compliance-config/v1\"";

/// The kind of the problem that `text` is refused for.
fn refused(text: &str) -> ProblemKind {
    Config::parse(text).unwrap_err().kind
}

#[test]
fn a_board_kind_is_refused_at_its_own_line_in_each_way_toml_writes_a_source() {
    for (rest, line) in [
        ("[source]\nboard = \"home\"\nkind = \"board\"\n", 6),
        ("source.kind = \"board\"\nrepositories = []\n", 4),
        (
            "[[repositories]]\nname = \"owner/home\"\nsource.board = \"home\"\nsource.kind = \"board\"\n",
            7,
        ),
        (
            "[[repositories]]\nname = \"owner/home\"\n[repositories.source]\nkind = 'board'\n",
            7,
        ),
    ] {
        assert_eq!(
            refused(&config(SCHEMA, rest)),
            ProblemKind::BoardSource { line },
            "{rest}"
        );
    }
}

#[test]
fn the_same_sources_of_the_path_kind_are_read() {
    for rest in [
        "repositories = []\n[source]\npath = \"home.json\"\nkind = \"path\"\n",
        "source.kind = \"path\"\nsource.path = \"home.json\"\nrepositories = []\n",
        "[[repositories]]\nname = \"owner/home\"\nsource.path = \"home.json\"\nsource.kind = \"path\"\n",
        "[[repositories]]\nname = \"owner/home\"\n[repositories.source]\nkind = 'path'\npath = 'home.json'\n",
    ] {
        assert!(Config::parse(&config(SCHEMA, rest)).is_ok(), "{rest}");
    }
}

#[test]
fn suites_whose_runs_come_from_a_board_are_read() {
    let text = config(
        SCHEMA,
        "repositories = []\n[audits]\nkind = \"board\"\npath = \"home\"\n",
    );
    assert!(Config::parse(&text).is_ok());
}

#[test]
fn the_old_id_is_refused_before_a_board_source_and_before_a_key_the_config_does_not_know() {
    for rest in [
        "[source]\nkind = \"board\"\nboard = \"home\"\n",
        "unknown = 1\n",
    ] {
        assert_eq!(
            refused(&config(OLD_SCHEMA, rest)),
            ProblemKind::OldSchema { line: 1 },
            "{rest}"
        );
    }
}

#[test]
fn a_board_source_is_refused_before_a_key_of_the_wrong_type() {
    let text = config(
        SCHEMA,
        "[[repositories]]\nname = 1\nsource = 2\n[[repositories]]\nname = \"owner/home\"\nsource = { kind = \"board\" }\n",
    );
    assert_eq!(refused(&text), ProblemKind::BoardSource { line: 9 });
}

#[test]
fn a_schema_or_a_source_of_the_wrong_type_is_left_to_the_typed_read() {
    for (schema, rest, line) in [
        ("schema = 1", "repositories = []\n", 1),
        (SCHEMA, "source = \"board\"\nrepositories = []\n", 4),
        (SCHEMA, "repositories = \"board\"\n", 4),
    ] {
        let problem = Config::parse(&config(schema, rest)).unwrap_err();
        assert_eq!(problem.kind, ProblemKind::Invalid, "{rest}");
        assert_eq!(problem.line, Some(line), "{}", problem.message);
    }
}

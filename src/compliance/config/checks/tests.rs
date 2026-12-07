use crate::compliance::config::{Config, Origin, ProblemKind};

/// A config whose one repository's source is `source`.
fn config(source: &str) -> String {
    format!(
        "schema = \"compliance-site/config/v1\"\ntitle = \"Compliance\"\n[imposed]\nname = \"controls\"\nfrom = \"owner/controls\"\n[[repositories]]\nname = \"owner/home\"\nsource = {source}\n"
    )
}

/// The sources that a config record may not name, because each reaches
/// outside the directory flightdeck started in.
const ESCAPING: [&str; 2] = [
    "{ kind = \"path\", path = \"/etc/hosts\" }",
    "{ kind = \"path\", path = \"reports/../../secret.json\" }",
];

#[test]
fn a_config_record_refuses_a_path_that_is_absolute_or_climbs_out() {
    for source in ESCAPING {
        let problem = Config::parse_from(&config(source), Origin::Record).unwrap_err();
        assert_eq!(problem.kind, ProblemKind::Invalid, "{source}");
        assert_eq!(problem.line, Some(6), "{source}: {}", problem.message);
    }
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
    assert!(Config::parse_from(&config(source), Origin::Record).is_ok());
}

//! Unit tests of the problems a config that is not TOML, or not of its
//! version's shape, gives.

use crate::compliance::config::{Config, ProblemKind};

#[test]
fn a_value_of_the_wrong_kind_gives_its_line_and_a_message_on_one_line() {
    // The kind on line 8 is a multi-line string, which toml quotes in its
    // message with the newline inside it.
    let text = "schema = \"compliance-site/config/v3\"\ntitle = \"platform\"\n[imposed]\nname = \"controls\"\nfrom = \"Acme/Controls\"\n[[repositories]]\nname = \"acme/app\"\nkind = \"\"\"serv\nice\"\"\"\n";

    let problem = Config::parse(text).unwrap_err();

    assert_eq!(problem.kind, ProblemKind::Invalid);
    assert_eq!(problem.line, Some(8));
    assert!(
        problem.message.contains("unknown variant `serv ice`"),
        "{}",
        problem.message
    );
    assert!(!problem.message.contains('\n'), "{}", problem.message);
}

#[test]
fn text_that_is_not_toml_gives_the_line_where_it_breaks() {
    let text = "schema = \"compliance-site/config/v3\"\ntitle = \"platform\"\n[imposed\n";

    let problem = Config::parse(text).unwrap_err();

    assert_eq!(problem.kind, ProblemKind::Invalid);
    assert_eq!(problem.line, Some(3));
}

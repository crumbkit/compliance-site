//! Unit tests of what config v2 adds: each key reads, and each refusal
//! names its line.

use super::{Kind, LeftOut, Measure, RollUpPlan};
use crate::compliance::config::{Config, ProblemKind};

/// A v2 config of one repository on lines 1 to 8, with `rest` from line 9.
fn config(rest: &str) -> String {
    format!(
        "schema = \"compliance-site/config/v2\"\ntitle = \"platform\"\n[imposed]\nname = \"controls\"\nfrom = \"owner/controls\"\n[[repositories]]\nname = \"owner/app\"\nkind = \"service\"\n{rest}"
    )
}

/// The plan of the v2 config that ends with `rest`.
fn plan(rest: &str) -> RollUpPlan {
    Config::parse(&config(rest)).unwrap().rollups.unwrap()
}

/// Checks that the v2 config that ends with `rest` is refused at `line`
/// with a message that holds `words`.
fn refused(rest: &str, line: usize, words: &str) {
    let problem = Config::parse(&config(rest)).unwrap_err();
    assert_eq!(problem.kind, ProblemKind::Invalid, "{rest}");
    assert_eq!(problem.line, Some(line), "{rest}: {}", problem.message);
    assert!(
        problem.message.contains(words),
        "{rest}: {}",
        problem.message
    );
}

#[test]
fn a_v2_config_reads_each_kind() {
    for (word, kind) in [
        ("command-line-tool", Kind::CommandLineTool),
        ("service", Kind::Service),
        ("library", Kind::Library),
        ("standard", Kind::Standard),
    ] {
        let text = config("").replace("\"service\"", &format!("\"{word}\""));
        let read = Config::parse(&text).unwrap();
        assert_eq!(read.repositories[0].kind, Some(kind));
    }
}

#[test]
fn a_v2_config_with_no_roll_up_reads_an_empty_plan() {
    assert_eq!(plan(""), RollUpPlan::default());
}

#[test]
fn a_line_counts_groups_adoption_or_nothing() {
    let plan = plan(
        "[[rollup.language]]\nname = \"Rust\"\ndetail = \"rust-standards\"\ngroups = [\"/rules/groups/rust\"]\n[[rollup.language]]\nname = \"Shell\"\nnot_measured = \"No shell standard exists.\"\n[[rollup.concern]]\nname = \"Adoption\"\nadoption = true\n",
    );
    let [rust, shell] = plan.languages.as_slice() else {
        panic!("{plan:?}");
    };
    assert_eq!(rust.detail.as_deref(), Some("rust-standards"));
    let Measure::Groups(groups) = &rust.measure else {
        panic!("{rust:?}");
    };
    assert_eq!(groups[0].id, "/rules/groups/rust");
    assert_eq!(groups[0].line, 12);
    assert_eq!(
        shell.measure,
        Measure::Nothing("No shell standard exists.".to_owned())
    );
    assert_eq!(plan.concerns[0].measure, Measure::Adoption);
}

#[test]
fn a_language_and_a_concern_may_share_a_name() {
    let plan = plan(
        "[[rollup.language]]\nname = \"HTML\"\nnot_measured = \"None.\"\n[[rollup.concern]]\nname = \"HTML\"\nnot_measured = \"None.\"\n",
    );
    assert_eq!(plan.languages[0].name, plan.concerns[0].name);
}

#[test]
fn the_left_out_repositories_read_in_order_with_their_reason() {
    let plan = plan(
        "[[left_out]]\nrepositories = [\"owner/old\", \"owner/older\"]\nreason = \"They are archived.\"\n",
    );
    assert_eq!(
        plan.left_out,
        [LeftOut {
            repositories: vec!["owner/old".to_owned(), "owner/older".to_owned()],
            reason: "They are archived.".to_owned(),
        }]
    );
}

#[test]
fn a_name_and_a_reason_keep_markup_and_control_characters_as_they_are() {
    let plan = plan(
        "[[rollup.language]]\nname = \"<b>Rust</b>\\u0007\"\nnot_measured = \"a </script> b\\u001b[31m\"\n[[left_out]]\nrepositories = [\"owner/old\"]\nreason = \"<img src=x>\\u0000\"\n",
    );
    assert_eq!(plan.languages[0].name, "<b>Rust</b>\u{7}");
    assert_eq!(
        plan.languages[0].measure,
        Measure::Nothing("a </script> b\u{1b}[31m".to_owned())
    );
    assert_eq!(plan.left_out[0].reason, "<img src=x>\0");
}

#[test]
fn a_repository_with_no_kind_is_refused_at_its_entry() {
    refused(
        "[[repositories]]\nname = \"owner/api\"\n",
        9,
        "owner/api names no kind",
    );
}

#[test]
fn a_kind_the_config_does_not_know_is_refused_at_its_line() {
    refused(
        "[[repositories]]\nname = \"owner/api\"\nkind = \"robot\"\n",
        11,
        "robot",
    );
}

#[test]
fn a_line_that_does_not_name_exactly_one_measure_is_refused_at_its_table() {
    for (keys, words) in [
        ("", "exactly one of groups"),
        (
            "groups = [\"/rules/groups/rust\"]\nnot_measured = \"None.\"\n",
            "exactly one of groups",
        ),
        ("groups = []\n", "names no group"),
        ("not_measured = \" \"\n", "empty not_measured"),
    ] {
        for table in ["language", "concern"] {
            refused(
                &format!("\n[[rollup.{table}]]\nname = \"Rust\"\n{keys}"),
                10,
                words,
            );
        }
    }
    refused(
        "[[rollup.concern]]\nname = \"Adoption\"\nadoption = true\nnot_measured = \"None.\"\n",
        9,
        "exactly one of groups, adoption = true or not_measured",
    );
}

#[test]
fn adoption_is_no_key_of_a_language() {
    refused(
        "[[rollup.language]]\nname = \"Rust\"\nadoption = true\n",
        11,
        "adoption",
    );
}

#[test]
fn a_line_with_an_empty_or_repeated_name_is_refused_at_its_table() {
    refused(
        "[[rollup.concern]]\nname = \" \"\nadoption = true\n",
        9,
        "empty name",
    );
    let shell = "[[rollup.language]]\nname = \"Shell\"\nnot_measured = \"None.\"\n";
    refused(&format!("{shell}{shell}"), 12, "are named \"Shell\"");
}

#[test]
fn a_left_out_entry_is_refused_at_the_line_that_breaks_its_rule() {
    for (entry, line, words) in [
        (
            "repositories = [\"owner/old\"]\nreason = \"\"\n",
            9,
            "empty reason",
        ),
        (
            "repositories = []\nreason = \"Old.\"\n",
            9,
            "names no repository",
        ),
        (
            "reason = \"Old.\"\nrepositories = [\n  \"owner/old\",\n  \"<b>\",\n]\n",
            13,
            "owner/repo",
        ),
        (
            "reason = \"Old.\"\nrepositories = [\"Owner/App\"]\n",
            11,
            "is in [[repositories]] too",
        ),
        (
            "reason = \"Old.\"\nrepositories = [\n  \"owner/old\",\n  \"owner/OLD\",\n]\n",
            13,
            "left out twice",
        ),
    ] {
        refused(&format!("[[left_out]]\n{entry}"), line, words);
    }
}

#[test]
fn a_private_entry_reads_its_number_beside_the_named_ones() {
    let named = "[[left_out]]\nrepositories = [\"owner/old\"]\nreason = \"Old.\"\n";
    for (rest, private, entries) in [
        (named.to_owned(), None, 1),
        ("[[left_out]]\nprivate = 1\n".to_owned(), Some(1), 0),
        (format!("[[left_out]]\nprivate = 5\n{named}"), Some(5), 1),
        (
            format!("{named}[[left_out]]\nprivate = 0x10\n"),
            Some(16),
            1,
        ),
    ] {
        let plan = plan(&rest);
        assert_eq!(plan.left_out_private, private, "{rest}");
        assert_eq!(plan.left_out.len(), entries, "{rest}");
    }
}

#[test]
fn a_private_entry_that_names_a_repository_or_a_reason_is_refused_without_the_name() {
    for (entry, words) in [
        (
            "private = 2\nrepositories = [\"owner/hidden\"]\n",
            "has private and repositories, which cannot be together",
        ),
        (
            "repositories = \"owner/hidden\"\nprivate = 2\n",
            "has private and repositories, which cannot be together",
        ),
        (
            "private = 2\nrepositories = []\n",
            "has private and repositories, which cannot be together",
        ),
        (
            "private = 2\nreason = \"owner/hidden is private.\"\n",
            "has private and reason, which cannot be together",
        ),
        (
            "private = \"owner/hidden\"\nrepositories = [\"owner/hidden\"]\nreason = \"Hidden.\"\n",
            "has private, repositories and reason, which cannot be together",
        ),
    ] {
        let rest = format!("\n[[left_out]]\n{entry}");
        refused(&rest, 10, words);
        refused(&rest, 10, "keep only private");
        let problem = Config::parse(&config(&rest)).unwrap_err();
        assert!(!problem.message.contains("hidden"), "{}", problem.message);
    }
}

#[test]
fn a_private_entry_with_any_other_key_is_refused_without_the_key() {
    for entry in [
        "private = 2\n\"owner/hidden\" = true\n",
        "\"owner/hidden\" = true\nprivate = 2\n",
        "private = 2\nhidden = 1\n",
        "private = 2\nhidden.reason = \"Hidden.\"\n",
        "private = 2\n[left_out.hidden]\nreason = \"Hidden.\"\n",
        "private = 2\n[left_out.\"owner/hidden\"]\n",
        "private = 2\n[[left_out.hidden]]\n",
        "private = 2\nrepository = \"owner/hidden\"\n",
        "private = 2\nreposotories = [\"owner/hidden\"]\n",
        "private = \"owner/hidden\"\n\"owner/hidden\" = true\n",
    ] {
        let rest = format!("\n[[left_out]]\n{entry}");
        refused(
            &rest,
            10,
            "has private and another key, which cannot be together; keep only private",
        );
        let problem = Config::parse(&config(&rest)).unwrap_err();
        for word in ["hidden", "repository", "reposotories"] {
            assert!(!problem.message.contains(word), "{}", problem.message);
        }
    }
    // A known key beside the other one gives the known key's refusal.
    refused(
        "\n[[left_out]]\nprivate = 2\nreason = \"Hidden.\"\n\"owner/hidden\" = true\n",
        10,
        "has private and reason, which cannot be together",
    );
    let inline = config("").replace(
        "[imposed]\n",
        "left_out = [{ private = 2, \"owner/hidden\" = true }]\n[imposed]\n",
    );
    let problem = Config::parse(&inline).unwrap_err();
    assert_eq!(problem.line, Some(3), "{}", problem.message);
    assert!(
        problem.message.contains("has private and another key"),
        "{}",
        problem.message
    );
}

#[test]
fn a_private_entry_reads_the_largest_number_that_the_page_reads() {
    let plan = plan("[[left_out]]\nprivate = 9007199254740991\n");
    assert_eq!(plan.left_out_private, Some(9_007_199_254_740_991));
}

#[test]
fn a_private_entry_whose_value_is_no_number_in_range_is_refused_without_the_value() {
    for value in [
        "0",
        "9007199254740992",
        "0x20000000000000",
        "18446744073709551615",
        "18446744073709551616",
        "-3",
        "1.5",
        "true",
        "\"owner/hidden\"",
        "[\"owner/hidden\"]",
        "{ name = \"owner/hidden\" }",
    ] {
        let rest = format!("\n[[left_out]]\nprivate = {value}\n");
        refused(
            &rest,
            10,
            "must be a whole number from 1 to 9007199254740991,",
        );
        let problem = Config::parse(&config(&rest)).unwrap_err();
        assert!(
            value == "0" || !problem.message.contains(value),
            "{}",
            problem.message
        );
        assert!(!problem.message.contains("hidden"), "{}", problem.message);
    }
}

#[test]
fn a_left_out_entry_with_an_unknown_key_is_refused_without_any_of_its_text() {
    for entry in [
        "privat = 2\n",
        "privat = \"owner/hidden\"\n",
        "\"owner/hidden\" = true\nreason = \"Hidden.\"\n",
        "repositories = [\"owner/hidden\"]\nreason = \"Hidden.\"\nreasn = \"Hidden.\"\n",
        "repositories = [\"owner/hidden\"]\nreason = \"Hidden.\"\n[left_out.hidden]\n",
    ] {
        let rest = format!("\n[[left_out]]\n{entry}");
        refused(
            &rest,
            10,
            "has a key that is not private, repositories or reason",
        );
        let problem = Config::parse(&config(&rest)).unwrap_err();
        for word in ["hidden", "Hidden", "privat ", "reasn"] {
            assert!(!problem.message.contains(word), "{}", problem.message);
        }
    }
    let inline = config("").replace("[imposed]\n", "left_out = [{ privat = 2 }]\n[imposed]\n");
    let problem = Config::parse(&inline).unwrap_err();
    assert_eq!(problem.line, Some(3), "{}", problem.message);
    assert!(
        problem
            .message
            .contains("not private, repositories or reason")
    );
}

#[test]
fn a_left_out_that_is_not_a_list_of_tables_is_refused_without_any_of_its_text() {
    for (value, words) in [
        ("[\"owner/hidden\"]", "an item of left_out is not a table"),
        (
            "[{ private = 2 }, \"owner/hidden\"]",
            "an item of left_out is not a table",
        ),
        ("[3]", "an item of left_out is not a table"),
        ("[[\"owner/hidden\"]]", "an item of left_out is not a table"),
        ("\"owner/hidden\"", "left_out is not a list of tables"),
        ("3", "left_out is not a list of tables"),
        (
            "{ repositories = [\"owner/hidden\"], reason = \"Hidden.\" }",
            "left_out is not a list of tables",
        ),
    ] {
        let text = config("").replace("[imposed]\n", &format!("left_out = {value}\n[imposed]\n"));
        let problem = Config::parse(&text).unwrap_err();
        assert_eq!(problem.kind, ProblemKind::Invalid, "{value}");
        assert_eq!(problem.line, Some(3), "{value}: {}", problem.message);
        assert!(problem.message.contains(words), "{}", problem.message);
        for word in ["hidden", "Hidden"] {
            assert!(!problem.message.contains(word), "{}", problem.message);
        }
    }
    // A [left_out] table, which is not an array of tables.
    refused(
        "\n[left_out]\nrepositories = [\"owner/hidden\"]\nreason = \"Hidden.\"\n",
        10,
        "left_out is not a list of tables",
    );
}

#[test]
fn a_second_private_entry_is_refused_at_its_own_line() {
    refused(
        "[[left_out]]\nprivate = 2\n[[left_out]]\nprivate = 3\n",
        11,
        "two [[left_out]] tables have private",
    );
}

#[test]
fn a_left_out_entry_with_neither_private_nor_repositories_is_refused_at_its_line() {
    for keys in ["", "reason = \"Old.\"\n"] {
        refused(
            &format!("\n[[left_out]]\n{keys}"),
            10,
            "has neither private nor repositories",
        );
    }
}

#[test]
fn a_named_left_out_entry_without_a_reason_is_refused_at_its_line() {
    refused(
        "\n[[left_out]]\nrepositories = [\"owner/old\"]\n",
        10,
        "names repositories and no reason",
    );
}

#[test]
fn a_v1_config_refuses_each_key_that_v2_adds_at_its_line() {
    for (rest, line) in [
        (
            "[[rollup.language]]\nname = \"Rust\"\nnot_measured = \"None.\"\n",
            8,
        ),
        (
            "[[left_out]]\nrepositories = [\"owner/old\"]\nreason = \"Old.\"\n",
            8,
        ),
        ("[[left_out]]\nprivate = 5\n", 8),
        ("kind = \"service\"\n", 8),
    ] {
        let text = config("")
            .replace("config/v2", "config/v1")
            .replace("kind = \"service\"\n", rest);
        let problem = Config::parse(&text).unwrap_err();
        assert_eq!(problem.kind, ProblemKind::Invalid, "{rest}");
        assert_eq!(problem.line, Some(line), "{rest}: {}", problem.message);
    }
}

#[test]
fn a_v1_config_reads_with_no_plan_and_no_kind() {
    let text = config("")
        .replace("config/v2", "config/v1")
        .replace("kind = \"service\"\n", "");
    let read = Config::parse(&text).unwrap();
    assert_eq!(read.rollups, None);
    assert_eq!(read.repositories[0].kind, None);
}

#[test]
fn both_versions_read_every_key_they_share_the_same() {
    let shared = "group = \"Platform\"\n[source]\nkind = \"path\"\npath = \"report.json\"\nevery_hours = 24\n[build]\nevery_hours = 6\n[matrix]\none_row = [\"/rules/groups/tests\"]\n";
    let v2 = config(shared).replace("[imposed]", "stale_after_days = 3\n[imposed]");
    let v1 = v2
        .replace("config/v2", "config/v1")
        .replacen("kind = \"service\"", "", 1);
    let mut second = Config::parse(&v2).unwrap();
    let first = Config::parse(&v1).unwrap();
    second.rollups = None;
    second.repositories[0].kind = None;
    assert_eq!(first, second);
}

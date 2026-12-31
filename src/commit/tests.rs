use super::{Commit, PinCommit};

const SHA1: &str = "07dee52642e50bb3f69169d5cafff3e30de876b2";
const SHA256: &str = "07dee52642e50bb3f69169d5cafff3e30de876b207dee52642e50bb3f69169d5";

#[test]
fn a_sha1_id_of_40_lowercase_hex_digits_is_a_commit() {
    assert_eq!(
        Commit::new(SHA1).map(Commit::into_string).as_deref(),
        Some(SHA1)
    );
}

#[test]
fn a_sha256_id_of_64_lowercase_hex_digits_is_a_commit() {
    assert_eq!(
        Commit::new(SHA256).map(Commit::into_string).as_deref(),
        Some(SHA256)
    );
}

#[test]
fn an_id_one_digit_short_of_or_past_40_is_no_commit() {
    assert_eq!(Commit::new(&SHA1[..39]), None);
    assert_eq!(Commit::new(&format!("{SHA1}0")), None);
}

#[test]
fn an_id_one_digit_short_of_or_past_64_is_no_commit() {
    assert_eq!(Commit::new(&SHA256[..63]), None);
    assert_eq!(Commit::new(&format!("{SHA256}0")), None);
}

#[test]
fn an_id_with_a_digit_that_is_not_lowercase_hex_is_no_commit() {
    let not_hex = format!("{}g", &SHA1[..39]);
    let upper = SHA256.to_ascii_uppercase();

    assert_eq!(Commit::new(&not_hex), None);
    assert_eq!(Commit::new(&upper), None);
    assert_eq!(Commit::new("HEAD"), None);
}

#[test]
fn a_pin_commit_is_7_to_64_lowercase_hex_digits_and_stays_as_long_as_it_was() {
    for good in ["d721385", &"a".repeat(40), &"0".repeat(64)] {
        assert_eq!(PinCommit::new(good).unwrap().to_string(), good);
    }
    for bad in [
        "",
        "d72138",
        "D721385",
        "d72138g",
        "-721385",
        &"a".repeat(65),
    ] {
        assert!(PinCommit::new(bad).is_none(), "{bad:?}");
    }
}

#[test]
fn a_short_pin_commit_names_the_commit_it_starts() {
    let commit = Commit::new(&format!("d721385{}", "0".repeat(33))).unwrap();
    assert!(PinCommit::new("d721385").unwrap().names(&commit));
    assert!(!PinCommit::new("d721386").unwrap().names(&commit));
}

#[test]
fn a_commit_reads_from_json_text_and_writes_the_same_text() {
    for text in [SHA1, SHA256] {
        let commit: Commit = serde_json::from_value(serde_json::json!(text)).unwrap();
        assert_eq!(commit.as_str(), text);
        assert_eq!(
            serde_json::to_value(&commit).unwrap(),
            serde_json::json!(text)
        );
    }
}

#[test]
fn json_text_that_commit_new_refuses_is_refused_with_what_a_commit_is() {
    let upper = SHA1.to_ascii_uppercase();
    for text in ["HEAD", &SHA1[..39], upper.as_str(), ""] {
        let error = serde_json::from_value::<Commit>(serde_json::json!(text)).unwrap_err();
        assert!(
            error
                .to_string()
                .contains("40 or 64 lowercase hexadecimal digits"),
            "{text:?}: {error}"
        );
    }
    assert!(serde_json::from_value::<Commit>(serde_json::json!(40)).is_err());
}

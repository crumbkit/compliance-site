//! Unit tests of the failures that `run_from` prints itself.

use crate::{Cli, EnvironmentError, TOOL};

/// Returns a `ReadError`, which no environment that starmap.toml declares
/// provokes, from a starmap.toml that does not parse.
fn read_error() -> starmap::ReadError {
    let Err(error) = starmap::Spec::parse("not toml") else {
        panic!("the text parsed as a starmap.toml");
    };
    starmap::ReadError::Spec(error)
}

#[test]
fn an_invalid_environment_recovers_by_running_self_environment_list() {
    let (_, mut run) = crumbkit::parse_from::<Cli>(
        &TOOL,
        [
            "compliance-site",
            "build",
            "--config",
            "board:/compliance.toml",
            "--reports",
            "reports",
            "--json",
        ],
    )
    .unwrap();
    let mut out = Vec::new();
    let mut err = Vec::new();
    let _ = run.fail(
        &mut crumbkit::Sink::new(&mut out, &mut err),
        &EnvironmentError::Invalid(read_error()),
    );
    let failure: serde_json::Value = serde_json::from_slice(&out).unwrap();
    assert_eq!(
        failure["code"], "compliance-site::environment::invalid",
        "{failure}"
    );
    assert_eq!(
        failure["recovery"],
        serde_json::json!({"kind": "run", "call": "compliance-site self environment list"}),
        "{failure}"
    );
}

//! The `compliance-site` binary, which runs the program that the library
//! holds.

use std::process::ExitCode;

fn main() -> ExitCode {
    // A shell's completion request ends the run here, before any other work.
    // compliance-site parses against `Cli::command()`, so completion offers
    // what parsing accepts.
    if let Some(code) =
        crumbkit::complete(<crumbkit_compliance_site::Cli as clap::CommandFactory>::command)
    {
        return code;
    }
    #[expect(
        clippy::disallowed_methods,
        reason = "BASE-6: main reads the environment once, and compliance-site reads the variables that starmap.toml declares from this snapshot"
    )]
    let vars: Vec<_> = std::env::vars_os().collect();
    crumbkit_compliance_site::run_from(std::env::args_os(), &vars)
}

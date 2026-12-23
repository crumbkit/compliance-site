//! The `compliance-site` binary, which starts compliance-site's usage log
//! and runs the program that the library holds.

use std::process::ExitCode;

fn main() -> ExitCode {
    // The guard writes this run's line to compliance-site's usage log when
    // `main` returns, after the output is flushed. It starts before parsing,
    // so a refused command line also leaves a line, and a shell's completion
    // request writes none. compliance-site handles no signal itself, so
    // `start` takes them. COMPLIANCE_SITE_USAGE_LOG=off turns the log off.
    let _log = crumbkit_usage::start();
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

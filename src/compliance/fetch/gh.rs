//! Whether gh starts, which the fetch asks before its first question to
//! GitHub.

use super::{ComplianceError, last_line, run_gh};
use crate::spawn::{Exit, GhQuery, Program};

/// Returns `program` once `gh --version` shows that it starts.
///
/// # Errors
///
/// Returns [`ComplianceError::NoGh`] when there is no program, it cannot
/// start, or it exits with a code other than 0.
pub(super) fn started_gh(program: Option<&Program>) -> Result<Program, ComplianceError> {
    let no_gh = |message: String| ComplianceError::NoGh { message };
    let program = program
        .map(|program| crate::spawn::gh(program.clone()))
        .ok_or_else(|| no_gh("PATH holds a relative directory, so gh cannot be found the same way from every directory".to_owned()))?;
    match run_gh(&program, &GhQuery::Version) {
        Ok(finished) if finished.exit() == Exit::Code(0) => Ok(program),
        Ok(finished) => Err(no_gh(format!(
            "gh --version ended with {:?}: {}",
            finished.exit(),
            last_line(finished.stderr())
        ))),
        Err(error) => Err(no_gh(format!(
            "{error}: {}",
            std::error::Error::source(&error).map_or_else(String::new, ToString::to_string)
        ))),
    }
}

//! The environment variables that compliance-site reads itself, which
//! `starmap.toml` declares. `main` reads the process environment once, and
//! [`Environment`] reads the declared variables from that snapshot (BASE-6).
//! crumbkit reads its own variables, such as
//! `COMPLIANCE_SITE_OUTPUT_BUDGET`, and `compliance-site self environment
//! list` lists them after these.

use std::ffi::{OsStr, OsString};

#[cfg(test)]
mod tests;

/// The variables that compliance-site reads, as `starmap.toml` declares
/// them.
#[derive(Debug, starmap::Env)]
#[starmap(spec = "starmap.toml")]
pub(crate) struct Environment {
    /// The search path that finds gh and Board by a bare name, or `None`
    /// when `PATH` is absent. An empty `PATH` is a value.
    #[starmap("PATH")]
    path: Option<OsString>,
    /// The Board program that reads the board, or `None` when
    /// compliance-site runs `board` from `PATH`.
    #[starmap("COMPLIANCE_SITE_BOARD_PROGRAM")]
    board_program: Option<OsString>,
    /// The directory of the board to read, or `None` for the person's own
    /// board.
    #[starmap("COMPLIANCE_SITE_BOARD")]
    board: Option<OsString>,
}

impl Environment {
    /// Returns the search path, or `None` when `PATH` is absent.
    pub(crate) fn path(&self) -> Option<&OsStr> {
        self.path.as_deref()
    }

    /// Returns the Board program that `COMPLIANCE_SITE_BOARD_PROGRAM` names,
    /// or `None` when it is absent.
    pub(crate) fn board_program(&self) -> Option<&OsStr> {
        self.board_program.as_deref()
    }

    /// Returns the board directory that `COMPLIANCE_SITE_BOARD` names, or
    /// `None` when it is absent.
    pub(crate) fn board(&self) -> Option<&OsStr> {
        self.board.as_deref()
    }
}

//! The kinds of problem a config can have, which [`super::ConfigProblem`] carries.

/// The kinds of problem a config can have, each with its own code.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum ProblemKind {
    /// The config is not TOML, or breaks one of its other rules.
    Invalid,
    /// `schema` at `line` names the id that compliance-site 0.1.0 read.
    OldSchema {
        /// The line of `schema`, from 1.
        line: usize,
    },
    /// The `kind` at `line` of `[source]` or of a repository's source is
    /// `board`, which compliance-site 0.1.0 read.
    BoardSource {
        /// The line of `kind`, from 1.
        line: usize,
    },
    /// `[imposed] trial` is not a folder under `[imposed] root`.
    TrialOutsideRoot {
        /// The folder that `[imposed] trial` names.
        trial: String,
        /// The folder that `[imposed] root` names.
        root: String,
    },
    /// `[matrix] one_row`, or a line of a roll-up, names a group that no
    /// report carries.
    GroupUnknown {
        /// The group's path.
        group: String,
    },
    /// A rule or a suite is in two of the groups `[matrix] one_row` names.
    GroupOverlap {
        /// The rule or suite.
        member: String,
        /// The two groups' paths, in the order the config names them.
        groups: [String; 2],
    },
}

//! The warnings of the document: what the build could not settle, in a build
//! that still succeeds.

use schemars::JsonSchema;
use serde::Serialize;

/// The code of a warning that two reports give one rule different
/// `targets`, `judged_by` or `owed_by`.
pub const REPORTS_DISAGREE: &str = "compliance-site::compliance::reports_disagree";

/// The code of the one warning that the newest version of a pinned standard,
/// or how far a pin is behind it, is not known.
pub const NEWEST_UNKNOWN: &str = "compliance-site::compliance::newest_unknown";

/// The code of a warning that no report holds a rule of a `[[matrix.row]]`.
pub const RULE_UNKNOWN: &str = "compliance-site::compliance::rule_unknown";

/// The code of a warning that a report gives a rule a checker kind, a quote,
/// a `kind` or a `show` that this build does not know, or gives a suite's
/// newest run an `outcome` it does not know or a `finished` text it cannot
/// read as a time. Its `rule` is the rule's or the suite's path, its
/// `field` is null, its `reports` name the one repository whose report gave
/// the value, and its message names the field and the value. A report that
/// gives a rule an unknown checker kind describes its row as written, and
/// an unknown quote keeps no finding text.
pub const VALUE_UNKNOWN: &str = "compliance-site::compliance::value_unknown";

/// Something that the build could not settle from what it read.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub struct BuildWarning {
    /// `compliance-site::compliance::reports_disagree` when two reports give
    /// one rule different values of one field,
    /// `compliance-site::compliance::rule_unknown` when no report holds a rule
    /// of a named row, or `compliance-site::compliance::newest_unknown` when
    /// the newest version of a pinned standard, or how far a pin is behind it,
    /// is not known.
    pub code: String,
    /// The rule's path; null for `newest_unknown`.
    pub rule: Option<String>,
    /// The field the reports disagree on: `targets`, `judged_by` or
    /// `owed_by`; null for any other warning.
    pub field: Option<String>,
    /// The repositories whose reports disagree: first the one that decides,
    /// first by name, then the other. For `newest_unknown`, those that pin
    /// such a standard, in the config's order; empty for `rule_unknown`.
    pub reports: Vec<String>,
    /// What happened, for people.
    pub message: String,
}

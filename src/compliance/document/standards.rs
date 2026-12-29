//! The standards that the repositories pin, as the document holds them.
//!
//! Each column lists the standards that its repository pins, and the document
//! lists each pinned standard with its newest version, which `compliance-site
//! fetch` learned ([`crate::compliance::fetch::standards`]). A pin says how far
//! it is behind and changes no state and no count.

use schemars::JsonSchema;
use serde::Serialize;

use crate::compliance::fetch::standards::NewestVersion;

/// One standard that a repository pins, and its newest version.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub struct StandardVersion {
    /// The standard, such as `rust-standards`.
    pub standard: String,
    /// The repository that publishes it, as the pins name it; null when they
    /// name none.
    pub source: Option<String>,
    /// Its newest version; null when that is not known.
    pub newest: Option<NewestVersion>,
}

/// The version of a standard that a repository's adoption map names.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub struct StandardPin {
    /// The standard, such as `rust-standards`.
    pub standard: String,
    /// The repository that publishes it; null when the report names none.
    pub source: Option<String>,
    /// The version the map names, such as `0.1.0` or `draft`; null when it
    /// names none.
    pub version: Option<String>,
    /// The commit the map or its index names, which may be short; null when
    /// neither names one.
    pub commit: Option<String>,
    /// How many releases, or commits to `profiles/` for a standard without
    /// releases, came after the pin; 0 for the newest version, and null when
    /// that is not known.
    pub behind: Option<u64>,
}

//! The document that `compliance-site build` prints and the config files, of
//! v2 and v3, that it reads with a summary.

use crumbkit::help::FileFormat;
use crumbkit::{Document, Prose};

use super::{ComplianceDocument, config};

/// The document that `compliance-site build` prints.
pub(crate) const COMPLIANCE_BUILD: Document<Prose<ComplianceDocument>> = Document::new(
    "compliance-site",
    "compliance",
    4,
    "Each repository's report as a column and each rule and suite as a row, with each cell's state, each group's roll-up, the rows the config names, the summary's roll-ups by language, kind and configuration, the standards each repository pins with their newest versions, and where each repository differs from the imposed rule set.",
);

/// The config file that may name rows of the matrix itself, which
/// `compliance-site build --config` reads.
pub(crate) const COMPLIANCE_CONFIG_V3: FileFormat = FileFormat::new(
    Document::<config::ConfigFileV3>::new(
        "compliance-site",
        "config",
        3,
        "The TOML file that names the repositories a compliance build reads, the imposed rule set and how old a report or run may be before it reads stale, with each repository's kind, the matrix rows the config names itself, the sources of pinned standards that a fetch asks GitHub about, the summary's roll-ups and the repositories the page leaves out.",
    ),
);

/// The config file with a summary and no row of its own, which
/// `compliance-site build --config` still reads.
pub(crate) const COMPLIANCE_CONFIG_V2: FileFormat = FileFormat::new(
    Document::<config::ConfigFileV2>::new(
        "compliance-site",
        "config",
        2,
        "The TOML file that names the repositories a compliance build reads, the imposed rule set and how old a report or run may be before it reads stale, with each repository's kind, the summary's roll-ups and the repositories the page leaves out.",
    ),
);

/// The config file with no summary, which `compliance-site build --config`
/// still reads.
pub(crate) const COMPLIANCE_CONFIG: FileFormat = FileFormat::new(
    Document::<config::ConfigFile>::new(
        "compliance-site",
        "config",
        1,
        "The TOML file that names the repositories a compliance build reads, the imposed rule set and how old a report or run may be before it reads stale.",
    ),
);

//! A rule's checker, `kind` and `show`, read once when the report is read.
//! Board's `rules/report/v3` schema lists every value they take. Any checker
//! reads, and a text value the schema does not list, such as a checker kind
//! that a later Board adds in place, reads as unknown and never fails the
//! report; a `kind` or `show` that is not text fails it. The build warns
//! about each unknown value ([`RuleRow::unknown_values`]). A report that
//! gives a rule an unknown checker kind describes its row as written, and
//! an unknown quote keeps no finding text.
//! The document copies the checker as the report gave it ([`Checker::raw`]).

use serde::{Deserialize, Deserializer};
use serde_json::Value;

use super::RuleRow;

/// What a program checks, as a report gives a rule's `checker`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Checker {
    /// The checker's `check`.
    pub(crate) check: CheckKind,
    /// The checker's `quote`, or `None` when it has none.
    pub(crate) quote: Option<Quote>,
    /// The checker as the report gave it, which the document copies.
    pub(crate) raw: Value,
}

/// The kind of a checker, which Board's v3 schema lists.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum CheckKind {
    /// A budget of a unit per file or directory.
    Budget,
    /// Patterns that must not match.
    Pattern,
    /// A rubric that an agent judges.
    Judged,
    /// A minimum version of a pin.
    Version,
    /// A suite's measures that must be 0.
    Zero,
    /// A tree of docs with budgets per level.
    Tree,
    /// Files that must exist.
    Exists,
    /// Expressions that files must contain.
    Contains,
    /// Any other value, or none, as JSON text, such as `"budgit"` or `null`.
    Unknown(String),
}

/// What a pattern checker's findings quote.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Quote {
    /// What matched, and never the expression.
    MatchOnly,
    /// The expression too.
    Pattern,
    /// Any other value, as JSON text.
    Unknown(String),
}

/// A rule's `kind`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum RuleKind {
    /// A rule that always holds.
    Standing,
    /// A rule that a record leaves owed.
    Obligation,
    /// Any other text, as the report gave it.
    Unknown(String),
}

/// When a rule is shown to an agent.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Show {
    /// At the start of a session.
    Start,
    /// When a file the rule reaches is edited.
    Edit,
    /// When the rule fails.
    Failing,
    /// Any other text, as the report gave it.
    Unknown(String),
}

impl Checker {
    /// Reads `raw`, a checker as a report gives it.
    fn of(raw: Value) -> Self {
        let check_value = raw.get("check").unwrap_or(&Value::Null);
        let check = match check_value.as_str() {
            Some("budget") => CheckKind::Budget,
            Some("pattern") => CheckKind::Pattern,
            Some("judged") => CheckKind::Judged,
            Some("version") => CheckKind::Version,
            Some("zero") => CheckKind::Zero,
            Some("tree") => CheckKind::Tree,
            Some("exists") => CheckKind::Exists,
            Some("contains") => CheckKind::Contains,
            _ => CheckKind::Unknown(check_value.to_string()),
        };
        let quote = match raw.get("quote") {
            None | Some(Value::Null) => None,
            Some(value) => Some(match value.as_str() {
                Some("match-only") => Quote::MatchOnly,
                Some("pattern") => Quote::Pattern,
                _ => Quote::Unknown(value.to_string()),
            }),
        };
        Self { check, quote, raw }
    }
}

impl<'de> Deserialize<'de> for Checker {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Value::deserialize(deserializer).map(Self::of)
    }
}

impl RuleKind {
    /// The text the report gave.
    pub(crate) fn as_str(&self) -> &str {
        match self {
            Self::Standing => "standing",
            Self::Obligation => "obligation",
            Self::Unknown(text) => text,
        }
    }
}

impl<'de> Deserialize<'de> for RuleKind {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        Ok(match text.as_str() {
            "standing" => Self::Standing,
            "obligation" => Self::Obligation,
            _ => Self::Unknown(text),
        })
    }
}

impl Show {
    /// The text the report gave.
    pub(crate) fn as_str(&self) -> &str {
        match self {
            Self::Start => "start",
            Self::Edit => "edit",
            Self::Failing => "failing",
            Self::Unknown(text) => text,
        }
    }
}

impl<'de> Deserialize<'de> for Show {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        Ok(match text.as_str() {
            "start" => Self::Start,
            "edit" => Self::Edit,
            "failing" => Self::Failing,
            _ => Self::Unknown(text),
        })
    }
}

/// A field of a rule whose value the build does not know.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum UnknownField {
    /// The checker's `check`.
    Check,
    /// The checker's `quote`.
    Quote,
    /// The rule's `kind`.
    Kind,
    /// The rule's `show`.
    Show,
}

impl UnknownField {
    /// The field's path in the rule, such as `checker.check`.
    pub(crate) const fn path(self) -> &'static str {
        match self {
            Self::Check => "checker.check",
            Self::Quote => "checker.quote",
            Self::Kind => "kind",
            Self::Show => "show",
        }
    }

    /// What the build does with the rule because of the value.
    pub(crate) const fn consequence(self) -> &'static str {
        match self {
            Self::Check => "this report alone would place the rule with the written rules",
            Self::Quote => "its findings keep no text",
            Self::Kind | Self::Show => "the document copies it as it is",
        }
    }
}

impl RuleRow {
    /// Each field of the rule whose value this build does not know, with
    /// the value as JSON text.
    pub(crate) fn unknown_values(&self) -> Vec<(UnknownField, String)> {
        let mut unknown = Vec::new();
        if let Some(checker) = &self.checker {
            if let CheckKind::Unknown(value) = &checker.check {
                unknown.push((UnknownField::Check, value.clone()));
            }
            if let Some(Quote::Unknown(value)) = &checker.quote {
                unknown.push((UnknownField::Quote, value.clone()));
            }
        }
        if let RuleKind::Unknown(text) = &self.kind {
            unknown.push((UnknownField::Kind, Value::from(text.as_str()).to_string()));
        }
        if let Show::Unknown(text) = &self.show {
            unknown.push((UnknownField::Show, Value::from(text.as_str()).to_string()));
        }
        unknown
    }
}

#[cfg(test)]
mod tests;

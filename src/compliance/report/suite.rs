//! A report's suites and their newest runs. A run's `outcome` and
//! `finished` are read once when the report is read. Board's
//! `rules/report/v3` schema lists `pass` and `fail` as outcomes and gives
//! `finished` as an RFC 3339 time or null. An outcome this build does not
//! know, which a later Board may add in place, and a `finished` text it
//! cannot read as a time read as unknown and never fail the report; a value
//! that is not text fails it. The build warns about each
//! ([`SuiteRun::unknown_values`]). The document copies both as the report
//! gave them, as text.

use jiff::Timestamp;
use schemars::JsonSchema;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::Value;

/// One compliance suite that names the repository.
#[derive(Clone, Debug, Deserialize)]
pub(crate) struct SuiteRow {
    /// The suite, by its logical path.
    pub(crate) id: String,
    /// How many cases the suite lists, or null.
    pub(crate) cases: Option<u64>,
    /// The newest qualifying run, or null.
    pub(crate) run: Option<SuiteRun>,
    /// Why `runs.latest` refused, or null.
    pub(crate) code: Option<String>,
    /// The paths of the groups whose member patterns match the suite, as
    /// Board sorts them.
    pub(crate) groups: Vec<String>,
}

/// A suite's newest qualifying run. A cell copies it as it is.
#[derive(Clone, Debug, Deserialize, Serialize, JsonSchema, PartialEq, Eq)]
pub struct SuiteRun {
    /// The run, by its logical path.
    pub id: String,
    /// When the run finished, or started when it records no finish; null
    /// when it records neither as a time.
    #[schemars(with = "Option<String>")]
    pub finished: Option<Finished>,
    /// The commit the run's `versions` name, or null.
    pub commit: Option<String>,
    /// `pass` or `fail`, or a later outcome.
    #[schemars(with = "String")]
    pub outcome: Outcome,
    /// Each case that failed or erred.
    pub failed: Vec<FailedCase>,
    /// Commits on the repository since the run's commit, or null when Board
    /// could not count them.
    pub commits_since: Option<u64>,
    /// Why `commits_since` is null, or null when it was counted.
    pub commits_since_code: Option<String>,
}

/// One case that failed or erred.
#[derive(Clone, Debug, Deserialize, Serialize, JsonSchema, PartialEq, Eq)]
pub struct FailedCase {
    /// The case's id.
    pub case: String,
    /// The run's note on the case, or null.
    pub note: Option<String>,
}

/// A run's outcome.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// No case failed or erred.
    Pass,
    /// A case failed or erred.
    Fail,
    /// Any other text, as the report gave it.
    Unknown(String),
}

/// When a run finished, as a report gives it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Finished {
    /// A time this build reads, with the text the report gave.
    At {
        /// The time.
        at: Timestamp,
        /// The text the report gave, which the document copies.
        text: String,
    },
    /// Text this build cannot read as a time, as the report gave it.
    Unreadable(String),
}

impl Outcome {
    /// The text the report gave.
    #[must_use]
    pub fn as_str(&self) -> &str {
        match self {
            Self::Pass => "pass",
            Self::Fail => "fail",
            Self::Unknown(text) => text,
        }
    }
}

impl<'de> Deserialize<'de> for Outcome {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        Ok(match text.as_str() {
            "pass" => Self::Pass,
            "fail" => Self::Fail,
            _ => Self::Unknown(text),
        })
    }
}

impl Serialize for Outcome {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.as_str())
    }
}

impl Finished {
    /// The time, or `None` when the text is not one this build reads.
    #[must_use]
    pub const fn at(&self) -> Option<Timestamp> {
        match self {
            Self::At { at, .. } => Some(*at),
            Self::Unreadable(_) => None,
        }
    }

    /// The text the report gave.
    #[must_use]
    pub fn as_str(&self) -> &str {
        match self {
            Self::At { text, .. } | Self::Unreadable(text) => text,
        }
    }
}

impl<'de> Deserialize<'de> for Finished {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        Ok(match text.parse::<Timestamp>() {
            Ok(at) => Self::At { at, text },
            Err(_) => Self::Unreadable(text),
        })
    }
}

impl Serialize for Finished {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.as_str())
    }
}

/// A field of a run whose value the build does not know.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum UnknownRunField {
    /// The run's `outcome`.
    Outcome,
    /// The run's `finished`.
    Finished,
}

impl UnknownRunField {
    /// The field's path in the suite, such as `run.outcome`.
    pub(crate) const fn path(self) -> &'static str {
        match self {
            Self::Outcome => "run.outcome",
            Self::Finished => "run.finished",
        }
    }

    /// What the build does with the suite's cell because of the value.
    pub(crate) const fn consequence(self) -> &'static str {
        match self {
            Self::Outcome => "which this build does not know; the suite's cell reads not readable",
            Self::Finished => {
                "which this build cannot read as a time; the suite's cell gives no age, so a passing run reads not readable"
            }
        }
    }
}

impl SuiteRun {
    /// Each field of the run whose value this build does not know, with
    /// the value as JSON text.
    pub(crate) fn unknown_values(&self) -> Vec<(UnknownRunField, String)> {
        let mut unknown = Vec::new();
        if let Outcome::Unknown(text) = &self.outcome {
            unknown.push((
                UnknownRunField::Outcome,
                Value::from(text.as_str()).to_string(),
            ));
        }
        if let Some(Finished::Unreadable(text)) = &self.finished {
            unknown.push((
                UnknownRunField::Finished,
                Value::from(text.as_str()).to_string(),
            ));
        }
        unknown
    }
}

#[cfg(test)]
mod tests;

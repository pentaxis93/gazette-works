//! Cycle and story identifiers: `[A-Za-z0-9][A-Za-z0-9._-]{0,127}`.

use serde::{Deserialize, Serialize};
use std::fmt;

pub fn valid_id(value: &str) -> bool {
    let mut characters = value.chars();
    let Some(first) = characters.next() else {
        return false;
    };
    value.len() <= 128
        && first.is_ascii_alphanumeric()
        && characters.all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
}

macro_rules! identifier {
    ($name:ident, $what:literal) => {
        #[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
        #[serde(try_from = "String", into = "String")]
        pub struct $name(String);

        impl $name {
            pub fn as_str(&self) -> &str {
                &self.0
            }
        }

        impl TryFrom<String> for $name {
            type Error = String;
            fn try_from(value: String) -> Result<Self, String> {
                if valid_id(&value) {
                    Ok(Self(value))
                } else {
                    Err(format!(
                        "{} {value:?} must match [A-Za-z0-9][A-Za-z0-9._-]{{0,127}}",
                        $what
                    ))
                }
            }
        }

        impl std::str::FromStr for $name {
            type Err = String;
            fn from_str(value: &str) -> Result<Self, String> {
                Self::try_from(value.to_string())
            }
        }

        impl From<$name> for String {
            fn from(value: $name) -> String {
                value.0
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str(&self.0)
            }
        }
    };
}

identifier!(CycleId, "cycle ID");
identifier!(StoryId, "story ID");

impl From<&CycleId> for StoryId {
    /// A cycle's story carries the cycle's ID.
    fn from(cycle: &CycleId) -> Self {
        StoryId(cycle.0.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identifiers_follow_the_documented_pattern() {
        for good in ["2026-10-01", "a", "A.b_c-9", &"x".repeat(128)] {
            assert!(good.parse::<CycleId>().is_ok(), "{good}");
        }
        for bad in ["", "-a", ".a", "_a", "a/b", "a b", "é", &"x".repeat(129)] {
            assert!(bad.parse::<CycleId>().is_err(), "{bad}");
        }
    }

    #[test]
    fn identifiers_serialize_as_strings_and_refuse_bad_values() {
        let id: StoryId = serde_json::from_str("\"story-1\"").unwrap();
        assert_eq!(serde_json::to_string(&id).unwrap(), "\"story-1\"");
        assert!(serde_json::from_str::<StoryId>("\"../x\"").is_err());
    }

    #[test]
    fn a_cycle_names_its_story() {
        let cycle: CycleId = "2026-10-01".parse().unwrap();
        assert_eq!(StoryId::from(&cycle).as_str(), "2026-10-01");
    }
}

//! Edition dates, story slugs and story identifiers.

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

identifier!(StoryId, "story ID");

impl schemars::JsonSchema for StoryId {
    fn schema_name() -> std::borrow::Cow<'static, str> {
        "StoryId".into()
    }

    fn json_schema(_: &mut schemars::SchemaGenerator) -> schemars::Schema {
        schemars::json_schema!({
            "type": "string",
            "pattern": "^[A-Za-z0-9][A-Za-z0-9._-]{0,127}$",
            "description": "A published story's id: its edition date and its slug, such as 2026-10-15-client-arrives."
        })
    }
}

impl StoryId {
    /// The edition date of an id shaped as an edition date and a story slug.
    pub fn date(&self) -> Option<EditionDate> {
        self.parts().map(|(date, _)| date)
    }

    /// The story slug of an id shaped as an edition date and a story slug.
    pub fn slug(&self) -> Option<Slug> {
        self.parts().map(|(_, slug)| slug)
    }

    fn parts(&self) -> Option<(EditionDate, Slug)> {
        let date = self.0.get(..10)?.parse().ok()?;
        let slug = Slug::new(self.0.get(10..)?.strip_prefix('-')?).ok()?;
        Some((date, slug))
    }

    pub fn of(date: &EditionDate, slug: &Slug) -> StoryId {
        Self(format!("{date}-{slug}"))
    }
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Slug(String);

impl Slug {
    pub fn new(value: &str) -> Result<Slug, String> {
        if matches!(value, "briefs" | "edition") {
            return Err(format!("slug {value:?} is reserved"));
        }
        if value.is_empty()
            || value.len() > 64
            || !value.as_bytes()[0].is_ascii_alphanumeric()
            || !value
                .bytes()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
        {
            return Err(format!(
                "slug {value:?} must match [a-z0-9][a-z0-9-]{{0,63}}"
            ));
        }
        Ok(Self(value.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for Slug {
    type Error = String;

    fn try_from(value: String) -> Result<Self, String> {
        Self::new(&value)
    }
}

impl schemars::JsonSchema for Slug {
    fn schema_name() -> std::borrow::Cow<'static, str> {
        "Slug".into()
    }

    fn json_schema(_: &mut schemars::SchemaGenerator) -> schemars::Schema {
        schemars::json_schema!({
            "type": "string",
            "pattern": "^[a-z0-9][a-z0-9-]{0,63}$",
            "description": "A story's name on the day: lowercase letters, digits and hyphens, at most 64 characters, never the words briefs or edition."
        })
    }
}

impl From<Slug> for String {
    fn from(value: Slug) -> String {
        value.0
    }
}

impl fmt::Display for Slug {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

/// The calendar date printed on an edition, serialized as YYYY-MM-DD.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct EditionDate(time::Date);

impl schemars::JsonSchema for EditionDate {
    fn schema_name() -> std::borrow::Cow<'static, str> {
        "EditionDate".into()
    }

    fn json_schema(_: &mut schemars::SchemaGenerator) -> schemars::Schema {
        schemars::json_schema!({ "type": "string", "format": "date" })
    }
}

impl EditionDate {
    pub fn date(&self) -> time::Date {
        self.0
    }
}

impl From<time::Date> for EditionDate {
    fn from(value: time::Date) -> Self {
        Self(value)
    }
}

impl std::str::FromStr for EditionDate {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, String> {
        let format = time::macros::format_description!("[year]-[month]-[day]");
        let date = time::Date::parse(value, format)
            .map_err(|_| format!("edition date {value:?} must be YYYY-MM-DD"))?;
        let parsed = Self(date);
        if value.len() != 10 || parsed.to_string() != value {
            return Err(format!("edition date {value:?} must be YYYY-MM-DD"));
        }
        Ok(parsed)
    }
}

impl fmt::Display for EditionDate {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "{:04}-{:02}-{:02}",
            self.0.year(),
            u8::from(self.0.month()),
            self.0.day()
        )
    }
}

impl TryFrom<String> for EditionDate {
    type Error = String;

    fn try_from(value: String) -> Result<Self, String> {
        value.parse()
    }
}

impl From<EditionDate> for String {
    fn from(value: EditionDate) -> String {
        value.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edition_is_reserved_for_snapshot_findings() {
        assert_eq!(
            Slug::new("edition").unwrap_err(),
            "slug \"edition\" is reserved"
        );
        assert!(serde_json::from_str::<Slug>("\"edition\"").is_err());
        assert!(Slug::new("edition-news").is_ok());
    }

    #[test]
    fn slugs_are_lowercase_words_and_briefs_is_reserved() {
        for good in [
            "a",
            "0",
            "client-arrives",
            "9-lives",
            "a--",
            &"x".repeat(64),
        ] {
            let slug = Slug::new(good).unwrap();
            assert_eq!(slug.to_string(), good);
            let json = serde_json::to_string(&slug).unwrap();
            assert_eq!(serde_json::from_str::<Slug>(&json).unwrap(), slug);
        }
        for bad in [
            "",
            "briefs",
            "Client",
            "-client",
            "a_b",
            "a.b",
            "a/b",
            "a b",
            "é",
            "a\n",
            &"x".repeat(65),
        ] {
            assert!(Slug::new(bad).is_err(), "{bad:?}");
            assert!(serde_json::from_value::<Slug>(serde_json::json!(bad)).is_err());
        }
        assert!(Slug::new("a").unwrap() < Slug::new("b").unwrap());
    }

    #[test]
    fn a_story_id_splits_into_its_date_and_slug() {
        let id: StoryId = "2026-10-15-client-arrives".parse().unwrap();
        assert_eq!(id.date(), Some("2026-10-15".parse().unwrap()));
        assert_eq!(id.slug(), Some(Slug::new("client-arrives").unwrap()));
        for value in [
            "story-1",
            "2026-02-30-client",
            "2026-10-15",
            "2026-10-15-",
            "2026-10-15-Client",
            "2026-10-15Xclient",
        ] {
            let id: StoryId = value.parse().unwrap();
            assert_eq!(id.date(), None, "{value}");
            assert_eq!(id.slug(), None, "{value}");
        }
    }

    #[test]
    fn a_story_id_is_the_date_and_the_slug() {
        let date = "2026-10-15".parse::<EditionDate>().unwrap();
        let slug = Slug::new("client-arrives").unwrap();
        assert_eq!(
            StoryId::of(&date, &slug).as_str(),
            "2026-10-15-client-arrives"
        );
    }

    #[test]
    fn identifiers_follow_the_documented_pattern() {
        for good in ["2026-10-01", "a", "A.b_c-9", &"x".repeat(128)] {
            assert!(good.parse::<StoryId>().is_ok(), "{good}");
        }
        for bad in ["", "-a", ".a", "_a", "a/b", "a b", "é", &"x".repeat(129)] {
            assert!(bad.parse::<StoryId>().is_err(), "{bad}");
        }
    }

    #[test]
    fn identifiers_serialize_as_strings_and_refuse_bad_values() {
        let id: StoryId = serde_json::from_str("\"story-1\"").unwrap();
        assert_eq!(serde_json::to_string(&id).unwrap(), "\"story-1\"");
        assert!(serde_json::from_str::<StoryId>("\"../x\"").is_err());
    }
}

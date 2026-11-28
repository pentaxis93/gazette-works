//! The seven newsroom roles and the day's two rounds.

use serde::{Deserialize, Serialize};

#[derive(
    Clone,
    Copy,
    Debug,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Hash,
    Serialize,
    Deserialize,
    schemars::JsonSchema,
)]
#[serde(rename_all = "kebab-case")]
pub enum Role {
    Observer,
    Desk,
    Reporter,
    Writer,
    Standards,
    ReadersEditor,
    CopyDesk,
}

impl Role {
    pub const ALL: [Role; 7] = [
        Role::Observer,
        Role::Desk,
        Role::Reporter,
        Role::Writer,
        Role::Standards,
        Role::ReadersEditor,
        Role::CopyDesk,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Role::Observer => "observer",
            Role::Desk => "desk",
            Role::Reporter => "reporter",
            Role::Writer => "writer",
            Role::Standards => "standards",
            Role::ReadersEditor => "readers-editor",
            Role::CopyDesk => "copy-desk",
        }
    }

    /// The role a name denotes.
    pub fn parse(name: &str) -> Option<Role> {
        Role::ALL.into_iter().find(|role| role.name() == name)
    }

    /// The role as a sentence names its own: `the observer's`, `standards'`,
    /// `the reader's editor's`.
    pub fn possessive(self) -> &'static str {
        match self {
            Role::Observer => "the observer's",
            Role::Desk => "the desk's",
            Role::Reporter => "the reporter's",
            Role::Writer => "the writer's",
            Role::Standards => "standards'",
            Role::ReadersEditor => "the reader's editor's",
            Role::CopyDesk => "the copy desk's",
        }
    }
}

/// A piece of work's first pass, or its one return after the first finish.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Round {
    First,
    Second,
}

impl Round {
    pub fn number(self) -> u8 {
        match self {
            Round::First => 1,
            Round::Second => 2,
        }
    }

    /// The round a number denotes.
    pub fn parse(number: &str) -> Option<Round> {
        match number {
            "1" => Some(Round::First),
            "2" => Some(Round::Second),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roles_use_their_newsroom_names_and_are_read_back_by_them() {
        let names: Vec<_> = Role::ALL.iter().map(|role| role.name()).collect();
        assert_eq!(
            names,
            [
                "observer",
                "desk",
                "reporter",
                "writer",
                "standards",
                "readers-editor",
                "copy-desk"
            ]
        );
        assert_eq!(Role::CopyDesk.possessive(), "the copy desk's");
        for role in Role::ALL {
            assert_eq!(Role::parse(role.name()), Some(role));
            assert_eq!(
                serde_json::to_string(&role).unwrap(),
                format!("\"{}\"", role.name())
            );
        }
        for name in ["editor", "boss", "Desk", ""] {
            assert_eq!(Role::parse(name), None, "{name}");
        }
        assert_eq!(Role::ReadersEditor.possessive(), "the reader's editor's");
    }

    #[test]
    fn rounds_are_numbered_and_read_back() {
        assert_eq!(Round::Second.number(), 2);
        assert_eq!(Round::parse("1"), Some(Round::First));
        assert_eq!(Round::parse("2"), Some(Round::Second));
        assert_eq!(Round::parse("3"), None);
    }
}

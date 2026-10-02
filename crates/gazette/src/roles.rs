//! The five newsroom roles, the tasks they are handed and the day's rounds.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Role {
    Reporter,
    Editor,
    Writer,
    Standards,
    ReadersEditor,
}

impl Role {
    pub const ALL: [Role; 5] = [
        Role::Reporter,
        Role::Editor,
        Role::Writer,
        Role::Standards,
        Role::ReadersEditor,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Role::Reporter => "reporter",
            Role::Editor => "editor",
            Role::Writer => "writer",
            Role::Standards => "standards",
            Role::ReadersEditor => "readers-editor",
        }
    }
}

/// A kind of hand-over; each has one note under `gazette/handover/`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TaskKind {
    ReporterPitch,
    EditorMeeting,
    ReporterReport,
    Writer,
    Standards,
    EditorFinish,
    EditorCorrection,
    ReadersEditor,
}

impl TaskKind {
    pub const ALL: [TaskKind; 8] = [
        TaskKind::ReporterPitch,
        TaskKind::EditorMeeting,
        TaskKind::ReporterReport,
        TaskKind::Writer,
        TaskKind::Standards,
        TaskKind::EditorFinish,
        TaskKind::EditorCorrection,
        TaskKind::ReadersEditor,
    ];

    pub fn name(self) -> &'static str {
        match self {
            TaskKind::ReporterPitch => "reporter-pitch",
            TaskKind::EditorMeeting => "editor-meeting",
            TaskKind::ReporterReport => "reporter-report",
            TaskKind::Writer => "writer",
            TaskKind::Standards => "standards",
            TaskKind::EditorFinish => "editor-finish",
            TaskKind::EditorCorrection => "editor-correction",
            TaskKind::ReadersEditor => "readers-editor",
        }
    }

    pub fn role(self) -> Role {
        match self {
            TaskKind::ReporterPitch | TaskKind::ReporterReport => Role::Reporter,
            TaskKind::EditorMeeting | TaskKind::EditorFinish | TaskKind::EditorCorrection => {
                Role::Editor
            }
            TaskKind::Writer => Role::Writer,
            TaskKind::Standards => Role::Standards,
            TaskKind::ReadersEditor => Role::ReadersEditor,
        }
    }

    /// The task ID of a round: `reporter-pitch-1`, `editor-finish-2`.
    pub fn round(self, round: Round) -> String {
        format!("{}-{}", self.name(), round.number())
    }
}

/// A piece of work's first pass, or its one return after a send-back.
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
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roles_use_their_newsroom_names() {
        let names: Vec<_> = Role::ALL.iter().map(|role| role.name()).collect();
        assert_eq!(
            names,
            [
                "reporter",
                "editor",
                "writer",
                "standards",
                "readers-editor"
            ]
        );
        assert_eq!(
            serde_json::to_string(&Role::ReadersEditor).unwrap(),
            "\"readers-editor\""
        );
    }

    #[test]
    fn each_task_belongs_to_one_role() {
        assert_eq!(TaskKind::ReporterPitch.role(), Role::Reporter);
        assert_eq!(TaskKind::EditorCorrection.role(), Role::Editor);
        assert_eq!(TaskKind::ReadersEditor.name(), "readers-editor");
        assert_eq!(Round::Second.number(), 2);
    }
}

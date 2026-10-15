//! The newsroom's doctrine, compiled into the binary from `gazette/`.

use crate::roles::{Role, TaskKind};

pub const CHARTER: &str = include_str!("../../../gazette/charter.md");
pub const READER: &str = include_str!("../../../gazette/reader.md");
pub const BINDINGS: &str = include_str!("../../../gazette/agents.toml");
pub const STYLESHEET: &[u8] = include_bytes!("../../../gazette/site.css");
pub const INTERVIEW_BRIEF: &str = include_str!("../../../gazette/interview.md");
pub const REPAIR: &str = include_str!("../../../gazette/handover/repair.md");
pub const SKILLS: &[(&str, &str)] = &[(
    "interview",
    include_str!("../../../gazette/skills/interview/SKILL.md"),
)];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    Makeup,
    Returns,
    Article,
}

pub fn shape(shape: Shape) -> &'static str {
    match shape {
        Shape::Makeup => include_str!("../../../gazette/handover/makeup.md"),
        Shape::Returns => include_str!("../../../gazette/handover/returns.md"),
        Shape::Article => include_str!("../../../gazette/handover/article.md"),
    }
}

/// The first nonblank line beneath a skill's headings.
pub fn skill_description(text: &str) -> &str {
    text.lines()
        .map(str::trim)
        .find(|line| !line.is_empty() && !line.starts_with('#'))
        .unwrap_or("")
}

/// A role's founding craft, copied into each new newsroom.
pub fn craft(role: Role) -> &'static str {
    match role {
        Role::Reporter => include_str!("../../../gazette/craft/reporter.md"),
        Role::Editor => include_str!("../../../gazette/craft/editor.md"),
        Role::Writer => include_str!("../../../gazette/craft/writer.md"),
        Role::Standards => include_str!("../../../gazette/craft/standards.md"),
        Role::ReadersEditor => include_str!("../../../gazette/craft/readers-editor.md"),
    }
}

/// The hand-over note for a kind of task.
pub fn handover(kind: TaskKind) -> &'static str {
    match kind {
        TaskKind::ReporterPitch => include_str!("../../../gazette/handover/reporter-pitch.md"),
        TaskKind::EditorMeeting => include_str!("../../../gazette/handover/editor-meeting.md"),
        TaskKind::ReporterReport => include_str!("../../../gazette/handover/reporter-report.md"),
        TaskKind::Writer => include_str!("../../../gazette/handover/writer.md"),
        TaskKind::Standards => include_str!("../../../gazette/handover/standards.md"),
        TaskKind::EditorFinish => include_str!("../../../gazette/handover/editor-finish.md"),
        TaskKind::EditorCorrection => {
            include_str!("../../../gazette/handover/editor-correction.md")
        }
        TaskKind::ReadersEditor => include_str!("../../../gazette/handover/readers-editor.md"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::roles::{Role, TaskKind};
    use std::path::Path;

    fn source(relative: &str) -> String {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../gazette")
            .join(relative);
        std::fs::read_to_string(path).unwrap()
    }

    #[test]
    fn the_binary_carries_the_doctrine_unchanged() {
        assert_eq!(CHARTER, source("charter.md"));
        assert_eq!(READER, source("reader.md"));
        assert_eq!(BINDINGS, source("agents.toml"));
        assert_eq!(INTERVIEW_BRIEF, source("interview.md"));
        for (kind, name) in [
            (Shape::Makeup, "makeup"),
            (Shape::Returns, "returns"),
            (Shape::Article, "article"),
        ] {
            assert_eq!(shape(kind), source(&format!("handover/{name}.md")));
        }
        assert_eq!(REPAIR, source("handover/repair.md"));
        assert_eq!(STYLESHEET, source("site.css").as_bytes());
        for role in Role::ALL {
            assert_eq!(craft(role), source(&format!("craft/{}.md", role.name())));
        }
        for (name, text) in SKILLS {
            assert_eq!(*text, source(&format!("skills/{name}/SKILL.md")));
        }
        for kind in TaskKind::ALL {
            assert_eq!(
                handover(kind),
                source(&format!("handover/{}.md", kind.name()))
            );
        }
    }

    #[test]
    fn every_founding_skill_opens_with_a_title_and_a_description() {
        let skills = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../gazette/skills");
        for role in [
            "observer",
            "desk",
            "reporter",
            "writer",
            "standards",
            "readers-editor",
        ] {
            let directory = skills.join(role);
            assert!(
                directory.join("shift/SKILL.md").is_file(),
                "{role} must have a shift skill"
            );
            for entry in std::fs::read_dir(directory).unwrap() {
                let path = entry.unwrap().path().join("SKILL.md");
                let text = std::fs::read_to_string(&path).unwrap();
                let title = text.lines().next().unwrap_or("");
                assert!(title.starts_with("# "), "{} needs a title", path.display());
                let description = skill_description(&text);
                assert!(
                    !description.is_empty(),
                    "{} needs a description",
                    path.display()
                );
                assert_ne!(description, title.trim_start_matches("# "));
            }
        }
    }

    #[test]
    fn skill_descriptions_skip_headings_and_blank_lines() {
        assert_eq!(
            skill_description(
                "\n # Interview\n\n## Technique\n\n  Ask the subject.  \nMore prose.\n"
            ),
            "Ask the subject."
        );
        assert_eq!(skill_description("# Interview\n\n"), "");
        assert_eq!(skill_description(""), "");
    }
}

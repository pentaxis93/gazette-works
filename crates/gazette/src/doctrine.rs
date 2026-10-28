//! The newsroom's doctrine, compiled into the binary from `gazette/`.

use crate::roles::Role;

pub const CHARTER: &str = include_str!("../../../gazette/charter.md");
pub const READER: &str = include_str!("../../../gazette/reader.md");
pub const BINDINGS: &str = include_str!("../../../gazette/agents.toml");
pub const STYLESHEET: &[u8] = include_bytes!("../../../gazette/site.css");
pub const PALETTE: &str = include_str!("../../../gazette/palette.toml");
pub const FONTS: [(&str, &[u8]); 3] = [
    (
        "jost",
        include_bytes!("../../../gazette/fonts/jost/jost-latin.woff2"),
    ),
    (
        "newsreader",
        include_bytes!("../../../gazette/fonts/newsreader/newsreader-latin.woff2"),
    ),
    (
        "fira-code",
        include_bytes!("../../../gazette/fonts/fira-code/fira-code-latin.woff2"),
    ),
];
pub const INTERVIEW_BRIEF: &str = include_str!("../../../gazette/interview.md");

/// Gazette's standing disclosure of its stake in WeForge, which the press
/// prints once in the footer of every page.
pub const DISCLOSURE: &str =
    "Gazette is WeForge’s own newspaper and a project on the forge it covers.";

/// The founding skills as `(role, name, text)`, each role's shift first and
/// the rest by name.
pub const SKILLS: &[(Role, &str, &str)] = &[
    (
        Role::Observer,
        "shift",
        include_str!("../../../gazette/skills/observer/shift/SKILL.md"),
    ),
    (
        Role::Observer,
        "file-the-budget",
        include_str!("../../../gazette/skills/observer/file-the-budget/SKILL.md"),
    ),
    (
        Role::Observer,
        "interview",
        include_str!("../../../gazette/skills/observer/interview/SKILL.md"),
    ),
    (
        Role::Observer,
        "keep-the-notebook",
        include_str!("../../../gazette/skills/observer/keep-the-notebook/SKILL.md"),
    ),
    (
        Role::Observer,
        "read-the-numbers",
        include_str!("../../../gazette/skills/observer/read-the-numbers/SKILL.md"),
    ),
    (
        Role::Observer,
        "read-the-world",
        include_str!("../../../gazette/skills/observer/read-the-world/SKILL.md"),
    ),
    (
        Role::Observer,
        "walk-the-beat",
        include_str!("../../../gazette/skills/observer/walk-the-beat/SKILL.md"),
    ),
    (
        Role::Desk,
        "shift",
        include_str!("../../../gazette/skills/desk/shift/SKILL.md"),
    ),
    (
        Role::Desk,
        "assign",
        include_str!("../../../gazette/skills/desk/assign/SKILL.md"),
    ),
    (
        Role::Desk,
        "commission-the-writing",
        include_str!("../../../gazette/skills/desk/commission-the-writing/SKILL.md"),
    ),
    (
        Role::Desk,
        "correct",
        include_str!("../../../gazette/skills/desk/correct/SKILL.md"),
    ),
    (
        Role::Desk,
        "finish",
        include_str!("../../../gazette/skills/desk/finish/SKILL.md"),
    ),
    (
        Role::Desk,
        "make-up",
        include_str!("../../../gazette/skills/desk/make-up/SKILL.md"),
    ),
    (
        Role::Desk,
        "news-conference",
        include_str!("../../../gazette/skills/desk/news-conference/SKILL.md"),
    ),
    (
        Role::Desk,
        "write-the-front-page",
        include_str!("../../../gazette/skills/desk/write-the-front-page/SKILL.md"),
    ),
    (
        Role::Reporter,
        "shift",
        include_str!("../../../gazette/skills/reporter/shift/SKILL.md"),
    ),
    (
        Role::Reporter,
        "establish-the-story",
        include_str!("../../../gazette/skills/reporter/establish-the-story/SKILL.md"),
    ),
    (
        Role::Reporter,
        "give-the-desk-the-news",
        include_str!("../../../gazette/skills/reporter/give-the-desk-the-news/SKILL.md"),
    ),
    (
        Role::Reporter,
        "interview",
        include_str!("../../../gazette/skills/reporter/interview/SKILL.md"),
    ),
    (
        Role::Writer,
        "shift",
        include_str!("../../../gazette/skills/writer/shift/SKILL.md"),
    ),
    (
        Role::Writer,
        "say-what-it-is",
        include_str!("../../../gazette/skills/writer/say-what-it-is/SKILL.md"),
    ),
    (
        Role::Writer,
        "use-the-page",
        include_str!("../../../gazette/skills/writer/use-the-page/SKILL.md"),
    ),
    (
        Role::Writer,
        "write-a-brief",
        include_str!("../../../gazette/skills/writer/write-a-brief/SKILL.md"),
    ),
    (
        Role::Writer,
        "write-tight",
        include_str!("../../../gazette/skills/writer/write-tight/SKILL.md"),
    ),
    (
        Role::Standards,
        "shift",
        include_str!("../../../gazette/skills/standards/shift/SKILL.md"),
    ),
    (
        Role::Standards,
        "check-the-facts",
        include_str!("../../../gazette/skills/standards/check-the-facts/SKILL.md"),
    ),
    (
        Role::ReadersEditor,
        "shift",
        include_str!("../../../gazette/skills/readers-editor/shift/SKILL.md"),
    ),
    (
        Role::ReadersEditor,
        "read-as-the-reader",
        include_str!("../../../gazette/skills/readers-editor/read-as-the-reader/SKILL.md"),
    ),
    (
        Role::ReadersEditor,
        "revise-a-skill",
        include_str!("../../../gazette/skills/readers-editor/revise-a-skill/SKILL.md"),
    ),
    (
        Role::ReadersEditor,
        "write-the-memo",
        include_str!("../../../gazette/skills/readers-editor/write-the-memo/SKILL.md"),
    ),
];

/// The first nonblank line beneath a skill's headings.
pub fn skill_description(text: &str) -> &str {
    text.lines()
        .map(str::trim)
        .find(|line| !line.is_empty() && !line.starts_with('#'))
        .unwrap_or("")
}

/// The name, description and body of a skill opening with frontmatter.
pub fn skill_frontmatter(text: &str) -> Option<(String, String, &str)> {
    let mut lines = text.split_inclusive('\n');
    let opening = lines.next()?;
    if opening.trim_end_matches(['\r', '\n']) != "---" {
        return None;
    }
    let mut offset = opening.len();
    let mut name = None;
    let mut description = None;
    for line in lines {
        offset += line.len();
        let line = line.trim_end_matches(['\r', '\n']);
        if line == "---" {
            return Some((name?, description?, &text[offset..]));
        }
        if let Some(value) = line.strip_prefix("name:") {
            name = (!value.trim().is_empty()).then(|| value.trim().to_string());
        } else if let Some(value) = line.strip_prefix("description:") {
            description = (!value.trim().is_empty()).then(|| value.trim().to_string());
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::roles::Role;
    use std::path::Path;

    fn source(relative: &str) -> String {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../gazette")
            .join(relative);
        std::fs::read_to_string(path).unwrap()
    }

    #[test]
    fn skill_frontmatter_returns_the_name_description_and_body() {
        for newline in ["\n", "\r\n"] {
            let text = "---\nname: check-the-facts\ndescription: Read when a claim needs evidence.\n---\n\n# Check the facts\n".replace('\n', newline);
            let (name, description, body) = skill_frontmatter(&text).unwrap();
            assert_eq!(name, "check-the-facts");
            assert_eq!(description, "Read when a claim needs evidence.");
            assert_eq!(body, format!("{newline}# Check the facts{newline}"));
        }
        for text in [
            "# Check the facts\n\nRead when a claim needs evidence.",
            "\n---\nname: check-the-facts\ndescription: Read when a claim needs evidence.\n---\n",
            "---\nname: check-the-facts\ndescription: Read when a claim needs evidence.\n",
            "---\nname: check-the-facts\n---\nA skill.",
            "---\ndescription: Read when a claim needs evidence.\n---\nA skill.",
            "---\nname: \ndescription: Read when a claim needs evidence.\n---\nA skill.",
            "---\nname: check-the-facts\ndescription: \n---\nA skill.",
        ] {
            assert!(skill_frontmatter(text).is_none(), "{text}");
        }
    }

    #[test]
    fn the_binary_carries_the_doctrine_unchanged() {
        assert_eq!(CHARTER, source("charter.md"));
        assert_eq!(READER, source("reader.md"));
        assert_eq!(BINDINGS, source("agents.toml"));
        assert_eq!(INTERVIEW_BRIEF, source("interview.md"));
        assert_eq!(PALETTE, source("palette.toml"));
        assert_eq!(STYLESHEET, source("site.css").as_bytes());
        for (role, name, text) in SKILLS {
            assert_eq!(
                *text,
                source(&format!("skills/{}/{name}/SKILL.md", role.name()))
            );
        }
    }

    #[test]
    fn the_binary_carries_the_fonts_unchanged() {
        for (name, bytes) in FONTS {
            let path = Path::new(env!("CARGO_MANIFEST_DIR"))
                .join(format!("../../gazette/fonts/{name}/{name}-latin.woff2"));
            assert_eq!(*bytes, std::fs::read(path).unwrap(), "{name}");
        }
    }

    #[test]
    fn every_font_is_a_woff2_under_the_licence_beside_it() {
        let fonts = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../gazette/fonts");
        let mut total = 0;
        for (name, bytes) in FONTS {
            assert!(bytes.starts_with(b"wOF2"), "{name}");
            total += bytes.len();
            let licence = std::fs::read_to_string(fonts.join(name).join("OFL.txt")).unwrap();
            assert!(
                licence.contains("SIL Open Font License, Version 1.1"),
                "{name}"
            );
            let attribution = licence
                .lines()
                .take_while(|line| !line.starts_with("SIL OPEN FONT LICENSE"))
                .collect::<Vec<_>>()
                .join("\n");
            assert!(!attribution.contains("Reserved Font Name"), "{name}");
        }
        assert!(total < 512_000, "{total}");
    }

    #[test]
    fn every_role_has_its_founding_skills_in_order_with_the_shift_first() {
        let skills = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../gazette/skills");
        let mut on_disk: Vec<String> = std::fs::read_dir(&skills)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        on_disk.sort();
        let mut roles: Vec<String> = Role::ALL.iter().map(|role| role.name().into()).collect();
        roles.sort();
        assert_eq!(on_disk, roles);
        for role in Role::ALL {
            let compiled: Vec<&str> = SKILLS
                .iter()
                .filter(|(owner, _, _)| *owner == role)
                .map(|(_, name, _)| *name)
                .collect();
            let mut names: Vec<String> = std::fs::read_dir(skills.join(role.name()))
                .unwrap()
                .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
                .filter(|name| name != "shift")
                .collect();
            names.sort();
            names.insert(0, "shift".into());
            assert_eq!(compiled, names, "{}", role.name());
        }
    }

    #[test]
    fn every_founding_skill_opens_with_a_title_and_a_description() {
        let skills = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../gazette/skills");
        for role in Role::ALL.map(Role::name) {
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
    fn no_founding_skill_states_a_filing_label_or_heading() {
        for (role, name, text) in SKILLS {
            assert_eq!(
                crate::filing::form_stated(text),
                None,
                "{}/{name} states the form of a filing",
                role.name()
            );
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

//! The newsroom's bindings, page assets and skill frontmatter parser.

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

/// Gazette's standing disclosure of its stake in WeForge, which the press
/// prints once in the footer of every page.
pub const DISCLOSURE: &str =
    "Gazette is WeForge’s own newspaper and a project on the forge it covers.";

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
    fn the_binary_carries_the_bindings_palette_and_stylesheet_unchanged() {
        assert_eq!(BINDINGS, source("agents.toml"));
        assert_eq!(PALETTE, source("palette.toml"));
        assert_eq!(STYLESHEET, source("site.css").as_bytes());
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
}

use crate::{doctrine, json};
use maud::{Markup, html};
use serde::Deserialize;
use std::collections::BTreeMap;
use std::sync::OnceLock;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Palette {
    pub revision: String,
    pub tokens: BTreeMap<String, Token>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Token {
    pub weforge: String,
    pub light: String,
    pub dark: String,
    #[serde(default)]
    pub note: Option<String>,
}

impl Palette {
    pub fn parse(text: &str) -> Result<Palette, String> {
        let palette: Palette = toml::from_str(text).map_err(|error| error.to_string())?;
        for (name, token) in &palette.tokens {
            for value in [&token.light, &token.dark] {
                let valid = value.strip_prefix('#').is_some_and(|hex| {
                    hex.len() == 6
                        && hex
                            .bytes()
                            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
                });
                if !valid {
                    return Err(format!("token {name} has invalid colour {value:?}"));
                }
            }
        }
        Ok(palette)
    }
}

pub fn palette() -> &'static Palette {
    static PALETTE: OnceLock<Palette> = OnceLock::new();
    PALETTE.get_or_init(|| {
        Palette::parse(crate::doctrine::PALETTE).expect("shipped palette must be valid")
    })
}

#[derive(Debug)]
pub struct Look {
    pub stylesheet: String,
    pub body_face: String,
    pub files: BTreeMap<String, Vec<u8>>,
}

impl Look {
    pub fn compile(
        palette: &Palette,
        source: &str,
        fonts: &[(&str, &[u8])],
    ) -> Result<Look, String> {
        for rest in source.split("var(--").skip(1) {
            if let Some((name, _)) = rest.split_once(')')
                && !palette.tokens.contains_key(name)
            {
                return Err(format!("stylesheet names unknown palette token {name}"));
            }
        }
        for rest in source.split("/fonts/").skip(1) {
            if let Some((name, _)) = rest.split_once(".woff2")
                && !fonts.iter().any(|(font, _)| *font == name)
            {
                return Err(format!("stylesheet names font {name} which is not shipped"));
            }
        }
        for (name, _) in fonts {
            if !source.contains(&format!("/fonts/{name}.woff2")) {
                return Err(format!(
                    "shipped font {name} is not named in the stylesheet"
                ));
            }
        }

        let mut css = String::from(":root{color-scheme:light dark;");
        for (name, token) in &palette.tokens {
            css.push_str(&format!("--{name}:{};", token.light));
        }
        css.push_str("}@media (prefers-color-scheme: dark){:root{");
        for (name, token) in &palette.tokens {
            css.push_str(&format!("--{name}:{};", token.dark));
        }
        css.push_str("}}\n");

        let mut files = BTreeMap::new();
        let mut source = source.to_string();
        let mut body_face = None;
        for (name, bytes) in fonts {
            let path = format!("fonts/{name}-{}.woff2", json::sha256_hex(bytes));
            source = source.replace(
                &format!("url(\"/fonts/{name}.woff2\")"),
                &format!("url(\"/{path}\")"),
            );
            if *name == "newsreader" {
                body_face = Some(path.clone());
            }
            files.insert(path, bytes.to_vec());
        }
        let body_face = body_face.ok_or("body font newsreader is not shipped")?;
        css.push_str(&source);
        let stylesheet = format!("site-{}.css", json::sha256_hex(css.as_bytes()));
        files.insert(stylesheet.clone(), css.into_bytes());
        Ok(Look {
            stylesheet,
            body_face,
            files,
        })
    }
}

pub fn look() -> &'static Look {
    static LOOK: OnceLock<Look> = OnceLock::new();
    LOOK.get_or_init(|| {
        Look::compile(
            palette(),
            std::str::from_utf8(doctrine::STYLESHEET).expect("shipped stylesheet must be UTF-8"),
            &doctrine::FONTS,
        )
        .expect("shipped look must compile")
    })
}

pub fn head_links() -> Markup {
    let look = look();
    html! {
        link rel="preload" href={ "/" (look.body_face) } as="font" type="font/woff2" crossorigin;
        link rel="stylesheet" href={ "/" (look.stylesheet) };
    }
}

pub fn is_look_file(path: &str) -> bool {
    path.starts_with("fonts/")
        || (!path.contains('/') && path.starts_with("site-") && path.ends_with(".css"))
}

pub fn carry_page(page: &[u8]) -> Vec<u8> {
    let Ok(text) = std::str::from_utf8(page) else {
        return page.to_vec();
    };
    let stylesheet = "<link rel=\"stylesheet\" href=\"";
    if !text
        .find(stylesheet)
        .is_some_and(|start| text[start..].contains('>'))
    {
        return page.to_vec();
    }
    let mut carried = text.to_string();
    while let Some(start) = carried.find("<link rel=\"preload\" href=\"/fonts/") {
        let Some(end) = carried[start..].find('>') else {
            break;
        };
        carried.replace_range(start..start + end + 1, "");
    }
    if let Some(start) = carried.find(stylesheet)
        && let Some(end) = carried[start..].find('>')
    {
        carried.replace_range(start..start + end + 1, &head_links().into_string());
    }
    carried.into_bytes()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::doctrine;

    #[test]
    fn the_shipped_palette_has_the_seven_tokens_from_the_explorer() {
        let palette = palette();
        assert_eq!(palette.revision, "25af07b3");
        let expect = |name: &str, weforge: &str, light: &str, dark: &str| {
            let token = &palette.tokens[name];
            assert_eq!(
                (
                    token.weforge.as_str(),
                    token.light.as_str(),
                    token.dark.as_str()
                ),
                (weforge, light, dark),
                "{name}"
            );
        };
        expect("ground", "surface-base", "#f0f3f2", "#040907");
        expect("ink", "text-primary", "#28302d", "#dae4e1");
        expect("ink-muted", "text-secondary", "#3c4542", "#c0cac7");
        expect("rule", "border-strong", "#b6c0bd", "#3d4643");
        expect("brand", "surface-brand-primary", "#016e5b", "#49b49b");
        expect("on-brand", "text-on-brand", "#f8fbfa", "#101816");
        expect(
            "correction",
            "feedback-warning-border",
            "#d48806",
            "#ad6800",
        );
        assert_eq!(palette.tokens.len(), 7);
    }

    #[test]
    fn a_value_that_is_not_a_lowercase_hex_colour_is_refused() {
        let text = "revision = \"x\"\n[tokens.ground]\nweforge = \"surface-base\"\nlight = \"#F0F3F2\"\ndark = \"#040907\"\n";
        let error = Palette::parse(text).unwrap_err();
        assert!(
            error.contains("ground") && error.contains("#F0F3F2"),
            "{error}"
        );
    }

    #[test]
    fn a_field_the_palette_does_not_know_is_refused() {
        let text = "revision = \"x\"\n[tokens.ground]\nweforge = \"surface-base\"\nlight = \"#f0f3f2\"\ndark = \"#040907\"\nhover = \"#000000\"\n";
        assert!(Palette::parse(text).unwrap_err().contains("hover"));
    }

    fn source() -> &'static str {
        std::str::from_utf8(doctrine::STYLESHEET).unwrap()
    }

    #[test]
    fn the_three_faces_are_declared_once_each_and_swap_in() {
        let faces: Vec<&str> = source().split("@font-face").skip(1).collect();
        assert_eq!(faces.len(), 3);
        for (face, family) in faces
            .iter()
            .zip(["\"Jost\"", "\"Newsreader\"", "\"Fira Code\""])
        {
            let block = &face[..face.find('}').unwrap()];
            assert!(
                block.contains(family) && block.contains("font-display: swap"),
                "{block}"
            );
        }
        for level in [
            "font-family: \"Jost\"",
            "font-family: \"Newsreader\"",
            "font-family: \"Fira Code\"",
        ] {
            assert!(
                source().matches(level).count() >= 2,
                "{level} is declared but never used"
            );
        }
    }

    #[test]
    fn the_shipped_look_compiles_to_one_stylesheet_and_three_fonts() {
        let look = look();
        assert!(look.stylesheet.starts_with("site-") && look.stylesheet.ends_with(".css"));
        assert!(
            look.body_face.starts_with("fonts/newsreader-") && look.body_face.ends_with(".woff2")
        );
        let mut keys: Vec<&str> = look.files.keys().map(String::as_str).collect();
        keys.sort();
        assert_eq!(keys.len(), 4);
        assert!(keys.iter().filter(|k| k.starts_with("fonts/")).count() == 3);
        assert!(look.files.contains_key(&look.body_face));
    }

    #[test]
    fn the_compiled_stylesheet_declares_both_themes() {
        let css = std::str::from_utf8(&look().files[&look().stylesheet]).unwrap();
        let light = css.find("--ground:#f0f3f2").unwrap();
        let dark = css.find("@media (prefers-color-scheme: dark)").unwrap();
        assert!(css[..dark].contains("color-scheme:light dark"));
        assert!(light < dark);
        assert!(css[dark..].contains("--ground:#040907"));
        assert!(css[dark..].contains("--brand:#49b49b"));
    }

    #[test]
    fn every_font_url_in_the_stylesheet_names_a_shipped_file() {
        let look = look();
        let css = std::str::from_utf8(&look.files[&look.stylesheet]).unwrap();
        let urls: Vec<&str> = css
            .match_indices("url(\"/fonts/")
            .map(|(i, _)| {
                let rest = &css[i + "url(\"/".len()..];
                &rest[..rest.find('"').unwrap()]
            })
            .collect();
        assert_eq!(urls.len(), 3);
        for url in urls {
            assert!(look.files.contains_key(url), "{url}");
        }
    }

    #[test]
    fn a_changed_font_changes_the_stylesheet_name() {
        let one = Look::compile(palette(), source(), &doctrine::FONTS).unwrap();
        let mut fonts = doctrine::FONTS;
        fonts[0].1 = b"wOF2 another jost" as &[u8];
        let two = Look::compile(palette(), source(), &fonts).unwrap();
        assert_ne!(one.stylesheet, two.stylesheet);
    }

    #[test]
    fn a_source_colour_outside_the_palette_is_refused() {
        let error =
            Look::compile(palette(), "a { color: var(--sky); }", &doctrine::FONTS).unwrap_err();
        assert!(error.contains("sky"), "{error}");
    }

    #[test]
    fn a_font_the_stylesheet_names_but_does_not_ship_is_refused() {
        let css = source().replace("/fonts/jost.woff2", "/fonts/jsot.woff2");
        let error = Look::compile(palette(), &css, &doctrine::FONTS).unwrap_err();
        assert!(error.contains("jsot"), "{error}");
    }

    #[test]
    fn the_stylesheet_source_takes_every_colour_from_the_palette() {
        assert!(!source().contains('#'));
        for name in palette().tokens.keys() {
            assert!(
                source().contains(&format!("var(--{name})")),
                "{name} is unused"
            );
        }
    }

    #[test]
    fn carry_page_points_a_page_at_the_current_look() {
        let page = r#"<html><head><title>x</title><link rel="preload" href="/fonts/old-1.woff2" as="font" type="font/woff2" crossorigin><link rel="stylesheet" href="/site-old.css"></head><body></body></html>"#;
        let carried = String::from_utf8(carry_page(page.as_bytes())).unwrap();
        let expected = format!(
            "<html><head><title>x</title>{}</head><body></body></html>",
            head_links().into_string()
        );
        assert_eq!(carried, expected);
        assert_eq!(carry_page(carried.as_bytes()), carried.as_bytes());
    }

    #[test]
    fn a_page_without_a_stylesheet_link_is_carried_unchanged() {
        assert_eq!(
            carry_page(b"<html><head></head></html>"),
            b"<html><head></head></html>"
        );
        assert_eq!(carry_page(&[0xff, 0xfe]), vec![0xff, 0xfe]);
    }

    #[test]
    fn look_files_are_the_root_stylesheet_and_the_fonts() {
        assert!(is_look_file("site-abc.css"));
        assert!(is_look_file("fonts/jost-abc.woff2"));
        assert!(!is_look_file("stories/2026-10-15-x/index.html"));
        assert!(!is_look_file("editions/site-abc.css"));
    }

    #[test]
    fn a_shipped_font_the_stylesheet_never_names_is_refused() {
        let mut fonts = doctrine::FONTS.to_vec();
        fonts.push(("unused", b"wOF2 unused"));
        let error = Look::compile(palette(), source(), &fonts).unwrap_err();
        assert!(error.contains("unused"), "{error}");
    }

    #[test]
    fn compiled_bytes_determine_the_release_names() {
        let palette = Palette::parse(concat!(
            "revision = \"test\"\n",
            "[tokens.ink]\nweforge = \"text-primary\"\nlight = \"#040506\"\ndark = \"#ddeeff\"\n",
            "[tokens.ground]\nweforge = \"surface-base\"\nlight = \"#010203\"\ndark = \"#aabbcc\"\n"
        ))
        .unwrap();
        let look = Look::compile(
            &palette,
            "a{color:var(--ink)}@font-face{src:url(\"/fonts/newsreader.woff2\")}",
            &[("newsreader", b"abc")],
        )
        .unwrap();
        assert_eq!(
            look.body_face,
            "fonts/newsreader-ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad.woff2"
        );
        assert_eq!(
            look.stylesheet,
            "site-9c8fe2d8cd5a4dd3469d2d6da689f3233e06ff28d53958e2588317069a76aff5.css"
        );
        assert_eq!(look.files[&look.body_face], b"abc");
        assert_eq!(look.files[&look.stylesheet], concat!(
            ":root{color-scheme:light dark;--ground:#010203;--ink:#040506;}",
            "@media (prefers-color-scheme: dark){:root{--ground:#aabbcc;--ink:#ddeeff;}}\n",
            "a{color:var(--ink)}@font-face{src:url(\"/fonts/newsreader-ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad.woff2\")}"
        ).as_bytes());
    }

    #[test]
    fn carry_page_removes_every_font_preload_and_keeps_other_links() {
        let page = concat!(
            "<head><link rel=\"preload\" href=\"/fonts/one.woff2\" as=\"font\">",
            "<link rel=\"icon\" href=\"/icon.svg\">",
            "<link rel=\"preload\" href=\"/fonts/two.woff2\" as=\"font\">",
            "<link rel=\"stylesheet\" href=\"/site-old.css\"></head><body>Édition</body>"
        );
        let expected = format!(
            "<head><link rel=\"icon\" href=\"/icon.svg\">{}</head><body>Édition</body>",
            head_links().into_string()
        );
        assert_eq!(carry_page(page.as_bytes()), expected.as_bytes());
    }

    #[test]
    fn head_links_preloads_the_body_font_before_the_stylesheet() {
        let links = head_links().into_string();
        assert_eq!(
            links,
            format!(
                "<link rel=\"preload\" href=\"/{}\" as=\"font\" type=\"font/woff2\" crossorigin><link rel=\"stylesheet\" href=\"/{}\">",
                look().body_face,
                look().stylesheet
            )
        );
    }
}

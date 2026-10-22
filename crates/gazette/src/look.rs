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

#[cfg(test)]
mod tests {
    use super::*;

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
}

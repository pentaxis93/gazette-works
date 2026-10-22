use std::collections::BTreeMap;

struct Scopes {
    light: BTreeMap<String, String>,
    dark: BTreeMap<String, String>,
}

fn declarations(css: &str) -> Scopes {
    let mut uncommented = String::new();
    let mut rest = css;
    while let Some((before, comment)) = rest.split_once("/*") {
        uncommented.push_str(before);
        let Some((_, after)) = comment.split_once("*/") else {
            rest = "";
            break;
        };
        rest = after;
    }
    uncommented.push_str(rest);

    let mut scopes = Scopes {
        light: BTreeMap::new(),
        dark: BTreeMap::new(),
    };
    let mut rest = uncommented.as_str();
    while let Some((_, root)) = rest.split_once(":root") {
        let Some((selector, block)) = root.split_once('{') else {
            break;
        };
        let Some((block, after)) = block.split_once('}') else {
            break;
        };
        rest = after;
        let scope = match selector.trim() {
            "" => &mut scopes.light,
            "[data-theme=\"dark\"]" => &mut scopes.dark,
            _ => continue,
        };
        for declaration in block.split(';') {
            if let Some((name, value)) = declaration.split_once(':') {
                let name = name.trim();
                if name.starts_with("--") {
                    scope.insert(name.to_string(), value.trim().to_lowercase());
                }
            }
        }
    }
    scopes
}

fn resolve(scopes: &Scopes, name: &str, dark: bool) -> Result<String, String> {
    let value = dark
        .then(|| scopes.dark.get(name))
        .flatten()
        .or_else(|| scopes.light.get(name))
        .ok_or_else(|| format!("{name} is not declared"))?;
    if let Some(property) = value.strip_prefix("var(").and_then(|v| v.strip_suffix(')')) {
        let property = property.split(',').next().unwrap().trim();
        resolve(scopes, property, dark)
    } else {
        Ok(value.clone())
    }
}

fn explorer_css(source: &str) -> Result<String, String> {
    if source.starts_with("http://") || source.starts_with("https://") {
        let client = gazette::http::client().map_err(|error| error.to_string())?;
        let fetched = gazette::http::get(&client, source)?;
        if fetched.status != 200 {
            return Err(format!("{source} returned HTTP {}", fetched.status));
        }
        String::from_utf8(fetched.body).map_err(|error| error.to_string())
    } else {
        // Cargo runs tests from the package directory; a relative path names
        // a file from the repository root, where the check is run.
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join(source);
        std::fs::read_to_string(&path).map_err(|error| format!("{}: {error}", path.display()))
    }
}

const FIXTURE: &str = r#"
:root { --color-surface-base: var(--color-light-50); --color-text-on-brand: #F8FBFA ; --color-text-brand: var(--color-missing, #000); }
:root[data-theme="dark"] { --color-surface-base: var(--color-dark-0); --color-text-on-brand: #101816; }
:root { --color-light-50: #f0f3f2; --color-dark-0: #040907; }
"#;

#[test]
fn a_semantic_token_resolves_through_its_chain_in_each_theme() {
    let scopes = declarations(FIXTURE);
    assert_eq!(
        resolve(&scopes, "--color-surface-base", false).unwrap(),
        "#f0f3f2"
    );
    assert_eq!(
        resolve(&scopes, "--color-surface-base", true).unwrap(),
        "#040907"
    );
}

#[test]
fn values_compare_lowercased_and_trimmed() {
    let scopes = declarations(FIXTURE);
    assert_eq!(
        resolve(&scopes, "--color-text-on-brand", false).unwrap(),
        "#f8fbfa"
    );
    assert_eq!(
        resolve(&scopes, "--color-text-on-brand", true).unwrap(),
        "#101816"
    );
}

#[test]
fn a_var_with_a_fallback_resolves_its_named_property() {
    let scopes = declarations(FIXTURE);
    let error = resolve(&scopes, "--color-text-brand", false).unwrap_err();
    assert!(error.contains("--color-missing"), "{error}");
}

#[test]
fn a_token_the_explorer_no_longer_defines_is_reported() {
    let scopes = declarations(":root { --color-ground: #ffffff; }");
    assert!(
        resolve(&scopes, "--color-surface-base", false)
            .unwrap_err()
            .contains("--color-surface-base")
    );
}

#[test]
fn the_palette_matches_the_explorer() {
    let Ok(source) = std::env::var("GAZETTE_COLORS") else {
        eprintln!(
            "set GAZETTE_COLORS to the explorer's colors.css, a URL or a path, to run the palette check"
        );
        return;
    };
    let scopes = declarations(&explorer_css(&source).unwrap());
    let mut moved = Vec::new();
    for (name, token) in &gazette::look::palette().tokens {
        let property = format!("--color-{}", token.weforge);
        for (theme, ours, dark) in [("light", &token.light, false), ("dark", &token.dark, true)] {
            match resolve(&scopes, &property, dark) {
                Ok(theirs) if theirs == *ours => {}
                Ok(theirs) => moved.push(format!(
                    "{name} ({property}, {theme}): Gazette {ours}, explorer {theirs}"
                )),
                Err(error) => moved.push(format!("{name} ({property}, {theme}): {error}")),
            }
        }
    }
    assert!(
        moved.is_empty(),
        "the palette has moved:\n{}",
        moved.join("\n")
    );
}

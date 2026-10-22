# The Gazette's Look Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Give every Gazette page WeForge's palette in both themes, three shipped faces and a green-block nameplate, with a release that carries one stylesheet and one set of fonts and a check that reports when the forge's palette moves.

**Architecture:** A new `look` module compiles the stylesheet at first use: a palette prelude from `gazette/palette.toml`, then `gazette/site.css` with each font placeholder rewritten to the font's content-hashed path, named `site-<sha256>.css`. The renderer's shared head preloads the body face and links that stylesheet; the release builder re-points every carried page at it and drops the previous look's files. A gated integration test resolves the explorer's semantic tokens per theme and compares them with the palette.

**Tech Stack:** Rust 1.98 (`maud`, `toml`, `serde`, `sha2`, `reqwest` already in the crate), `pyftsubset` from fonttools 4.67.0 run through `uvx`, woff2 fonts under the SIL Open Font License 1.1.

**Spec:** `docs/superpowers/specs/2026-10-22-gazette-look-design.md`

**Library:** the reference library was searched for asset fingerprinting, cache busting, `@font-face`, `font-display`, `prefers-color-scheme`, design tokens, custom properties, subsetting and vendored copies, in the cards, the tables of contents and the originals. The two hits were an aside on Docker layer caching ("cache busting", *Build Financial Software with Generative AI*) and a Terraform Cloud product tier ("drift detection", *Mastering Terraform*). Nothing covered the question; this plan rests on the spec and the code.

## Global Constraints

- Open Font License faces only, each licence file shipped in the repository beside its font.
- Faces ship as Latin-subset woff2 files, variable where the family offers one; the three families together stay under half a megabyte (512,000 bytes).
- Every served file is compiled into the binary and served under a content-hashed name; a stylesheet and the fonts it names always agree.
- Light values sit on `:root`; dark values sit under `@media (prefers-color-scheme: dark)`; the root declares `color-scheme: light dark`. No script on any page. No style or type from another host.
- The seven tokens and their values, from the explorer's `colors.css` at commit `25af07b3` of 2026-09-11 (the live file still resolves to these on 2026-10-22):

  | token | WeForge token | light | dark |
  | --- | --- | --- | --- |
  | ground | `surface-base` | #f0f3f2 | #040907 |
  | ink | `text-primary` | #28302d | #dae4e1 |
  | ink-muted | `text-secondary` | #3c4542 | #c0cac7 |
  | rule | `border-strong` | #b6c0bd | #3d4643 |
  | brand | `surface-brand-primary` | #016e5b | #49b49b |
  | on-brand | `text-on-brand` | #f8fbfa | #101816 |
  | correction | `feedback-warning-border` | #d48806 | #ad6800 |

- The brand green fills the nameplate block, draws the talker's rules (2px), colours links and the focus ring, and nothing else. Corrections use the correction token for the aside's left rule and the section's top rule.
- Faces: Jost (nameplate, h1, h2, h3, section heads, the correction aside's heading), Newsreader (standfirst, body, lists, disclosure, edition list), Fira Code with tabular figures (dateline, bylines, the "paper of" date, source lines, citation capture times and revisions, the snapshot table). The body face is preloaded; all faces declare `font-display: swap` with a fallback in the same class.
- The 44rem measure, the line height and the padding stay.
- The drift check runs from the repository root, takes a URL or a path, and never runs at press time; nothing in the binary reaches for the explorer.
- All repository text is public copy. Commit messages describe the current work for a reader who knows nothing of its history.
- Before finishing, `cargo test`, `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check` pass from the repository root.

## Review Focus

1. The explorer renames or drops a token the palette names: the check must report that token by name, not panic (Task 6, `a_token_the_explorer_no_longer_defines_is_reported`).
2. The explorer writes a value as `var(--x, #fff)`, in upper case or with stray whitespace: the resolver takes the named property and compares values lowercased and trimmed (Task 6, `a_var_with_a_fallback_resolves_its_named_property`, `values_compare_lowercased_and_trimmed`).
3. A carried page with no stylesheet link in its head, or bytes that are not UTF-8: the release keeps it unchanged and still succeeds (Task 3, `a_page_without_a_stylesheet_link_is_carried_unchanged`).
4. The stylesheet names a font file the Gazette does not ship: compiling the look refuses it with the name, before a release could link a missing file (Task 3, `a_font_the_stylesheet_names_but_does_not_ship_is_refused`).
5. The dark block must follow the light declarations so the cascade lets it win (Task 3, `the_compiled_stylesheet_declares_both_themes` asserts the order).

---

### Task 1: Ship the faces

**Files:**
- Create: `gazette/fonts/subset.sh`
- Create: `gazette/fonts/jost/jost-latin.woff2`, `gazette/fonts/jost/OFL.txt`, `gazette/fonts/newsreader/newsreader-latin.woff2`, `gazette/fonts/newsreader/OFL.txt`, `gazette/fonts/fira-code/fira-code-latin.woff2`, `gazette/fonts/fira-code/OFL.txt`
- Modify: `crates/gazette/src/doctrine.rs` (constants at the top; tests at the bottom)

**Interfaces:**
- Produces: `pub const FONTS: [(&str, &[u8]); 3]` in `doctrine.rs`, in this order: `("jost", …)`, `("newsreader", …)`, `("fira-code", …)`. Later tasks name fonts by these names.

- [ ] **Step 1: Write the subsetting script**

`gazette/fonts/subset.sh`, run from the repository root with `sh gazette/fonts/subset.sh`. It downloads each family's variable TTF and licence from google/fonts at one pinned commit and subsets it to Google Fonts' Latin range. None of the three licences declares a Reserved Font Name, so the subsets keep their family names.

```sh
#!/bin/sh
# Builds the Gazette's three faces: Latin-subset, variable woff2 files cut
# from google/fonts at one commit with pyftsubset (fonttools 4.67.0), each
# with its licence beside it. Run from the repository root with
# `sh gazette/fonts/subset.sh`; it needs curl, uvx and network access.
set -eu
commit=45e3d5269e4a17d823f6d84470bc084dc5ae46f6
latin='U+0000-00FF,U+0131,U+0152-0153,U+02BB-02BC,U+02C6,U+02DA,U+02DC,U+0304,U+0308,U+0329,U+2000-206F,U+20AC,U+2122,U+2191,U+2193,U+2212,U+2215,U+FEFF,U+FFFD'
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
# Every face keeps the features that compose and place accents, follow the
# language and swap glyphs across its variable axes; each adds its own. Fira
# Code leaves out calt, its programming ligatures.
shaping=ccmp,locl,mark,mkmk,rvrn

# subset <google/fonts directory> <source file> <Gazette family> <layout features>
subset() {
  base="https://raw.githubusercontent.com/google/fonts/$commit/ofl/$1"
  curl -sSf -o "$work/$3.ttf" "$base/$2"
  curl -sSf -o "gazette/fonts/$3/OFL.txt" "$base/OFL.txt"
  uvx --from 'fonttools[woff]==4.67.0' pyftsubset "$work/$3.ttf" \
    --output-file="gazette/fonts/$3/$3-latin.woff2" --flavor=woff2 \
    --unicodes="$latin" --layout-features="$shaping,$4"
}

subset jost 'Jost%5Bwght%5D.ttf' jost kern,liga
subset newsreader 'Newsreader%5Bopsz%2Cwght%5D.ttf' newsreader kern,liga,tnum
subset firacode 'FiraCode%5Bwght%5D.ttf' fira-code kern,tnum
```

- [ ] **Step 2: Run it and check the output**

Run: `mkdir -p gazette/fonts/jost gazette/fonts/newsreader gazette/fonts/fira-code && sh gazette/fonts/subset.sh && ls -l gazette/fonts/*/ && head -c 4 gazette/fonts/jost/jost-latin.woff2; echo`
Expected: three `.woff2` files of roughly 26, 125 and 19 KB, three `OFL.txt` files whose first line starts `Copyright`, and `wOF2` printed.

- [ ] **Step 3: Write the failing tests in `doctrine.rs`'s test module**

```rust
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
        assert!(licence.contains("SIL Open Font License, Version 1.1"), "{name}");
        let attribution = licence
            .lines()
            .take_while(|line| !line.starts_with("SIL OPEN FONT LICENSE"))
            .collect::<Vec<_>>()
            .join("\n");
        assert!(!attribution.contains("Reserved Font Name"), "{name}");
    }
    assert!(total < 512_000, "{total}");
}
```

A family reserves its name in the copyright lines above the licence text; the licence body defines the term for every family, so the check reads only those lines.

- [ ] **Step 4: Run them to verify they fail**

Run: `cargo test -p gazette --lib doctrine::tests::every_font`
Expected: FAIL to compile, `FONTS` not found.

- [ ] **Step 5: Add the constant to `doctrine.rs` beside `STYLESHEET`**

`pub const FONTS: [(&str, &[u8]); 3]`, each entry an `include_bytes!` of the file under `gazette/fonts/`, in the order jost, newsreader, fira-code.

- [ ] **Step 6: Run the doctrine tests**

Run: `cargo test -p gazette --lib doctrine::tests`
Expected: PASS.

- [ ] **Step 7: Commit**

```bash
git add gazette/fonts crates/gazette/src/doctrine.rs
git commit -m "Ship Jost, Newsreader and Fira Code as Latin woff2 subsets with their licences"
```

---

### Task 2: The palette record

**Files:**
- Create: `gazette/palette.toml`
- Create: `crates/gazette/src/look.rs`
- Modify: `crates/gazette/src/lib.rs` (add `pub mod look;` between `json` and `newsroom`)
- Modify: `crates/gazette/src/doctrine.rs` (constant and the `the_binary_carries_the_doctrine_unchanged` test)

**Interfaces:**
- Produces: `pub const PALETTE: &str` in `doctrine.rs` (`include_str!` of `gazette/palette.toml`).
- Produces, in `look.rs`:
  - `#[derive(Deserialize)] #[serde(deny_unknown_fields)] pub struct Palette { pub revision: String, pub tokens: BTreeMap<String, Token> }`
  - `#[derive(Deserialize)] #[serde(deny_unknown_fields)] pub struct Token { pub weforge: String, pub light: String, pub dark: String, #[serde(default)] pub note: Option<String> }`
  - `impl Palette { pub fn parse(text: &str) -> Result<Palette, String> }` — refuses a `light` or `dark` value that is not `#` followed by six lowercase hex digits, naming the token.
  - `pub fn palette() -> &'static Palette` — `OnceLock`, parsed from `doctrine::PALETTE`; `expect`s, since the shipped text is tested.

- [ ] **Step 1: Write `gazette/palette.toml`**

```toml
# The Gazette's colours. Each token names the WeForge semantic token it takes
# its value from, resolved under the explorer's light and dark themes in its
# colors.css at the revision below. A note records a value moved one step
# along the same WeForge scale for contrast.
revision = "25af07b3"

[tokens.ground]
weforge = "surface-base"
light = "#f0f3f2"
dark = "#040907"

[tokens.ink]
weforge = "text-primary"
light = "#28302d"
dark = "#dae4e1"

[tokens.ink-muted]
weforge = "text-secondary"
light = "#3c4542"
dark = "#c0cac7"

[tokens.rule]
weforge = "border-strong"
light = "#b6c0bd"
dark = "#3d4643"

[tokens.brand]
weforge = "surface-brand-primary"
light = "#016e5b"
dark = "#49b49b"

[tokens.on-brand]
weforge = "text-on-brand"
light = "#f8fbfa"
dark = "#101816"

[tokens.correction]
weforge = "feedback-warning-border"
light = "#d48806"
dark = "#ad6800"
```

- [ ] **Step 2: Write the failing tests in a `tests` module at the bottom of `look.rs`**

```rust
#[test]
fn the_shipped_palette_has_the_seven_tokens_from_the_explorer() {
    let palette = palette();
    assert_eq!(palette.revision, "25af07b3");
    let expect = |name: &str, weforge: &str, light: &str, dark: &str| {
        let token = &palette.tokens[name];
        assert_eq!((token.weforge.as_str(), token.light.as_str(), token.dark.as_str()), (weforge, light, dark), "{name}");
    };
    expect("ground", "surface-base", "#f0f3f2", "#040907");
    expect("ink", "text-primary", "#28302d", "#dae4e1");
    expect("ink-muted", "text-secondary", "#3c4542", "#c0cac7");
    expect("rule", "border-strong", "#b6c0bd", "#3d4643");
    expect("brand", "surface-brand-primary", "#016e5b", "#49b49b");
    expect("on-brand", "text-on-brand", "#f8fbfa", "#101816");
    expect("correction", "feedback-warning-border", "#d48806", "#ad6800");
    assert_eq!(palette.tokens.len(), 7);
}

#[test]
fn a_value_that_is_not_a_lowercase_hex_colour_is_refused() {
    let text = "revision = \"x\"\n[tokens.ground]\nweforge = \"surface-base\"\nlight = \"#F0F3F2\"\ndark = \"#040907\"\n";
    let error = Palette::parse(text).unwrap_err();
    assert!(error.contains("ground") && error.contains("#F0F3F2"), "{error}");
}

#[test]
fn a_field_the_palette_does_not_know_is_refused() {
    let text = "revision = \"x\"\n[tokens.ground]\nweforge = \"surface-base\"\nlight = \"#f0f3f2\"\ndark = \"#040907\"\nhover = \"#000000\"\n";
    assert!(Palette::parse(text).unwrap_err().contains("hover"));
}
```

Add to `the_binary_carries_the_doctrine_unchanged` in `doctrine.rs`: `assert_eq!(PALETTE, source("palette.toml"));`.

- [ ] **Step 3: Run them to verify they fail**

Run: `cargo test -p gazette --lib look::tests`
Expected: FAIL to compile, module `look` not found.

- [ ] **Step 4: Implement `look.rs` with `Palette`, `Token`, `Palette::parse` and `palette()`, add `PALETTE` to `doctrine.rs`, register the module in `lib.rs`**

Parse with `toml::from_str`, mapping the error to its `to_string()`; then validate each token's two values.

- [ ] **Step 5: Run the tests**

Run: `cargo test -p gazette --lib look::tests` and `cargo test -p gazette --lib doctrine::tests`
Expected: PASS.

- [ ] **Step 6: Commit**

```bash
git add gazette/palette.toml crates/gazette/src/look.rs crates/gazette/src/lib.rs crates/gazette/src/doctrine.rs
git commit -m "Record the Gazette's palette as seven WeForge tokens resolved per theme"
```

---

### Task 3: The compiled look

**Files:**
- Modify: `crates/gazette/src/look.rs`
- Modify: `gazette/site.css` (every colour becomes a token; three `@font-face` rules at the top)

**Interfaces:**
- Consumes: `doctrine::STYLESHEET`, `doctrine::FONTS`, `palette()` from Tasks 1 and 2; `json::sha256_hex(&[u8]) -> String`.
- Produces, in `look.rs`:
  - `pub struct Look { pub stylesheet: String, pub body_face: String, pub files: BTreeMap<String, Vec<u8>> }` — `stylesheet` is the release path `site-<sha256>.css`; `body_face` the release path of the Newsreader file; `files` the stylesheet and every font keyed by release path.
  - `impl Look { pub fn compile(palette: &Palette, source: &str, fonts: &[(&str, &[u8])]) -> Result<Look, String> }`
  - `pub fn look() -> &'static Look` — `OnceLock` over `Look::compile(palette(), str::from_utf8(doctrine::STYLESHEET), &doctrine::FONTS)`, `expect`ed.
  - `pub fn head_links() -> maud::Markup` — the preload link for `body_face` then the stylesheet link, for the current look:
    `<link rel="preload" href="/fonts/newsreader-…woff2" as="font" type="font/woff2" crossorigin><link rel="stylesheet" href="/site-….css">`
  - `pub fn is_look_file(path: &str) -> bool` — true for `fonts/…` and for a root-level `site-….css`.
  - `pub fn carry_page(page: &[u8]) -> Vec<u8>` — in a UTF-8 page, deletes every `<link rel="preload" href="/fonts/…>` tag and replaces the `<link rel="stylesheet" href="…">` tag with `head_links()`; returns other bytes unchanged.

`compile` writes, in order: `:root{color-scheme:light dark;` then `--<token>:<light>;` per token in `BTreeMap` order, `}`, then `@media (prefers-color-scheme: dark){:root{` the dark values `}}`, a newline, then `source` with each `url("/fonts/<name>.woff2")` rewritten to `url("/fonts/<name>-<sha256 of the font>.woff2")`. It returns `Err` naming the offender when the source has a `var(--x)` that is not a palette token, a `/fonts/<name>.woff2` with no font of that name, or when a font given is never named. The stylesheet's release name is `site-<sha256 of the compiled text>.css`.

- [ ] **Step 1: Rewrite `gazette/site.css` on the tokens**

Keep every rule the file has. Replace each literal colour with the token for its use from the spec's table (`#f8f5ef` → `var(--ground)`, `#1e2933` → `var(--ink)`, `#475569` → `var(--ink-muted)` for header, footer and source lines and `var(--correction)` for the corrections section's top rule, `#155e75` → `var(--brand)` for links, `#b45309` → `var(--brand)` on the focus ring and `var(--correction)` on the correction aside, the talker's `border-block` → `2px solid var(--brand)`). Drop `color-scheme: light` from `:root` (the prelude declares it). Give the snapshot's cells a `1px solid var(--rule)` bottom border and add `.nameplate { background: var(--brand); color: var(--on-brand); }`, so every token is used before Task 4 adds the markup. Add at the top:

```css
@font-face {
  font-family: "Jost";
  font-weight: 100 900;
  font-display: swap;
  src: url("/fonts/jost.woff2") format("woff2");
}

@font-face {
  font-family: "Newsreader";
  font-weight: 200 800;
  font-display: swap;
  src: url("/fonts/newsreader.woff2") format("woff2");
}

@font-face {
  font-family: "Fira Code";
  font-weight: 300 700;
  font-display: swap;
  src: url("/fonts/fira-code.woff2") format("woff2");
}
```

The file must contain no `#` character after this step.

- [ ] **Step 2: Write the failing tests in `look.rs`'s test module**

```rust
fn source() -> &'static str { std::str::from_utf8(doctrine::STYLESHEET).unwrap() }

#[test]
fn the_shipped_look_compiles_to_one_stylesheet_and_three_fonts() {
    let look = look();
    assert!(look.stylesheet.starts_with("site-") && look.stylesheet.ends_with(".css"));
    assert!(look.body_face.starts_with("fonts/newsreader-") && look.body_face.ends_with(".woff2"));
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
    let urls: Vec<&str> = css.match_indices("url(\"/fonts/").map(|(i, _)| {
        let rest = &css[i + "url(\"/".len()..];
        &rest[..rest.find('"').unwrap()]
    }).collect();
    assert_eq!(urls.len(), 3);
    for url in urls { assert!(look.files.contains_key(url), "{url}"); }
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
    let error = Look::compile(palette(), "a { color: var(--sky); }", &doctrine::FONTS).unwrap_err();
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
        assert!(source().contains(&format!("var(--{name})")), "{name} is unused");
    }
}

#[test]
fn carry_page_points_a_page_at_the_current_look() {
    let page = r#"<html><head><title>x</title><link rel="preload" href="/fonts/old-1.woff2" as="font" type="font/woff2" crossorigin><link rel="stylesheet" href="/site-old.css"></head><body></body></html>"#;
    let carried = String::from_utf8(carry_page(page.as_bytes())).unwrap();
    let expected = format!("<html><head><title>x</title>{}</head><body></body></html>", head_links().into_string());
    assert_eq!(carried, expected);
    assert_eq!(carry_page(carried.as_bytes()), carried.as_bytes());
}

#[test]
fn a_page_without_a_stylesheet_link_is_carried_unchanged() {
    assert_eq!(carry_page(b"<html><head></head></html>"), b"<html><head></head></html>");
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
    )).unwrap();
    let look = Look::compile(&palette, "a{color:var(--ink)}@font-face{src:url(\"/fonts/newsreader.woff2\")}", &[("newsreader", b"abc")]).unwrap();
    assert_eq!(look.body_face, "fonts/newsreader-ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad.woff2");
    assert_eq!(look.stylesheet, "site-9c8fe2d8cd5a4dd3469d2d6da689f3233e06ff28d53958e2588317069a76aff5.css");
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
    let expected = format!("<head><link rel=\"icon\" href=\"/icon.svg\">{}</head><body>Édition</body>", head_links().into_string());
    assert_eq!(carry_page(page.as_bytes()), expected.as_bytes());
}

#[test]
fn head_links_preloads_the_body_font_before_the_stylesheet() {
    assert_eq!(head_links().into_string(), format!(
        "<link rel=\"preload\" href=\"/{}\" as=\"font\" type=\"font/woff2\" crossorigin><link rel=\"stylesheet\" href=\"/{}\">",
        look().body_face, look().stylesheet
    ));
}
```

Compiling checks, in order, for an unknown palette token, then a font the stylesheet names that is not shipped, then a shipped font the stylesheet never names.

- [ ] **Step 3: Run them to verify they fail**

Run: `cargo test -p gazette --lib look::tests`
Expected: FAIL to compile, `Look`, `look`, `head_links`, `carry_page`, `is_look_file` not found.

- [ ] **Step 4: Implement `Look`, `Look::compile`, `look`, `head_links`, `is_look_file` and `carry_page` in `look.rs`**

To find `var(--x)` names in the source, scan for `var(--` and take up to the next `)`. In `head_links`, maud writes the bare attribute as `crossorigin`.

- [ ] **Step 5: Run the tests**

Run: `cargo test -p gazette --lib look::tests`
Expected: PASS.

The renderer still serves `site.css` as it stands, whose colours and fonts only the compiled look defines, so this task's work is committed with Task 4's.

---

### Task 4: The renderer wears the look

**Files:**
- Modify: `crates/gazette/src/render/mod.rs` (`stylesheet_name`, `render`'s head and headers, the `files.insert` of the stylesheet, tests at the bottom)
- Modify: `crates/gazette/src/render/edition.rs` (`render_edition`'s headers and stylesheet insert, `page_head`, `correct_edition_page`, tests)

**Interfaces:**
- Consumes: `look::look()`, `look::head_links()`, `look::carry_page()` from Task 3.
- Produces: `pub(crate) fn head(title: &str) -> Markup` in `render/mod.rs`: charset and viewport metas, `title`, then `(look::head_links())`. `stylesheet_name()` keeps its signature and returns `look().stylesheet.clone()`.
- Produces the header markup every later test relies on:
  - story page: `<header><a class="nameplate" href="/">Gazette</a><p class="dateline">https://g.invalid</p></header>` (the dateline is `base_url`)
  - sources page, archive page: `<header><a class="nameplate" href="/">Gazette</a></header>`
  - front page: `<header><a class="nameplate" href="/">Gazette</a><p class="dateline"><time datetime="2026-10-15">Thursday, October 15, 2026</time></p></header>`
  - dated page: `<header><a class="nameplate" href="/">Gazette</a><p class="edition">This is the paper of <time datetime="2026-10-15">Thursday, October 15, 2026</time>. <a href="/">Read today’s paper</a></p></header>`

- [ ] **Step 1: Update the header assertions to the markup above**

In `render/mod.rs` tests: the story page assertion, which expects `…<p><a href="/">Gazette</a> · https://g.invalid</p>…`, and the sources page assertion. In `edition.rs` tests: the front and dated assertions in `the_front_page_carries_lead_talker_briefs_and_snapshot_in_order` and the archive assertion in `the_editions_list_has_its_own_title_and_leads_home`. In the same front-page test, replace the `crate::render::stylesheet_name()` entry of `expected` with every key of `crate::look::look().files`. In `render/mod.rs`, the test that asserts `rendered.files.keys()` equals a four-entry list gets the same change: the pixel, every look file and the two pages, sorted.

- [ ] **Step 2: Add the failing tests**

In `render/mod.rs` tests, on the story page rendered by the existing fixture:

```rust
#[test]
fn every_page_preloads_the_body_face_then_links_the_stylesheet() {
    let (_dir, store) = newsroom();
    let rendered = render(&store, &article(BODY), &story(), "https://g.invalid", None, None).unwrap();
    let html = page(&rendered);
    let sources = String::from_utf8(rendered.files[&rendered.sources_page].clone()).unwrap();
    let links = crate::look::head_links().into_string();
    assert!(html.contains(&format!("</title>{links}</head>")), "{html}");
    assert!(sources.contains(&links));
    for path in crate::look::look().files.keys() {
        assert!(rendered.files.contains_key(path), "{path}");
    }
}
```

In `edition.rs` tests, `a_corrected_lead_replaces_its_block_and_keeps_the_rest_of_the_page` already checks the corrected page; add to it: the corrected page contains `crate::look::head_links().into_string()` exactly once and no `rel="preload"` tag besides it.

- [ ] **Step 3: Run the render tests to verify they fail**

Run: `cargo test -p gazette --lib render`
Expected: FAIL on the header and head assertions.

- [ ] **Step 4: Implement**

In `render/mod.rs`: `head(title)`; `render` uses it, writes the nameplate header and `files.extend(look::look().files.clone())` instead of inserting `doctrine::STYLESHEET`; `stylesheet_name` delegates. In `edition.rs`: delete `page_head`, use `super::head`; write the four headers; `files.extend(look::look().files.clone())`; in `correct_edition_page`, delete the inline stylesheet-link rewrite and return `Ok(look::carry_page(corrected.as_bytes()))`.

- [ ] **Step 5: Run the whole suite**

Run: `cargo test -p gazette`
Expected: PASS.

- [ ] **Step 6: Commit**

```bash
git add gazette/site.css crates/gazette/src/look.rs crates/gazette/src/render
git commit -m "Compile the look from the palette and link it from every page under the nameplate"
```

---

### Task 5: A release wears one look

**Files:**
- Modify: `crates/gazette/src/publish/release.rs:347-360` (`carried_files`)
- Modify: `crates/gazette/tests/delivery_lib.rs:128-149` (replace the test there)

**Interfaces:**
- Consumes: `look::is_look_file`, `look::carry_page`, `look::look`, `look::head_links` from Task 3.
- Produces: `carried_files` keeps its signature; it leaves out every path for which `is_look_file` is true and passes every path ending `.html` through `carry_page`.

- [ ] **Step 1: Replace `a_new_page_that_would_overwrite_a_different_preserved_file_is_refused` with the failing test**

The conflict it covered is now covered by `a_new_story_page_that_would_overwrite_a_carried_page_is_refused`; the stylesheet is no longer a carried file.

```rust
#[test]
fn a_release_carries_every_page_on_the_current_look_and_retires_the_previous_one() {
    let desk = desk();
    let store = desk.newsroom.store();
    let mut first = edition_built(store, &edition_for(store, "2026-10-14", "one", None, &[]), None);
    let links = gazette::look::head_links().into_string();
    let old = r#"<link rel="preload" href="/fonts/old-0.woff2" as="font" type="font/woff2" crossorigin><link rel="stylesheet" href="/site-0.css">"#;
    first.files.insert("site-0.css".into(), b"an earlier look".to_vec());
    first.files.insert("fonts/old-0.woff2".into(), b"wOF2".to_vec());
    let page = "stories/2026-10-14-one/index.html";
    let aged = String::from_utf8(first.files[page].clone()).unwrap().replace(&links, old);
    assert!(aged.contains("/site-0.css"));
    first.files.insert(page.into(), aged.into_bytes());
    let second = edition_built(store, &edition_for(store, "2026-10-15", "two", None, &[]), Some(&first));
    assert!(!second.files.contains_key("site-0.css"));
    assert!(!second.files.contains_key("fonts/old-0.woff2"));
    for path in gazette::look::look().files.keys() {
        assert!(second.files.contains_key(path), "{path}");
    }
    for (path, bytes) in &second.files {
        if path.ends_with(".html") {
            let html = String::from_utf8(bytes.clone()).unwrap();
            assert_eq!(html.matches(&links).count(), 1, "{path}");
            assert!(!html.contains("site-0.css"), "{path}");
        }
    }
    let manifest: serde_json::Value = serde_json::from_slice(&second.files["release.json"]).unwrap();
    assert!(manifest["files"].get("site-0.css").is_none());
}
```

- [ ] **Step 2: Run it to verify it fails**

Run: `cargo test -p gazette --test delivery_lib a_release_carries_every_page`
Expected: FAIL, `site-0.css` is still carried.

- [ ] **Step 3: Implement `carried_files` as the Interfaces block says**

- [ ] **Step 4: Run the suite**

Run: `cargo test -p gazette`
Expected: PASS, including `a_later_edition_carries_earlier_pages_and_lists_editions_newest_first` (carrying a page already on the current look leaves its bytes equal) and `an_edition_release_is_deterministic`.

- [ ] **Step 5: Commit**

```bash
git add crates/gazette/src/publish/release.rs crates/gazette/tests/delivery_lib.rs
git commit -m "Carry every earlier page forward on the current stylesheet and fonts"
```

---

### Task 6: The drift check

**Files:**
- Create: `crates/gazette/tests/palette.rs`
- Modify: `AGENTS.md:44-45`

**Interfaces:**
- Consumes: `gazette::look::palette()`, `gazette::http::{client, get}` (a `Fetched` with `status: u16` and `body: Vec<u8>`).
- Produces, inside the test file only (nothing ships in the binary):
  - `struct Scopes { light: BTreeMap<String, String>, dark: BTreeMap<String, String> }`
  - `fn declarations(css: &str) -> Scopes` — every `--name: value;` in a `:root { … }` block goes to `light` and every one in a `:root[data-theme="dark"] { … }` block to `dark`, later declarations replacing earlier; values trimmed and lowercased.
  - `fn resolve(scopes: &Scopes, name: &str, dark: bool) -> Result<String, String>` — follows `var(--x)` and `var(--x, fallback)` to the named property, looking in `dark` then `light` when `dark` is true; `Err` names the first property that is not declared.
  - `fn explorer_css(source: &str) -> Result<String, String>` — fetches an `http://` or `https://` source with `gazette::http`, refusing a status other than 200; reads any other source as a path, a relative one from the repository root, and names the path when it cannot.

- [ ] **Step 1: Write the tests**

```rust
const FIXTURE: &str = r#"
:root { --color-surface-base: var(--color-light-50); --color-text-on-brand: #F8FBFA ; --color-text-brand: var(--color-missing, #000); }
:root[data-theme="dark"] { --color-surface-base: var(--color-dark-0); --color-text-on-brand: #101816; }
:root { --color-light-50: #f0f3f2; --color-dark-0: #040907; }
"#;

#[test]
fn a_semantic_token_resolves_through_its_chain_in_each_theme() {
    let scopes = declarations(FIXTURE);
    assert_eq!(resolve(&scopes, "--color-surface-base", false).unwrap(), "#f0f3f2");
    assert_eq!(resolve(&scopes, "--color-surface-base", true).unwrap(), "#040907");
}

#[test]
fn values_compare_lowercased_and_trimmed() {
    let scopes = declarations(FIXTURE);
    assert_eq!(resolve(&scopes, "--color-text-on-brand", false).unwrap(), "#f8fbfa");
    assert_eq!(resolve(&scopes, "--color-text-on-brand", true).unwrap(), "#101816");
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
    assert!(resolve(&scopes, "--color-surface-base", false).unwrap_err().contains("--color-surface-base"));
}

#[test]
fn the_palette_matches_the_explorer() {
    let Ok(source) = std::env::var("GAZETTE_COLORS") else {
        eprintln!("set GAZETTE_COLORS to the explorer's colors.css, a URL or a path, to run the palette check");
        return;
    };
    let scopes = declarations(&explorer_css(&source).unwrap());
    let mut moved = Vec::new();
    for (name, token) in &gazette::look::palette().tokens {
        let property = format!("--color-{}", token.weforge);
        for (theme, ours, dark) in [("light", &token.light, false), ("dark", &token.dark, true)] {
            match resolve(&scopes, &property, dark) {
                Ok(theirs) if theirs == *ours => {}
                Ok(theirs) => moved.push(format!("{name} ({property}, {theme}): Gazette {ours}, explorer {theirs}")),
                Err(error) => moved.push(format!("{name} ({property}, {theme}): {error}")),
            }
        }
    }
    assert!(moved.is_empty(), "the palette has moved:\n{}", moved.join("\n"));
}
```

- [ ] **Step 2: Run them to verify they fail**

Run: `cargo test -p gazette --test palette`
Expected: FAIL to compile.

- [ ] **Step 3: Implement `Scopes`, `declarations`, `resolve` and `explorer_css` in the test file**

Blocks: scan for `:root` and `:root[data-theme="dark"]` selectors followed by `{`, take text to the matching `}` (the explorer's blocks do not nest), and split declarations on `;`.

- [ ] **Step 4: Run the unit tests, then the live check both ways**

Run: `cargo test -p gazette --test palette`
Expected: PASS, with the gated test printing its hint.
Run: `GAZETTE_COLORS=https://weforge.build/colors.css cargo test -p gazette --test palette the_palette_matches`
Expected: PASS.
Run, with `colors.css` downloaded into a scratch directory outside the repository: `curl -sS -o colors.css https://weforge.build/colors.css && sed -i 's/--color-brand-bg: #016e5b/--color-brand-bg: #006e5c/' colors.css`, then from the repository root `GAZETTE_COLORS=<that directory>/colors.css cargo test -p gazette --test palette the_palette_matches`
Expected: FAIL with a message naming `brand (--color-surface-brand-primary, light): Gazette #016e5b, explorer #006e5c`. (If the explorer's file no longer carries that declaration, edit whichever primitive the brand token resolves to.)

- [ ] **Step 5: Add the check to `AGENTS.md` after the `cargo fmt --check` sentence**

"Before a patch merges, run the palette check against the live explorer: `GAZETTE_COLORS=https://weforge.build/colors.css cargo test -p gazette --test palette`. It reports each Gazette colour that no longer matches its WeForge token."

- [ ] **Step 6: Commit**

```bash
git add crates/gazette/tests/palette.rs AGENTS.md
git commit -m "Check the palette against the explorer's current colours before a merge"
```

---

### Task 7: The type on the page

**Files:**
- Modify: `gazette/site.css`
- Modify: `crates/gazette/src/look.rs` (one test)
- Modify: `crates/gazette/src/render/edition.rs` (one preview test in the test module)
- Modify: `README.md` (the render output and the Development section), `docs/operations.md:15-16`

**Interfaces:**
- Consumes: `look()` from Task 3; the edition test `fixture()` in `edition.rs`.

- [ ] **Step 1: Write the preview test in `edition.rs`'s test module**

It writes the fixture edition's pages, the look and the evidence files to the directory `GAZETTE_PREVIEW` names (a relative one from the repository root), with root-relative links made relative so the pages open from disk. The stylesheet's font URLs are made relative and nothing else in it changes, since its selectors match `href="/"`.

```rust
#[test]
fn write_a_preview_when_asked() {
    let Ok(dir) = std::env::var("GAZETTE_PREVIEW") else {
        eprintln!("set GAZETTE_PREVIEW to a directory to write the fixture edition there for viewing");
        return;
    };
    let (_store_dir, store, edition, articles) = fixture();
    let rendered = render_edition(&store, &edition, &articles, &BTreeMap::new(), "https://gazette.example.invalid", &[]).unwrap();
    // Cargo runs tests from the package directory; a relative directory
    // is taken from the repository root.
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").join(dir);
    let dir = dir.as_path();
    let relative = |text: &str| text.replace("href=\"/", "href=\"").replace("src=\"/", "src=\"");
    std::fs::create_dir_all(dir.join("fonts")).unwrap();
    for (path, bytes) in &crate::look::look().files {
        if path.ends_with(".css") {
            std::fs::write(dir.join(path), std::str::from_utf8(bytes).unwrap().replace("url(\"/", "url(\"")).unwrap();
        } else {
            std::fs::write(dir.join(path), bytes).unwrap();
        }
    }
    for (path, bytes) in rendered.files.iter().filter(|(path, _)| path.starts_with("evidence/")) {
        std::fs::create_dir_all(dir.join(path).parent().unwrap()).unwrap();
        std::fs::write(dir.join(path), bytes).unwrap();
    }
    for (name, path) in [("front", "index.html"), ("dated", "editions/2026-10-15/index.html"), ("story", "stories/2026-10-15-client-arrives/index.html"), ("sources", "stories/2026-10-15-client-arrives/sources/index.html"), ("editions", "editions/index.html")] {
        let page = relative(std::str::from_utf8(&rendered.files[path]).unwrap());
        std::fs::write(dir.join(format!("{name}.html")), page).unwrap();
    }
}
```

- [ ] **Step 2: Write the stylesheet's typography**

Keep the token and `@font-face` rules from Task 3 and the measure, line height and padding. Set, per the spec's tables:

- `:root`: `font-family: "Newsreader", Georgia, "Times New Roman", serif`, `color: var(--ink)`, `background: var(--ground)`.
- `h1, h2, h3, .nameplate, aside.correction h2`: `font-family: "Jost", Futura, "Avenir Next", "Century Gothic", sans-serif`, bold, tight leading (`line-height` near 1.05 for the lead h1). A headline's link takes the headline's ink; green is for links in text.
- `.nameplate`: `display: inline-block`, `background: var(--brand)`, `color: var(--on-brand)`, uppercase or not as the implementer judges on the page, no underline, padding that reads as a solid block. Pages carried from earlier releases keep their header markup, `<header><p><a href="/">Gazette</a> …</p>…</header>`, and the release step only re-points their links; the nameplate and dateline rules also select `header > p:first-child > a[href="/"]:first-child` and `header > p:first-child`, so those pages wear the same nameplate.
- `header`: `display: flex; flex-wrap: wrap; align-items: baseline; gap: 0.5rem 1rem; color: var(--ink-muted)`; `p.edition { flex-basis: 100%; margin: 0 }` so the "paper of" line sits under the nameplate; `p.dateline { margin: 0 }`.
- `.dateline, .byline, .source-line, .citations li, .snapshot table, p.edition time`: `font-family: "Fira Code", ui-monospace, Menlo, Consolas, monospace; font-variant-numeric: tabular-nums`, at a size a step below the text.
- `.standfirst`: Newsreader at a large fixed optical size (`font-variation-settings: "opsz" 36`; the face's largest size breaks up at this weight), `font-size` about 1.35rem and `font-weight: 300`.
- `a { color: var(--brand) }`; `a:focus-visible { outline: 3px solid var(--brand) }`.
- `article.talker { border-block: 2px solid var(--brand) }`.
- `.snapshot th, .snapshot td { border-bottom: 1px solid var(--rule) }`; `.comparison table` rules in `var(--rule)`.
- `section.corrections { border-top: 3px solid var(--correction) }`; `aside.correction { border-inline-start: 3px solid var(--correction) }`.
- `footer { color: var(--ink-muted) }`.
- Keep the `@media (max-width: 32rem)` block and its padding; add there whatever the nameplate and lead need at phone width.

Exact sizes, weights, leading and spacing are the implementer's, tuned in Step 3.

- [ ] **Step 3: Look at the page in both themes and at phone width, and tune**

Run, with an empty directory outside the repository: `GAZETTE_PREVIEW=<that directory> cargo test -p gazette --lib write_a_preview`
Expected: `front.html`, `dated.html`, `story.html`, `sources.html`, `editions.html`, the stylesheet, `fonts/` and `evidence/` in the directory.
Open each page in a browser, once with the light colour scheme and once with the dark one (the browser's colour-scheme emulation shows the theme exactly as it ships). Check: the nameplate is a solid green block with light letters in Jost; the lead headline is Jost at full size; the talker sits between two green rules; text is Newsreader; the dateline, byline, source lines and snapshot table are Fira Code with aligned figures; corrections are amber; nothing else is green; the dark pages read as well as the light. Narrow the window to about 400px, or emulate a phone. Edit `site.css` and rerun until the page reads right. The compiled stylesheet's hash changes with each edit; `cargo test` asserts nothing about its value.

- [ ] **Step 4: Add the three-face test in `look.rs`**

```rust
#[test]
fn the_three_faces_are_declared_once_each_and_swap_in() {
    let faces: Vec<&str> = source().split("@font-face").skip(1).collect();
    assert_eq!(faces.len(), 3);
    for (face, family) in faces.iter().zip(["\"Jost\"", "\"Newsreader\"", "\"Fira Code\""]) {
        let block = &face[..face.find('}').unwrap()];
        assert!(block.contains(family) && block.contains("font-display: swap"), "{block}");
    }
    for level in ["font-family: \"Jost\"", "font-family: \"Newsreader\"", "font-family: \"Fira Code\""] {
        assert!(source().matches(level).count() >= 2, "{level} is declared but never used");
    }
}
```

Run: `cargo test -p gazette --lib look::tests`
Expected: PASS.

- [ ] **Step 5: Update the documentation**

`README.md`: "The output contains `stories/story-id/index.html`, its `sources/index.html`, the stylesheet, its fonts and any figures." Its Development section says where the look lives, how the stylesheet names colours and faces, how to rebuild the faces, the preview command and the palette check. `docs/operations.md`: "…harness bindings, stylesheet and fonts."

- [ ] **Step 6: Run the full checks from the repository root**

Run: `cargo test && cargo clippy --all-targets -- -D warnings && cargo fmt --check && GAZETTE_COLORS=https://weforge.build/colors.css cargo test -p gazette --test palette`
Expected: all PASS.

- [ ] **Step 7: Commit**

```bash
git add gazette/site.css crates/gazette/src/look.rs crates/gazette/src/render/edition.rs README.md docs/operations.md
git commit -m "Set the page in Jost, Newsreader and Fira Code under a green-block nameplate"
```

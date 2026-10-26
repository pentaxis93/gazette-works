//! `gazette render` renders one article into a preview directory.

use gazette::handover::SourceDescriptor;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const GAZETTE: &str = env!("CARGO_BIN_EXE_gazette");

fn pixel() -> Vec<u8> {
    let mut out = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut out, 1, 1);
        encoder.set_color(png::ColorType::Grayscale);
        let mut writer = encoder.write_header().unwrap();
        writer.write_image_data(&[128]).unwrap();
    }
    out
}

fn newsroom(root: &Path) -> PathBuf {
    let newsroom = root.join("newsroom");
    fs::create_dir_all(newsroom.join("evidence/held")).unwrap();
    fs::create_dir_all(newsroom.join("evidence/sources")).unwrap();
    fs::create_dir_all(newsroom.join("evidence/assets")).unwrap();
    fs::write(newsroom.join("evidence/held/one"), "captured\n").unwrap();
    fs::write(newsroom.join("evidence/assets/pixel.png"), pixel()).unwrap();
    let descriptor = SourceDescriptor {
        public_url: "https://example.org/source".into(),
        captured_at: "2026-09-27T00:00:00Z".into(),
        description: "The source".into(),
        file: "evidence/held/one".into(),
        pointer: None,
        revision: None,
    };
    fs::write(
        newsroom.join("evidence/sources/one.json"),
        gazette::json::to_bytes(&descriptor),
    )
    .unwrap();
    newsroom
}

fn article(root: &Path, title: &str) -> PathBuf {
    let path = root.join("article.json");
    let value = serde_json::json!({
        "title": title,
        "standfirst": "A standfirst.",
        "body": [
            {"type": "paragraph", "text": "A paragraph.", "citations": ["evidence/sources/one.json"]},
            {"type": "figure", "asset": "evidence/assets/pixel.png", "alt": "A pixel", "caption": "One pixel."}
        ],
        "disclosure": "Disclosed."
    });
    fs::write(&path, value.to_string()).unwrap();
    path
}

fn render(newsroom: &Path, article: &Path, story: &str, output: &Path) -> Output {
    Command::new(GAZETTE)
        .arg("render")
        .arg("--newsroom")
        .arg(newsroom)
        .arg("--article")
        .arg(article)
        .args(["--story", story, "--output"])
        .arg(output)
        .args(["--base-url", "https://gazette.example.invalid"])
        .output()
        .unwrap()
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

#[test]
fn render_writes_a_preview_and_prints_its_file_hashes() {
    let dir = tempfile::tempdir().unwrap();
    let newsroom = newsroom(dir.path());
    let output = dir.path().join("preview");
    let result = render(
        &newsroom,
        &article(dir.path(), "A <b>bold</b> title"),
        "2026-10-15-client-arrives",
        &output,
    );
    assert!(result.status.success(), "{}", stderr(&result));
    let hashes: serde_json::Value = serde_json::from_slice(&result.stdout).unwrap();
    let page = fs::read(output.join("stories/2026-10-15-client-arrives/index.html")).unwrap();
    assert_eq!(
        hashes["stories/2026-10-15-client-arrives/index.html"],
        gazette::json::sha256_hex(&page)
    );
    assert!(hashes["evidence/assets/pixel.png"].is_string());
    let html = String::from_utf8(page).unwrap();
    assert!(html.contains("A &lt;b&gt;bold&lt;/b&gt; title"));
    assert!(!html.contains(r#"class="source""#));
    assert!(
        !output
            .join("stories/2026-10-15-client-arrives/sources/index.html")
            .exists()
    );
    assert!(
        hashes
            .get("stories/2026-10-15-client-arrives/sources/index.html")
            .is_none()
    );
    assert!(html.contains(r#"<p class="notebook"><a href="/stories/2026-10-15-client-arrives/notebook/">How this story was reported</a></p>"#));
    assert!(output.join("article.json").is_file());
    assert_eq!(
        fs::read_to_string(output.join(".gazette-render")).unwrap(),
        "gazette.render/1\n"
    );
}

#[test]
fn render_replaces_its_own_output_and_refuses_anything_else() {
    let dir = tempfile::tempdir().unwrap();
    let newsroom = newsroom(dir.path());
    let output = dir.path().join("preview");
    assert!(
        render(
            &newsroom,
            &article(dir.path(), "First"),
            "2026-10-15-client-arrives",
            &output
        )
        .status
        .success()
    );
    assert!(
        render(
            &newsroom,
            &article(dir.path(), "Second"),
            "2026-10-15-client-arrives",
            &output
        )
        .status
        .success()
    );
    let html =
        fs::read_to_string(output.join("stories/2026-10-15-client-arrives/index.html")).unwrap();
    assert!(html.contains("Second") && !html.contains("First"));
    let foreign = dir.path().join("foreign");
    fs::create_dir(&foreign).unwrap();
    fs::write(foreign.join("keep.txt"), "mine").unwrap();
    let result = render(
        &newsroom,
        &article(dir.path(), "Third"),
        "2026-10-15-client-arrives",
        &foreign,
    );
    assert_eq!(result.status.code(), Some(2));
    assert!(
        stderr(&result).starts_with("gazette: "),
        "{}",
        stderr(&result)
    );
    assert!(stderr(&result).contains("not Gazette render output"));
    assert_eq!(
        fs::read_to_string(foreign.join("keep.txt")).unwrap(),
        "mine"
    );
}

#[test]
fn render_refuses_an_article_outside_the_one_shape() {
    let dir = tempfile::tempdir().unwrap();
    let newsroom = newsroom(dir.path());
    let path = article(dir.path(), "Title");
    let mut value: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    value["byline"] = "Someone".into();
    fs::write(&path, value.to_string()).unwrap();
    let result = render(
        &newsroom,
        &path,
        "2026-10-15-client-arrives",
        &dir.path().join("preview"),
    );
    assert_eq!(result.status.code(), Some(2));
    assert!(stderr(&result).contains("byline"), "{}", stderr(&result));
}

#[test]
fn render_refuses_a_story_id_outside_the_pattern() {
    let dir = tempfile::tempdir().unwrap();
    let newsroom = newsroom(dir.path());
    let result = render(
        &newsroom,
        &article(dir.path(), "Title"),
        "../escape",
        &dir.path().join("preview"),
    );
    assert_eq!(result.status.code(), Some(2));
    assert!(
        stderr(&result).starts_with("gazette: "),
        "{}",
        stderr(&result)
    );
}

#[test]
fn render_accepts_retained_uncertainty_without_printing_it() {
    let dir = tempfile::tempdir().unwrap();
    let newsroom = newsroom(dir.path());
    let article = article(dir.path(), "Retained story");
    let mut value: serde_json::Value =
        serde_json::from_slice(&fs::read(&article).unwrap()).unwrap();
    value["uncertainty"] = serde_json::json!("A qualification for the correction desk.");
    fs::write(&article, value.to_string()).unwrap();
    let output = dir.path().join("preview");
    let result = render(&newsroom, &article, "2026-10-15-client-arrives", &output);
    assert!(result.status.success(), "{}", stderr(&result));
    let html =
        fs::read_to_string(output.join("stories/2026-10-15-client-arrives/index.html")).unwrap();
    assert!(html.contains("Retained story"));
    assert!(!html.contains("Uncertainty"));
    assert!(!html.contains("A qualification for the correction desk."));
}

#[test]
fn the_not_found_page_wears_the_look_and_leads_home() {
    let html = String::from_utf8(gazette::render::not_found()).unwrap();
    assert!(
        html.contains("<title>Not found — Gazette</title>"),
        "{html}"
    );
    assert!(
        html.contains(&gazette::look::head_links().into_string()),
        "{html}"
    );
    assert!(
        html.contains(r#"<header><a class="nameplate" href="/">Gazette</a></header>"#),
        "{html}"
    );
    assert!(
        html.contains("<p>Gazette has no page at this address.</p>"),
        "{html}"
    );
    assert!(html.contains(r#"<a href="/">Today's paper</a>"#), "{html}");
    assert!(
        html.contains(r#"<a href="/editions/">Editions</a>"#),
        "{html}"
    );
    assert_eq!(
        html.matches(gazette::doctrine::DISCLOSURE).count(),
        1,
        "{html}"
    );
    assert!(
        html.contains(&format!(
            "<footer><p class=\"disclosure\">{}</p><p>Published by Gazette.</p></footer>",
            gazette::doctrine::DISCLOSURE
        )),
        "{html}"
    );
}

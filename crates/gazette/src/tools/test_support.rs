//! A newsroom, an invocation directory and a tool context for the tools' tests.

use super::{ShiftKind, ToolContext};
use crate::budget::Material;
use crate::handover::SourceDescriptor;
use crate::json;
use std::fs;
use std::path::Path;

/// A temporary newsroom with an empty `evidence/`, an invocation directory
/// `invocation/` with its `output/`, and a context for `shift` offering every
/// tool, so tests of one handler can call it directly.
pub(crate) fn context(shift: ShiftKind) -> (tempfile::TempDir, ToolContext) {
    let dir = tempfile::tempdir().unwrap();
    let newsroom = dir.path().join("newsroom");
    fs::create_dir_all(newsroom.join("evidence")).unwrap();
    let output = dir.path().join("invocation/output");
    fs::create_dir_all(&output).unwrap();
    let tools = match shift {
        ShiftKind::Observe => vec!["record_source", "file_budget"],
        ShiftKind::Report => vec!["record_source"],
        ShiftKind::Write | ShiftKind::Correct => vec!["file_article"],
        ShiftKind::WriteBriefs => vec!["file_brief"],
        ShiftKind::Finish => vec!["revise_article", "make_up", "return_work"],
        ShiftKind::CopyDesk => vec!["file_marks"],
    };
    let context = ToolContext {
        shift,
        tools: tools.into_iter().map(String::from).collect(),
        newsroom,
        output,
        base_url: "https://gazette.example.org".into(),
        hosts: vec!["gazette.example.org".into()],
        material: Material::Live,
        date: "2026-10-16".parse().unwrap(),
        story: None,
        long_view: None,
        stories: Vec::new(),
        briefs: Vec::new(),
        assignments: Vec::new(),
        edition: None,
        published: Vec::new(),
    };
    (dir, context)
}

/// Holds one source in the newsroom's evidence and returns the citation path.
pub(crate) fn hold_source(newsroom: &Path) -> String {
    let bytes = b"retained public source\n";
    let digest = json::sha256_hex(bytes);
    let file = format!("evidence/held/{digest}");
    fs::create_dir_all(newsroom.join("evidence/held")).unwrap();
    fs::create_dir_all(newsroom.join("evidence/sources")).unwrap();
    fs::write(newsroom.join(&file), bytes).unwrap();
    let descriptor = json::to_bytes(&SourceDescriptor {
        public_url: "https://source.invalid/item".into(),
        captured_at: "2026-10-16T00:00:00Z".into(),
        description: "retained public source".into(),
        file,
        pointer: None,
        revision: None,
    });
    let reference = format!("evidence/sources/{}.json", json::sha256_hex(&descriptor));
    fs::write(newsroom.join(&reference), descriptor).unwrap();
    reference
}

//! The few machine-readable hand-overs: prose files, source descriptors,
//! decisions and learning. Each type refuses unknown fields, so parsing and
//! checking are one step.

use crate::ids::{Slug, StoryId};
use crate::json;
use crate::roles::{Role, Round};
use crate::store::Ref;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Makeup {
    pub lead: Slug,
    pub talker: Option<Slug>,
    pub stories: Vec<Slug>,
    pub briefs: Vec<Slug>,
    pub held: Vec<Slug>,
}

impl Makeup {
    pub fn parse(bytes: &[u8], stories: &[Slug], briefs: &[Slug]) -> Result<Makeup, String> {
        let makeup: Self = json::parse(bytes, "makeup.json")?;
        let mut placed = BTreeSet::new();
        let mut place = |slug: &Slug, eligible: bool| {
            if !eligible {
                return Err(format!(
                    "makeup.json names \"{slug}\", which is not a story of the day"
                ));
            }
            if !placed.insert(slug.clone()) {
                return Err(format!("makeup.json places \"{slug}\" twice"));
            }
            Ok(())
        };
        for (slugs, eligible) in [
            (std::slice::from_ref(&makeup.lead), stories),
            (makeup.talker.as_slice(), stories),
            (makeup.stories.as_slice(), stories),
            (makeup.briefs.as_slice(), briefs),
        ] {
            for slug in slugs {
                place(slug, eligible.contains(slug))?;
            }
        }
        for slug in &makeup.held {
            place(slug, stories.contains(slug) || briefs.contains(slug))?;
        }
        for slug in stories.iter().chain(briefs) {
            if !placed.contains(slug) {
                return Err(format!("makeup.json leaves \"{slug}\" unplaced"));
            }
        }
        Ok(makeup)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Shift {
    Report,
    Write,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Return {
    pub shift: Shift,
    pub story: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Returns {
    pub returns: Vec<Return>,
}

impl Returns {
    pub fn parse(
        bytes: &[u8],
        assignments: &[Slug],
        stories: &[Slug],
        briefs_exist: bool,
    ) -> Result<Returns, String> {
        let returns: Self = json::parse(bytes, "returns.json")?;
        if returns.returns.is_empty() {
            return Err("returns.json must name at least one return".into());
        }
        let mut seen = BTreeSet::new();
        for item in &returns.returns {
            let eligible = if item.story == "briefs" {
                item.shift == Shift::Write && briefs_exist
            } else {
                let slug =
                    Slug::new(&item.story).map_err(|error| format!("returns.json: {error}"))?;
                match item.shift {
                    Shift::Report => assignments.contains(&slug),
                    Shift::Write => stories.contains(&slug),
                }
            };
            let shift = match item.shift {
                Shift::Report => "report",
                Shift::Write => "write",
            };
            if !eligible {
                return Err(format!(
                    "returns.json names {:?}, which is not available for a {shift} return",
                    item.story
                ));
            }
            if !seen.insert((item.shift, &item.story)) {
                return Err(format!(
                    "returns.json returns {shift} on {:?} twice",
                    item.story
                ));
            }
        }
        Ok(returns)
    }
}

/// A regular, nonblank UTF-8 file.
pub fn prose(path: &Path, label: &str) -> Result<String, String> {
    let meta = fs::symlink_metadata(path).map_err(|_| format!("{label} is missing"))?;
    if !meta.is_file() {
        return Err(format!("{label} is not a regular file"));
    }
    let bytes = fs::read(path).map_err(|error| format!("{label} cannot be read: {error}"))?;
    let text = String::from_utf8(bytes).map_err(|_| format!("{label} is not UTF-8"))?;
    if text.trim().is_empty() {
        return Err(format!("{label} is empty"));
    }
    Ok(text)
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SourceDescriptor {
    pub public_url: String,
    pub captured_at: String,
    pub description: String,
    pub file: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub revision: Option<String>,
}

impl SourceDescriptor {
    pub fn parse(bytes: &[u8]) -> Result<Self, String> {
        let descriptor: Self = json::parse(bytes, "the source descriptor")?;
        descriptor.validate()?;
        Ok(descriptor)
    }

    fn validate(&self) -> Result<(), String> {
        for (name, value) in [
            ("captured_at", &self.captured_at),
            ("description", &self.description),
        ] {
            if value.trim().is_empty() {
                return Err(format!(
                    "the source descriptor's {name} must be nonblank text"
                ));
            }
        }
        let refuse = || {
            format!(
                "the source descriptor's public_url {:?} must be HTTPS with a host and no credentials",
                self.public_url
            )
        };
        if self
            .public_url
            .chars()
            .any(|c| c.is_whitespace() || c.is_control())
        {
            return Err(refuse());
        }
        let url = reqwest::Url::parse(&self.public_url).map_err(|_| refuse())?;
        if url.scheme() != "https"
            || url.host_str().is_none_or(str::is_empty)
            || !url.username().is_empty()
            || url.password().is_some()
        {
            return Err(refuse());
        }
        Ref::new(self.file.as_str()).map_err(|_| {
            format!(
                "the source descriptor's file {:?} must be a relative path without '..'",
                self.file
            )
        })?;
        if self
            .revision
            .as_ref()
            .is_some_and(|revision| revision.trim().is_empty())
        {
            return Err("the source descriptor's revision must be nonblank text".into());
        }
        Ok(())
    }
}

#[derive(Debug, PartialEq, Eq, Deserialize)]
#[serde(tag = "decision", rename_all = "snake_case", deny_unknown_fields)]
pub enum MeetingDecision {
    Assign { pitch: String },
    SendBack {},
    Hold {},
}

impl MeetingDecision {
    pub fn parse(bytes: &[u8], pitches: &[String], round: Round) -> Result<Self, String> {
        let decision: Self = json::parse(bytes, "decision.json")?;
        match &decision {
            MeetingDecision::Assign { pitch } if !pitches.contains(pitch) => Err(format!(
                "decision.json assigns {pitch:?}, which is not one of the pitches: {}",
                pitches.join(", ")
            )),
            MeetingDecision::SendBack {} if round == Round::Second => Err(
                "decision.json sends the pitches back again; the second meeting may only assign or hold"
                    .into(),
            ),
            _ => Ok(decision),
        }
    }
}

#[derive(Debug, PartialEq, Eq, Deserialize)]
#[serde(tag = "decision", rename_all = "snake_case", deny_unknown_fields)]
pub enum FinishDecision {
    Approve {},
    SendBack { target: SendBackTarget },
    Spike {},
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SendBackTarget {
    Reporter,
    Writer,
}

impl FinishDecision {
    pub fn parse(bytes: &[u8], round: Round) -> Result<Self, String> {
        let decision: Self = json::parse(bytes, "decision.json")?;
        if matches!(decision, FinishDecision::SendBack { .. }) && round == Round::Second {
            return Err(
                "decision.json sends the story back again; the second finish may only approve or spike"
                    .into(),
            );
        }
        Ok(decision)
    }
}

#[derive(Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Learning {
    pub craft: BTreeMap<Role, String>,
    #[serde(default)]
    pub skills: BTreeMap<String, String>,
    pub corrections: Vec<CorrectionRequest>,
}

#[derive(Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CorrectionRequest {
    pub story_id: StoryId,
    pub notice: String,
}

impl Learning {
    pub fn parse(bytes: &[u8]) -> Result<Self, String> {
        let learning: Self = json::parse(bytes, "learning.json")?;
        for (role, path) in &learning.craft {
            Ref::new(path.as_str()).map_err(|_| {
                format!(
                    "learning.json's {} craft path {path:?} must be relative without '..'",
                    role.name()
                )
            })?;
        }
        for (name, path) in &learning.skills {
            if !name.starts_with(|c: char| c.is_ascii_lowercase())
                || !name
                    .bytes()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
            {
                return Err(format!(
                    "learning.json's skill name {name:?} must be lowercase letters, digits and hyphens"
                ));
            }
            Ref::new(path.as_str()).map_err(|_| {
                format!("learning.json's {name} skill path {path:?} must be relative without '..'")
            })?;
        }
        for correction in &learning.corrections {
            Ref::new(correction.notice.as_str()).map_err(|_| {
                format!(
                    "learning.json's notice path {:?} must be relative without '..'",
                    correction.notice
                )
            })?;
        }
        Ok(learning)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ids::Slug;

    #[test]
    fn a_makeup_places_every_story_and_brief_once() {
        let stories = ["client-arrives", "registration-delay"].map(|s| Slug::new(s).unwrap());
        let briefs = [Slug::new("cache-rules").unwrap()];
        let example = serde_json::json!({
            "lead": "client-arrives", "talker": "registration-delay",
            "stories": [], "briefs": ["cache-rules"], "held": []
        });
        let parse = |value: &serde_json::Value| {
            Makeup::parse(&serde_json::to_vec(value).unwrap(), &stories, &briefs)
        };
        let makeup = parse(&example).unwrap();
        assert_eq!(makeup.lead, stories[0]);
        assert_eq!(makeup.talker.as_ref(), Some(&stories[1]));
        assert!(makeup.stories.is_empty());
        assert_eq!(makeup.briefs, briefs);
        assert!(makeup.held.is_empty());

        for (field, replacement, error) in [
            (
                "stories",
                serde_json::json!(["client-arrives"]),
                "makeup.json places \"client-arrives\" twice",
            ),
            (
                "talker",
                serde_json::Value::Null,
                "makeup.json leaves \"registration-delay\" unplaced",
            ),
            (
                "lead",
                serde_json::json!("unknown"),
                "makeup.json names \"unknown\", which is not a story of the day",
            ),
            (
                "stories",
                serde_json::json!(["cache-rules"]),
                "makeup.json names \"cache-rules\", which is not a story of the day",
            ),
            (
                "briefs",
                serde_json::json!([]),
                "makeup.json leaves \"cache-rules\" unplaced",
            ),
            (
                "briefs",
                serde_json::json!(["cache-rules", "cache-rules"]),
                "makeup.json places \"cache-rules\" twice",
            ),
            (
                "held",
                serde_json::json!(["client-arrives"]),
                "makeup.json places \"client-arrives\" twice",
            ),
            (
                "held",
                serde_json::json!(["unknown"]),
                "makeup.json names \"unknown\", which is not a story of the day",
            ),
        ] {
            let mut value = example.clone();
            value[field] = replacement;
            assert_eq!(parse(&value).unwrap_err(), error);
        }
        for (field, replacement) in [
            ("extra", serde_json::json!(true)),
            ("lead", serde_json::json!("briefs")),
            ("briefs", serde_json::json!(["registration-delay"])),
        ] {
            let mut value = example.clone();
            value[field] = replacement;
            assert!(parse(&value).is_err(), "{value}");
        }
        let mut held = example.clone();
        held["talker"] = serde_json::Value::Null;
        held["briefs"] = serde_json::json!([]);
        held["held"] = serde_json::json!(["registration-delay", "cache-rules"]);
        assert_eq!(parse(&held).unwrap().held.len(), 2);
        held["held"] = serde_json::json!(["cache-rules"]);
        held["stories"] = serde_json::json!(["registration-delay"]);
        assert_eq!(parse(&held).unwrap().stories, vec![stories[1].clone()]);
    }

    #[test]
    fn returns_name_assignments_stories_or_the_briefs() {
        let assignments = [Slug::new("client-arrives").unwrap()];
        let stories = ["client-arrives", "cache-rules"].map(|s| Slug::new(s).unwrap());
        let parse = |text: &str, briefs_exist| {
            Returns::parse(text.as_bytes(), &assignments, &stories, briefs_exist)
        };
        let returns = parse(
            r#"{"returns":[{"shift":"report","story":"client-arrives"},{"shift":"write","story":"briefs"}]}"#,
            true,
        ).unwrap();
        assert_eq!(
            returns.returns,
            vec![
                Return {
                    shift: Shift::Report,
                    story: "client-arrives".into()
                },
                Return {
                    shift: Shift::Write,
                    story: "briefs".into()
                },
            ]
        );
        assert!(parse(
            r#"{"returns":[{"shift":"report","story":"client-arrives"},{"shift":"write","story":"client-arrives"},{"shift":"write","story":"cache-rules"}]}"#,
            false,
        ).is_ok());
        for (text, briefs_exist) in [
            (r#"{"returns":[]}"#, true),
            (
                r#"{"returns":[{"shift":"report","story":"cache-rules"}]}"#,
                true,
            ),
            (r#"{"returns":[{"shift":"write","story":"unknown"}]}"#, true),
            (r#"{"returns":[{"shift":"write","story":"briefs"}]}"#, false),
            (r#"{"returns":[{"shift":"report","story":"briefs"}]}"#, true),
            (
                r#"{"returns":[{"shift":"report","story":"client-arrives"},{"shift":"report","story":"client-arrives"}]}"#,
                true,
            ),
            (
                r#"{"returns":[{"shift":"check","story":"client-arrives"}]}"#,
                true,
            ),
            (
                r#"{"returns":[{"shift":"write","story":"../client-arrives"}]}"#,
                true,
            ),
        ] {
            assert!(parse(text, briefs_exist).is_err(), "{text}");
        }
    }

    const DESCRIPTOR: &str = r#"{"public_url":"https://example.org/source","captured_at":"2026-10-01T00:00:00Z","description":"Example source","file":"sources/example.txt","revision":"abc123"}"#;

    #[test]
    fn prose_is_a_regular_nonblank_utf8_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("note.md");
        assert!(prose(&path, "note.md").unwrap_err().contains("missing"));
        std::fs::write(&path, " \n").unwrap();
        assert!(prose(&path, "note.md").unwrap_err().contains("empty"));
        std::fs::write(&path, [0xff, 0xfe]).unwrap();
        assert!(prose(&path, "note.md").unwrap_err().contains("UTF-8"));
        std::fs::write(&path, "The page stands.\n").unwrap();
        assert_eq!(prose(&path, "note.md").unwrap(), "The page stands.\n");
        let link = dir.path().join("link.md");
        std::os::unix::fs::symlink(&path, &link).unwrap();
        assert!(
            prose(&link, "link.md")
                .unwrap_err()
                .contains("regular file")
        );
    }

    #[test]
    fn a_source_descriptor_names_an_https_source_and_a_safe_file() {
        let descriptor = SourceDescriptor::parse(DESCRIPTOR.as_bytes()).unwrap();
        assert_eq!(descriptor.revision.as_deref(), Some("abc123"));
        let without = DESCRIPTOR.replace(r#","revision":"abc123""#, "");
        assert_eq!(
            SourceDescriptor::parse(without.as_bytes())
                .unwrap()
                .revision,
            None
        );
        let refusals = [
            ("https://example.org/source", "http://example.org/source"),
            (
                "https://example.org/source",
                "https://user:pw@example.org/source",
            ),
            ("https://example.org/source", "https://["),
            ("https://example.org/source", "https://"),
            ("sources/example.txt", "../example.txt"),
            (r#""abc123""#, r#"" ""#),
            (r#""description":"Example source""#, r#""description":"""#),
            (r#""file""#, r#""extra":1,"file""#),
        ];
        for (from, to) in refusals {
            let text = DESCRIPTOR.replace(from, to);
            assert!(SourceDescriptor::parse(text.as_bytes()).is_err(), "{to}");
        }
    }

    #[test]
    fn a_meeting_assigns_a_known_pitch_sends_back_once_or_holds() {
        let pitches = vec!["pitch-a.md".to_string()];
        let parse = |text: &str, round| MeetingDecision::parse(text.as_bytes(), &pitches, round);
        assert_eq!(
            parse(
                r#"{"decision":"assign","pitch":"pitch-a.md"}"#,
                Round::First
            )
            .unwrap(),
            MeetingDecision::Assign {
                pitch: "pitch-a.md".into()
            }
        );
        assert_eq!(
            parse(r#"{"decision":"send_back"}"#, Round::First).unwrap(),
            MeetingDecision::SendBack {}
        );
        assert_eq!(
            parse(r#"{"decision":"hold"}"#, Round::Second).unwrap(),
            MeetingDecision::Hold {}
        );
        for (text, round) in [
            (r#"{"decision":"assign","pitch":"absent.md"}"#, Round::First),
            (r#"{"decision":"send_back"}"#, Round::Second),
            (r#"{"decision":"hold","note":"x"}"#, Round::First),
            (r#"{"decision":[]}"#, Round::First),
            (r#"{"decision":"approve"}"#, Round::First),
        ] {
            assert!(parse(text, round).is_err(), "{text}");
        }
    }

    #[test]
    fn a_finish_approves_sends_back_once_to_reporter_or_writer_or_spikes() {
        let parse = |text: &str, round| FinishDecision::parse(text.as_bytes(), round);
        assert_eq!(
            parse(r#"{"decision":"approve"}"#, Round::Second).unwrap(),
            FinishDecision::Approve {}
        );
        assert_eq!(
            parse(
                r#"{"decision":"send_back","target":"writer"}"#,
                Round::First
            )
            .unwrap(),
            FinishDecision::SendBack {
                target: SendBackTarget::Writer
            }
        );
        assert_eq!(
            parse(r#"{"decision":"spike"}"#, Round::First).unwrap(),
            FinishDecision::Spike {}
        );
        for (text, round) in [
            (r#"{"decision":"send_back"}"#, Round::First),
            (
                r#"{"decision":"send_back","target":"standards"}"#,
                Round::First,
            ),
            (
                r#"{"decision":"send_back","target":"reporter"}"#,
                Round::Second,
            ),
            (r#"{"decision":"approve","target":"writer"}"#, Round::First),
        ] {
            assert!(parse(text, round).is_err(), "{text}");
        }
    }

    #[test]
    fn learning_names_known_roles_and_safe_paths() {
        let learning = Learning::parse(
            br#"{"craft":{"readers-editor":"craft/re.md"},"corrections":[{"story_id":"2026-10-01","notice":"corrections/n.md"}]}"#,
        )
        .unwrap();
        assert_eq!(learning.craft[&Role::ReadersEditor], "craft/re.md");
        assert!(learning.skills.is_empty());
        assert_eq!(learning.corrections[0].story_id.as_str(), "2026-10-01");
        for text in [
            r#"{"craft":{"boss":"x.md"},"corrections":[]}"#,
            r#"{"craft":{}}"#,
            r#"{"craft":{},"corrections":[],"notes":"x"}"#,
            r#"{"craft":{"writer":"../x.md"},"corrections":[]}"#,
            r#"{"craft":{},"corrections":[{"story_id":[],"notice":null}]}"#,
            r#"{"craft":{},"corrections":[{"story_id":"a","notice":"/n.md"}]}"#,
        ] {
            assert!(Learning::parse(text.as_bytes()).is_err(), "{text}");
        }
    }

    #[test]
    fn learning_accepts_skill_names_and_output_relative_paths() {
        for name in ["interview", "newsrack", "page-1", "a", "a-"] {
            let bytes = serde_json::to_vec(&serde_json::json!({
                "craft": {}, "skills": {name: "skills/example/SKILL.md"}, "corrections": []
            }))
            .unwrap();
            let learning = Learning::parse(&bytes).unwrap();
            assert_eq!(learning.skills[name], "skills/example/SKILL.md");
        }
        for name in [
            "",
            "Bad Name",
            "Interview",
            "inter/view",
            "1page",
            "-page",
            "résumé",
            "a_b",
            "a\nb",
        ] {
            let bytes = serde_json::to_vec(&serde_json::json!({
                "craft": {}, "skills": {name: "skills/example/SKILL.md"}, "corrections": []
            }))
            .unwrap();
            assert_eq!(
                Learning::parse(&bytes).unwrap_err(),
                format!(
                    "learning.json's skill name {name:?} must be lowercase letters, digits and hyphens"
                )
            );
        }
    }
}

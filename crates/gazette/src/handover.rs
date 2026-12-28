//! The few machine-readable hand-overs: prose files, source descriptors, the
//! makeup and the returns. Each type refuses unknown fields, so parsing and
//! checking are one step.

use crate::filing::Problem;
use crate::ids::Slug;
use crate::json;
use crate::store::Ref;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

/// The edition's makeup: the place of every story and brief written today,
/// each named exactly once. A brief placed as the lead, the long view or
/// among the stories gets a story page; a story placed among the briefs runs
/// as a brief.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Makeup {
    /// The top news of the day, which every edition has.
    pub lead: Slug,
    /// The talker, which the long view's place held in makeups filed before
    /// the long view. The works still reads it there; a makeup filed now
    /// leaves it out or null, and `check` refuses one that names it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(skip)]
    pub talker: Option<Slug>,
    /// The piece that steps back from the day, printed under the label "The
    /// long view": its news is what no single day shows. Any of the day's
    /// full stories may take the place. Null or left out only when the long
    /// view is held or leads the edition.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub long_view: Option<Slug>,
    /// The other full stories of the edition, in page order.
    pub stories: Vec<Slug>,
    /// The articles that run as briefs on the front page, with no story page.
    pub briefs: Vec<Slug>,
    /// The articles held back for another day's budget.
    pub held: Vec<Slug>,
    /// The articles whose news now runs inside another story of the edition,
    /// so they are neither published nor held.
    #[serde(default)]
    pub folded: Vec<Slug>,
}

impl Makeup {
    /// Parses a filed `makeup.json`, which places every written article of
    /// the day, story or brief, exactly once in any of its places. A brief
    /// placed as the lead, the long view or among the stories gets a story
    /// page; a story placed among the briefs runs as a brief. A folded
    /// article's news runs inside another story, so it is neither published
    /// nor held.
    pub fn parse(bytes: &[u8], articles: &[Slug]) -> Result<Makeup, String> {
        let makeup: Self = json::parse(bytes, "makeup.json")?;
        match makeup.check(articles).into_iter().next() {
            Some(problem) => Err(problem.text().to_string()),
            None => Ok(makeup),
        }
    }

    /// The stories and briefs the makeup puts on the page: the lead, the
    /// long view (or the talker of a makeup filed before it), the other
    /// stories and the briefs.
    pub fn on_the_page(&self) -> impl Iterator<Item = &Slug> {
        std::iter::once(&self.lead)
            .chain(&self.talker)
            .chain(&self.long_view)
            .chain(&self.stories)
            .chain(&self.briefs)
    }

    /// Every problem with a filed placement: a talker, a slug that is not an
    /// article of the day, a slug placed twice, an article left unplaced.
    pub fn check(&self, articles: &[Slug]) -> Vec<Problem> {
        let mut problems = Vec::new();
        if let Some(talker) = &self.talker {
            problems.push(format!(
                "makeup.json places \"{talker}\" as the talker; the front page has no talker's place, so place it as the long view, among the stories or in brief"
            ));
        }
        let mut placed = BTreeSet::new();
        for slug in self.on_the_page().chain(&self.held).chain(&self.folded) {
            if !articles.contains(slug) {
                problems.push(format!(
                    "makeup.json names \"{slug}\", which is not a story or brief written today"
                ));
            }
            if !placed.insert(slug) {
                problems.push(format!("makeup.json places \"{slug}\" twice"));
            }
        }
        for slug in articles {
            if !placed.contains(slug) {
                problems.push(format!("makeup.json leaves \"{slug}\" unplaced"));
            }
        }
        problems
            .into_iter()
            .map(|text| Problem::Tool {
                tool: "make_up",
                text,
            })
            .collect()
    }

    /// The problem with leaving the long view's place empty, given `piece`,
    /// the story the place belongs to: at a finish the conference's long
    /// view, at the make-up after the closing check the story the earlier
    /// makeup placed there. The place may be empty only when that story is
    /// held or leads, or when there is none.
    pub fn empty_place(&self, piece: Option<&Slug>) -> Option<Problem> {
        let piece = piece?;
        if self.long_view.is_some() || self.held.contains(piece) || &self.lead == piece {
            return None;
        }
        Some(Problem::Tool {
            tool: "make_up",
            text: format!(
                "makeup.json leaves the long view's place empty while \"{piece}\" is neither held nor the lead; place a long view or hold it"
            ),
        })
    }
}

/// The shift a piece of work goes back to.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "lowercase")]
pub enum Shift {
    /// More reporting on an assignment; its writer follows automatically.
    Report,
    /// Another writing pass on a full story, or on every brief together.
    Write,
}

/// One return: a shift and the work it gets back.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Return {
    /// Whether the work goes back to reporting or to writing.
    pub shift: Shift,
    /// The story's name on the day, or the word briefs to return every
    /// brief to writing together.
    pub story: String,
}

/// The work the first finish sends back for a second round, before the
/// edition is made up.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Returns {
    /// Each pair of shift and story once; the returns a new commission
    /// implies are added by the runtime.
    pub returns: Vec<Return>,
}

/// What the first finish can return: the assignments for reporting, the
/// full stories for writing and the briefs, each including the new
/// commissions the finish filed beside `returns.json`.
pub struct Returnable<'a> {
    pub assignments: &'a [Slug],
    pub stories: &'a [Slug],
    pub briefs: &'a [Slug],
}

impl Returns {
    pub fn parse(bytes: &[u8], returnable: &Returnable) -> Result<Returns, String> {
        let returns: Self = json::parse(bytes, "returns.json")?;
        if returns.returns.is_empty() {
            return Err("returns.json must name at least one return".into());
        }
        match returns.check(returnable).into_iter().next() {
            Some(problem) => Err(problem.text().to_string()),
            None => Ok(returns),
        }
    }

    /// Every problem with the returns: one that names work the finish cannot
    /// send back, or a pair of shift and story named twice. An empty list
    /// has no problem here; whether the finish returned anything is judged
    /// with the new commissions.
    pub fn check(&self, returnable: &Returnable) -> Vec<Problem> {
        let mut problems = Vec::new();
        let mut seen = BTreeSet::new();
        for item in &self.returns {
            let story = item.story.as_str();
            let shift = match item.shift {
                Shift::Report => "report",
                Shift::Write => "write",
            };
            problems.extend(check_return(item.shift, story, returnable));
            if !seen.insert((item.shift, story)) {
                problems.push(Problem::Tool {
                    tool: "return_work",
                    text: format!("returns.json returns {shift} on {story:?} twice"),
                });
            }
        }
        problems
    }
}

/// Whether one return names work the first finish can send back.
fn check_return(shift: Shift, story: &str, returnable: &Returnable) -> Vec<Problem> {
    let problem = |text: String| {
        vec![Problem::Tool {
            tool: "return_work",
            text,
        }]
    };
    let briefs = r#"{"shift":"write","story":"briefs"}"#;
    if story == "briefs" {
        return match shift {
            Shift::Write if returnable.briefs.is_empty() => {
                problem("returns.json returns the briefs, but the day has no briefs".into())
            }
            Shift::Write => Vec::new(),
            Shift::Report => problem(format!(
                "returns.json sends the briefs to report; the briefs return to writing as {briefs}"
            )),
        };
    }
    let slug = match Slug::new(story) {
        Ok(slug) => slug,
        Err(error) => return problem(format!("returns.json: {error}")),
    };
    if returnable.briefs.contains(&slug) {
        return problem(format!(
            "returns.json names the brief \"{slug}\"; the briefs return to writing together as {briefs}"
        ));
    }
    if !returnable.stories.contains(&slug) && !returnable.assignments.contains(&slug) {
        return problem(format!(
            "returns.json names \"{slug}\", which is not a story of the day"
        ));
    }
    match shift {
        Shift::Report if !returnable.assignments.contains(&slug) => problem(format!(
            "returns.json sends \"{slug}\" to report, but it is a budget story; only an assignment returns to reporting"
        )),
        Shift::Write if !returnable.stories.contains(&slug) => problem(format!(
            "returns.json sends \"{slug}\" to write; send it to report, and its writer follows"
        )),
        _ => Vec::new(),
    }
}

/// A regular, nonblank UTF-8 file.
pub fn prose(path: &Path, label: &str) -> Result<String, String> {
    let text = note(path, label)?;
    if text.trim().is_empty() {
        return Err(format!("{label} is empty"));
    }
    Ok(text)
}

/// A regular UTF-8 file, including a blank note.
pub fn note(path: &Path, label: &str) -> Result<String, String> {
    let meta = fs::symlink_metadata(path).map_err(|_| format!("{label} is missing"))?;
    if !meta.is_file() {
        return Err(format!("{label} is not a regular file"));
    }
    let bytes = fs::read(path).map_err(|error| format!("{label} cannot be read: {error}"))?;
    String::from_utf8(bytes).map_err(|_| format!("{label} is not UTF-8"))
}

/// A permanent source in a Radicle repository.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Pointer {
    File {
        repository: String,
        commit: String,
        path: String,
    },
    Patch {
        repository: String,
        patch: String,
        revision: String,
    },
    Issue {
        repository: String,
        issue: String,
        operation: String,
    },
}

impl Pointer {
    pub fn repository(&self) -> &str {
        match self {
            Self::File { repository, .. }
            | Self::Patch { repository, .. }
            | Self::Issue { repository, .. } => repository,
        }
    }

    pub fn token(&self) -> String {
        let (kind, id) = match self {
            Self::File { commit, .. } => ("commit", commit),
            Self::Patch { revision, .. } => ("revision", revision),
            Self::Issue { operation, .. } => ("operation", operation),
        };
        format!("{kind} {}", id.chars().take(7).collect::<String>())
    }

    pub fn validate(&self) -> Result<(), String> {
        if !valid_repository(self.repository()) {
            return Err(
                "the pointer's repository must be rad: followed by base58 characters".into(),
            );
        }
        let ids = match self {
            Self::File { commit, path, .. } => {
                if path.is_empty()
                    || !Path::new(path)
                        .components()
                        .all(|part| matches!(part, std::path::Component::Normal(_)))
                    || path.split('/').any(|part| part == "." || part == "..")
                {
                    return Err(
                        "the pointer's path must be relative with only normal components".into(),
                    );
                }
                vec![("commit", commit)]
            }
            Self::Patch {
                patch, revision, ..
            } => vec![("patch", patch), ("revision", revision)],
            Self::Issue {
                issue, operation, ..
            } => vec![("issue", issue), ("operation", operation)],
        };
        for (name, id) in ids {
            if !valid_object_id(id) {
                return Err(format!(
                    "the pointer's {name} must be 40 lowercase hex characters"
                ));
            }
        }
        Ok(())
    }
}

/// A Radicle repository ID: `rad:` followed by base58 characters.
pub fn valid_repository(repository: &str) -> bool {
    let base58 = "123456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz";
    repository
        .strip_prefix("rad:")
        .is_some_and(|id| !id.is_empty() && id.chars().all(|c| base58.contains(c)))
}

/// A full git object ID: 40 lowercase hex characters.
pub fn valid_object_id(id: &str) -> bool {
    id.len() == 40
        && id
            .bytes()
            .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
}

/// A retained source: where a reader can see it, when Gazette captured it,
/// what it is, and the copy Gazette keeps.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SourceDescriptor {
    /// The HTTPS address where a reader can see the source.
    pub public_url: String,
    /// When Gazette captured the copy, in RFC 3339 UTC.
    pub captured_at: String,
    /// The source as a reader would name it, such as the migration guide or
    /// the release record.
    pub description: String,
    /// The retained copy, relative to the shift's output directory.
    pub file: String,
    /// The commit or revision the copy was taken at, when the source has one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub revision: Option<String>,
    /// The permanent record, when the source has a content-addressed home.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pointer: Option<Pointer>,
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
        check_public_url(&self.public_url)?;
        if let Some(pointer) = &self.pointer {
            pointer.validate()?;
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

/// A public address a reader can open: HTTPS, with a host, without
/// credentials or whitespace.
pub fn check_public_url(public_url: &str) -> Result<(), String> {
    let refuse = || {
        format!(
            "the source descriptor's public_url {public_url:?} must be HTTPS with a host and no credentials"
        )
    };
    if public_url
        .chars()
        .any(|c| c.is_whitespace() || c.is_control())
    {
        return Err(refuse());
    }
    let url = reqwest::Url::parse(public_url).map_err(|_| refuse())?;
    if url.scheme() != "https"
        || url.host_str().is_none_or(str::is_empty)
        || !url.username().is_empty()
        || url.password().is_some()
    {
        return Err(refuse());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ids::Slug;

    #[test]
    fn placement_problems_name_the_tool_that_files_them() {
        let makeup: Makeup = serde_json::from_str(
            r#"{"lead":"unknown","stories":["unknown"],"briefs":[],"held":[]}"#,
        )
        .unwrap();
        let problems = makeup.check(&[Slug::new("client-arrives").unwrap()]);
        assert_eq!(problems.len(), 4);
        for problem in problems {
            assert!(
                matches!(
                    problem,
                    Problem::Tool {
                        tool: "make_up",
                        ..
                    }
                ),
                "{problem:?}"
            );
        }
    }

    #[test]
    fn every_return_problem_names_return_work() {
        let assignments = [
            Slug::new("client-arrives").unwrap(),
            Slug::new("late-release").unwrap(),
        ];
        let stories = [
            Slug::new("client-arrives").unwrap(),
            Slug::new("registration-delay").unwrap(),
        ];
        let briefs = [Slug::new("cache-rules").unwrap()];
        for (shift, story, has_briefs) in [
            (Shift::Write, "briefs", false),
            (Shift::Report, "briefs", true),
            (Shift::Write, "../bad", true),
            (Shift::Write, "cache-rules", true),
            (Shift::Write, "unknown", true),
            (Shift::Report, "registration-delay", true),
            (Shift::Write, "late-release", true),
        ] {
            let problems = Returns {
                returns: vec![Return {
                    shift,
                    story: story.into(),
                }],
            }
            .check(&Returnable {
                assignments: &assignments,
                stories: &stories,
                briefs: if has_briefs { &briefs } else { &[] },
            });
            assert_eq!(problems.len(), 1, "{problems:?}");
            assert!(
                matches!(
                    problems[0],
                    Problem::Tool {
                        tool: "return_work",
                        ..
                    }
                ),
                "{problems:?}"
            );
        }
        let item = Return {
            shift: Shift::Report,
            story: "client-arrives".into(),
        };
        let problems = Returns {
            returns: vec![item.clone(), item],
        }
        .check(&Returnable {
            assignments: &assignments,
            stories: &stories,
            briefs: &briefs,
        });
        assert!(
            matches!(
                problems.as_slice(),
                [Problem::Tool {
                    tool: "return_work",
                    ..
                }]
            ),
            "{problems:?}"
        );
    }

    #[test]
    fn a_makeup_places_every_story_and_brief_once_anywhere() {
        let articles =
            ["client-arrives", "registration-delay", "cache-rules"].map(|s| Slug::new(s).unwrap());
        let example = serde_json::json!({
            "lead": "client-arrives", "long_view": "registration-delay",
            "stories": [], "briefs": ["cache-rules"], "held": [], "folded": []
        });
        let parse = |value: &serde_json::Value| {
            Makeup::parse(&serde_json::to_vec(value).unwrap(), &articles)
        };
        let makeup = parse(&example).unwrap();
        assert_eq!(makeup.lead, articles[0]);
        assert_eq!(makeup.long_view.as_ref(), Some(&articles[1]));
        assert!(makeup.stories.is_empty());
        assert_eq!(makeup.briefs, [articles[2].clone()]);
        assert!(makeup.held.is_empty());

        for (field, replacement, error) in [
            (
                "stories",
                serde_json::json!(["client-arrives"]),
                "makeup.json places \"client-arrives\" twice",
            ),
            (
                "long_view",
                serde_json::Value::Null,
                "makeup.json leaves \"registration-delay\" unplaced",
            ),
            (
                "lead",
                serde_json::json!("unknown"),
                "makeup.json names \"unknown\", which is not a story or brief written today",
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
                "makeup.json names \"unknown\", which is not a story or brief written today",
            ),
            (
                "folded",
                serde_json::json!(["client-arrives"]),
                "makeup.json places \"client-arrives\" twice",
            ),
            (
                "folded",
                serde_json::json!(["unknown"]),
                "makeup.json names \"unknown\", which is not a story or brief written today",
            ),
        ] {
            let mut value = example.clone();
            value[field] = replacement;
            assert_eq!(parse(&value).unwrap_err(), error);
        }
        for (field, replacement) in [
            ("extra", serde_json::json!(true)),
            ("lead", serde_json::json!("briefs")),
        ] {
            let mut value = example.clone();
            value[field] = replacement;
            assert!(parse(&value).is_err(), "{value}");
        }
        let promoted = serde_json::json!({
            "lead": "client-arrives", "long_view": "cache-rules",
            "stories": [], "briefs": ["registration-delay"], "held": []
        });
        let makeup = parse(&promoted).unwrap();
        assert_eq!(makeup.long_view.as_ref(), Some(&articles[2]));
        assert_eq!(makeup.briefs, [articles[1].clone()]);
        let led = serde_json::json!({
            "lead": "cache-rules",
            "stories": ["registration-delay"], "briefs": [], "held": ["client-arrives"]
        });
        assert_eq!(parse(&led).unwrap().lead, articles[2]);
    }

    #[test]
    fn a_makeup_with_a_long_view_places_it_once() {
        let articles =
            ["client-arrives", "client-pattern", "cache-rules"].map(|s| Slug::new(s).unwrap());
        let parse = |value: serde_json::Value| {
            Makeup::parse(&serde_json::to_vec(&value).unwrap(), &articles)
        };
        let makeup = parse(serde_json::json!({
            "lead": "client-arrives", "long_view": "client-pattern",
            "stories": [], "briefs": ["cache-rules"], "held": []
        }))
        .unwrap();
        assert_eq!(makeup.long_view.as_ref(), Some(&articles[1]));
        let value = serde_json::to_value(&makeup).unwrap();
        assert_eq!(value["long_view"], "client-pattern");
        assert_eq!(
            parse(serde_json::json!({
                "lead": "client-arrives", "long_view": "client-pattern",
                "stories": ["client-pattern"], "briefs": ["cache-rules"], "held": []
            }))
            .unwrap_err(),
            "makeup.json places \"client-pattern\" twice"
        );
    }

    #[test]
    fn an_earlier_makeup_with_a_talker_still_loads() {
        let bytes = br#"{"lead":"client-arrives","talker":"registration-delay","stories":[],"briefs":["cache-rules"],"held":[]}"#;
        let earlier: Makeup = json::parse(bytes, "makeup.json").unwrap();
        assert_eq!(
            earlier.talker,
            Some(Slug::new("registration-delay").unwrap())
        );
        assert_eq!(earlier.long_view, None);
        let value = serde_json::to_value(&earlier).unwrap();
        assert_eq!(value["talker"], "registration-delay");
        assert!(value.get("long_view").is_none());
    }

    #[test]
    fn a_filed_makeup_naming_a_talker_is_refused() {
        let articles =
            ["client-arrives", "registration-delay", "cache-rules"].map(|s| Slug::new(s).unwrap());
        let bytes = br#"{"lead":"client-arrives","talker":"registration-delay","stories":[],"briefs":["cache-rules"],"held":[]}"#;
        let problem = "makeup.json places \"registration-delay\" as the talker; the front page has no talker's place, so place it as the long view, among the stories or in brief";
        assert_eq!(Makeup::parse(bytes, &articles).unwrap_err(), problem);
        let both = Makeup {
            long_view: Some(articles[2].clone()),
            briefs: vec![],
            ..json::parse(bytes, "makeup.json").unwrap()
        };
        assert_eq!(
            both.check(&articles),
            [Problem::Tool {
                tool: "make_up",
                text: problem.into()
            }]
        );
        // The schema the desk files from has no talker.
        let schema = crate::tools::args::schema_for::<Makeup>();
        assert!(schema["properties"].get("talker").is_none(), "{schema}");
    }

    #[test]
    fn a_filed_makeup_with_a_null_talker_is_read_as_having_none() {
        let articles = ["client-arrives", "client-pattern"].map(|s| Slug::new(s).unwrap());
        let bytes = br#"{"lead":"client-arrives","talker":null,"long_view":"client-pattern","stories":[],"briefs":[],"held":[]}"#;
        let makeup = Makeup::parse(bytes, &articles).unwrap();
        assert_eq!(makeup.talker, None);
        assert_eq!(makeup.long_view.as_ref(), Some(&articles[1]));
        let value = serde_json::to_value(&makeup).unwrap();
        assert!(value.get("talker").is_none(), "{value}");
    }

    #[test]
    fn a_makeup_may_leave_the_place_empty_only_when_the_long_view_is_held_or_leads() {
        let articles = [
            "client-arrives",
            "client-pattern",
            "registration-delay",
            "cache-rules",
        ]
        .map(|s| Slug::new(s).unwrap());
        let piece = &articles[1];
        let makeup = |value: serde_json::Value| -> Makeup {
            let makeup = Makeup::parse(&serde_json::to_vec(&value).unwrap(), &articles).unwrap();
            assert!(makeup.long_view.is_none());
            makeup
        };
        let held = makeup(serde_json::json!({
            "lead": "client-arrives", "stories": ["registration-delay"],
            "briefs": ["cache-rules"], "held": ["client-pattern"]
        }));
        assert_eq!(held.empty_place(Some(piece)), None);
        let leads = makeup(serde_json::json!({
            "lead": "client-pattern", "stories": [],
            "briefs": ["cache-rules"], "held": ["client-arrives", "registration-delay"]
        }));
        assert_eq!(leads.empty_place(Some(piece)), None);
        let in_brief = makeup(serde_json::json!({
            "lead": "client-arrives", "stories": ["registration-delay"],
            "briefs": ["client-pattern", "cache-rules"], "held": []
        }));
        assert_eq!(
            in_brief.empty_place(Some(piece)),
            Some(Problem::Tool {
                tool: "make_up",
                text: "makeup.json leaves the long view's place empty while \"client-pattern\" is neither held nor the lead; place a long view or hold it".into()
            })
        );
        // An empty place the earlier makeup allowed stays allowed.
        assert_eq!(in_brief.empty_place(None), None);
        // Any full story may fill the place, and then the piece goes anywhere.
        let moved = Makeup {
            long_view: Some(articles[2].clone()),
            stories: vec![],
            ..in_brief
        };
        assert!(moved.check(&articles).is_empty());
        assert_eq!(moved.empty_place(Some(piece)), None);
    }

    #[test]
    fn a_makeup_folds_a_brief_into_another_story() {
        let articles = ["client-arrives", "registration-delay"].map(|s| Slug::new(s).unwrap());
        let bytes = br#"{"lead":"client-arrives","stories":[],"briefs":[],"held":[],"folded":["registration-delay"]}"#;
        let makeup = Makeup::parse(bytes, &articles).unwrap();
        assert_eq!(makeup.folded, [articles[1].clone()]);
    }

    #[test]
    fn a_makeup_without_folded_still_parses() {
        let articles = ["client-arrives", "registration-delay"].map(|s| Slug::new(s).unwrap());
        let bytes =
            br#"{"lead":"client-arrives","stories":[],"briefs":["registration-delay"],"held":[]}"#;
        let makeup = Makeup::parse(bytes, &articles).unwrap();
        assert!(makeup.folded.is_empty());
    }

    #[test]
    fn a_folded_article_has_no_other_place() {
        let articles = ["client-arrives", "registration-delay"].map(|s| Slug::new(s).unwrap());
        let bytes = br#"{"lead":"client-arrives","stories":[],"briefs":["registration-delay"],"held":[],"folded":["registration-delay"]}"#;
        assert!(
            Makeup::parse(bytes, &articles)
                .unwrap_err()
                .contains("places \"registration-delay\" twice")
        );
    }

    #[test]
    fn returns_name_assignments_stories_or_the_briefs() {
        let slugs =
            |names: &[&str]| -> Vec<Slug> { names.iter().map(|s| Slug::new(s).unwrap()).collect() };
        let assignments = slugs(&["client-arrives", "late-release"]);
        let stories = slugs(&["client-arrives", "registration-delay"]);
        let briefs = slugs(&["cache-rules"]);
        let parse = |text: &str, briefs: &[Slug]| {
            Returns::parse(
                text.as_bytes(),
                &Returnable {
                    assignments: &assignments,
                    stories: &stories,
                    briefs,
                },
            )
        };
        let returns = parse(
            r#"{"returns":[{"shift":"report","story":"client-arrives"},{"shift":"write","story":"briefs"}]}"#,
            &briefs,
        )
        .unwrap();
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
            r#"{"returns":[{"shift":"report","story":"late-release"},{"shift":"write","story":"client-arrives"},{"shift":"write","story":"registration-delay"}]}"#,
            &[],
        )
        .is_ok());
        for (text, briefs, error) in [
            (
                r#"{"returns":[]}"#,
                &briefs[..],
                "returns.json must name at least one return",
            ),
            (
                r#"{"returns":[{"shift":"report","story":"registration-delay"}]}"#,
                &briefs,
                "returns.json sends \"registration-delay\" to report, but it is a budget story; only an assignment returns to reporting",
            ),
            (
                r#"{"returns":[{"shift":"write","story":"late-release"}]}"#,
                &briefs,
                "returns.json sends \"late-release\" to write; send it to report, and its writer follows",
            ),
            (
                r#"{"returns":[{"shift":"write","story":"unknown"}]}"#,
                &briefs,
                "returns.json names \"unknown\", which is not a story of the day",
            ),
            (
                r#"{"returns":[{"shift":"write","story":"cache-rules"}]}"#,
                &briefs,
                r#"returns.json names the brief "cache-rules"; the briefs return to writing together as {"shift":"write","story":"briefs"}"#,
            ),
            (
                r#"{"returns":[{"shift":"write","story":"briefs"}]}"#,
                &[],
                "returns.json returns the briefs, but the day has no briefs",
            ),
            (
                r#"{"returns":[{"shift":"report","story":"briefs"}]}"#,
                &briefs,
                r#"returns.json sends the briefs to report; the briefs return to writing as {"shift":"write","story":"briefs"}"#,
            ),
            (
                r#"{"returns":[{"shift":"report","story":"client-arrives"},{"shift":"report","story":"client-arrives"}]}"#,
                &briefs,
                "returns.json returns report on \"client-arrives\" twice",
            ),
        ] {
            assert_eq!(parse(text, briefs).unwrap_err(), error, "{text}");
        }
        for text in [
            r#"{"returns":[{"shift":"check","story":"client-arrives"}]}"#,
            r#"{"returns":[{"shift":"write","story":"../client-arrives"}]}"#,
        ] {
            assert!(parse(text, &briefs).is_err(), "{text}");
        }
    }

    const DESCRIPTOR: &str = r#"{"public_url":"https://example.org/source","captured_at":"2026-10-01T00:00:00Z","description":"Example source","file":"sources/example.txt","revision":"abc123"}"#;

    #[test]
    fn a_note_may_be_blank_but_must_exist_as_a_regular_utf8_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("writing.md");
        assert_eq!(
            note(&path, "writing.md").unwrap_err(),
            "writing.md is missing"
        );
        fs::write(&path, "").unwrap();
        assert_eq!(note(&path, "writing.md").unwrap(), "");
        fs::write(&path, "The reporting changed the headline.\n").unwrap();
        assert_eq!(
            note(&path, "writing.md").unwrap(),
            "The reporting changed the headline.\n"
        );
        let link = dir.path().join("link.md");
        std::os::unix::fs::symlink(&path, &link).unwrap();
        assert_eq!(
            note(&link, "writing.md").unwrap_err(),
            "writing.md is not a regular file"
        );
        assert_eq!(
            note(dir.path(), "writing.md").unwrap_err(),
            "writing.md is not a regular file"
        );
        fs::write(&path, [0xff]).unwrap();
        assert_eq!(
            note(&path, "writing.md").unwrap_err(),
            "writing.md is not UTF-8"
        );
    }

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
    fn pointers_name_permanent_records_and_refuse_unsafe_coordinates() {
        let repository = "rad:z4De6Hp2tRvKbzFq85uyybQucNnii";
        let commit = "073780f66789a044eb4235bcf7af883eb87e7c69";
        let file = serde_json::json!({"kind":"file", "repository":repository, "commit":commit, "path":"config/docket.example.toml"});
        for (value, token) in [
            (file.clone(), "commit 073780f"),
            (
                serde_json::json!({"kind":"patch", "repository":repository, "patch":commit, "revision":"c602234d1dd7513c4b74e31050805f455c7166c1"}),
                "revision c602234",
            ),
            (
                serde_json::json!({"kind":"issue", "repository":repository, "issue":commit, "operation":"58d98cc04f57b498877b3067f2298db0b2ae6771"}),
                "operation 58d98cc",
            ),
        ] {
            let pointer: Pointer = serde_json::from_value(value.clone()).unwrap();
            pointer.validate().unwrap();
            assert_eq!(pointer.repository(), repository);
            assert_eq!(pointer.token(), token);
            let mut descriptor: serde_json::Value = serde_json::from_str(DESCRIPTOR).unwrap();
            descriptor["pointer"] = value;
            assert_eq!(
                SourceDescriptor::parse(&json::to_bytes(&descriptor))
                    .unwrap()
                    .pointer,
                Some(pointer)
            );
        }
        for (field, bad) in [
            ("repository", "rad:"),
            ("repository", "rad:z0OIl"),
            ("repository", "zabc"),
            ("commit", "073780F66789a044eb4235bcf7af883eb87e7c69"),
            ("commit", "abc"),
            ("path", ""),
            ("path", "/config"),
            ("path", "../config"),
            ("path", "config/../file"),
            ("path", "./config"),
            ("path", "config/./file"),
        ] {
            let mut value = file.clone();
            value[field] = bad.into();
            let pointer: Pointer = serde_json::from_value(value.clone()).unwrap();
            assert!(pointer.validate().is_err(), "{value}");
            let mut descriptor: serde_json::Value = serde_json::from_str(DESCRIPTOR).unwrap();
            descriptor["pointer"] = value;
            assert!(SourceDescriptor::parse(&json::to_bytes(&descriptor)).is_err());
        }
        let mut extra = file;
        extra["extra"] = true.into();
        assert!(serde_json::from_value::<Pointer>(extra).is_err());
    }
}

//! The observer's budget filing and the prose the desk reads.

use crate::filing::Problem;
use crate::handover::SourceDescriptor;
use crate::ids::{EditionDate, Slug, StoryId};
use crate::json;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;
use std::fs;
use std::path::Path;

/// Where the day's material came from. A prepared capture's addresses are
/// local servers, so the forge-source check does not apply to it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Material {
    Live,
    Captured,
}

/// The budget records the stories the desk chooses between, the candidates
/// for the long view and what the world's reporting said this week. Each
/// entry answers separately what happened, what readers have been told and
/// why it matters to a reader following the agentic internet. Each entry and
/// candidate rests on at least one source on the forge: the seed, the site or
/// the publication. A report from outside the forge goes under the world,
/// never as an entry. The runtime writes the filing and renders the budget
/// the desk reads.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Budget {
    /// The stories the desk chooses between, in filing order.
    pub entries: Vec<Entry>,
    /// The candidates for the long view, the piece that steps back from the
    /// day: its news is what no single day shows. In filing order. The list
    /// has at least one candidate.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub long_view: Vec<Candidate>,
    /// What the world's reporting said this week. The list has at least one item.
    pub world: Vec<WorldItem>,
}

/// A candidate story and the evidence for its significance to the reader.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Entry {
    /// The candidate's name on the day.
    pub slug: Slug,
    /// What changed in the world, with dates.
    pub happened: String,
    /// What Gazette has already told readers about this.
    pub told: Told,
    /// Why it matters to a reader following the agentic internet: what it
    /// enables, demonstrates, complicates or calls into question.
    pub significance: String,
    /// The evidence in hand or the reporting that would establish that significance.
    pub establish: String,
    /// One sentence a stranger would repeat, saying what happened and why it
    /// matters, written last.
    pub line: String,
    /// The descriptors record_source answered with, such as
    /// sources/release.html.json, with at least one source on the forge:
    /// the seed, the site or the publication. A report from outside the forge
    /// goes under the world, never as an entry.
    pub sources: Vec<String>,
}

/// What Gazette has told readers about this development. An error in an
/// earlier story is a correction, which the reader's editor files.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Told {
    /// An introduction when Gazette has told readers nothing of this.
    #[serde(deserialize_with = "deserialize_introduction")]
    Introduction,
    /// A follow-up naming the earlier stories or briefs.
    FollowUp {
        /// The earlier stories or briefs Gazette has published.
        earlier: Vec<StoryId>,
    },
    /// New events change what an earlier story led the reader to expect.
    /// The page then says what the earlier story said and what the record now shows.
    Overturns {
        /// The earlier stories or briefs whose expectations the new events change.
        earlier: Vec<StoryId>,
    },
}

fn deserialize_introduction<'de, D>(deserializer: D) -> Result<(), D::Error>
where
    D: serde::Deserializer<'de>,
{
    // For a unit variant of an internally tagged enum, serde ignores what
    // stands beside the tag even under `deny_unknown_fields`. The empty struct
    // refuses it.
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Introduction {}

    Introduction::deserialize(deserializer).map(|_| ())
}

/// A candidate for the long view, answering in order what the piece would
/// show, the span of record it rests on, its measure, what would establish
/// and what would defeat it, and the line a stranger would repeat.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Candidate {
    /// The piece's name on the day, used once across the budget's entries
    /// and candidates.
    pub slug: Slug,
    /// What the piece would show, in a sentence.
    pub shows: String,
    /// The span of the record the piece rests on.
    pub span: Span,
    /// The piece's measure against the forge's own record and against the world.
    pub measure: Measure,
    /// What would establish it.
    pub establish: String,
    /// What would defeat it.
    pub defeat: String,
    /// One sentence a stranger would repeat, saying what the piece shows,
    /// written last.
    pub line: String,
    /// The descriptors record_source answered with, with at least one source
    /// on the forge: the seed, the site or the publication.
    pub sources: Vec<String>,
}

/// The span of the record a long-view candidate rests on.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Span {
    /// The first date of the record the piece rests on, as YYYY-MM-DD.
    pub from: EditionDate,
    /// The last date of the record the piece rests on, as YYYY-MM-DD, no
    /// later than the edition's date.
    pub to: EditionDate,
    /// The earlier stories or briefs Gazette has published that the piece
    /// follows, by id; the list may be empty.
    pub earlier: Vec<StoryId>,
}

/// How a long-view candidate measures what it shows.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Measure {
    /// Its measure against the forge's own record: where it sits in what the
    /// forge has done before, with the count, span or comparison that sizes it.
    pub forge: String,
    /// Its measure against the world.
    pub world: WorldMeasure,
}

/// A long-view candidate's measure against the world: the world items it
/// rests on, or the search that found none.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum WorldMeasure {
    /// The measure rests on world items of this budget.
    RestsOn {
        /// The descriptors of the world items it rests on, each among the
        /// sources of this budget's world items.
        sources: Vec<String>,
    },
    /// The search for anything comparable found none.
    NoneFound {
        /// What was searched and when.
        searched: String,
    },
}

/// A development in the world's reporting and its bearing on the day's news.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct WorldItem {
    /// The reported event, in a sentence.
    pub development: String,
    /// A sentence stating the question the development raises for WeForge or
    /// how it bears on today's news, naming the entry's slug when it bears on
    /// a particular entry. Omitted for an item read and found not to bear on
    /// today's candidates.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bears_on: Option<String>,
    /// At least one descriptor record_source answered with, with at least
    /// one source from outside Gazette's own hosts.
    pub sources: Vec<String>,
}

/// The parsing source descriptors in the output's top-level sources directory,
/// keyed by their paths relative to the output.
pub fn descriptors(output: &Path) -> BTreeMap<String, SourceDescriptor> {
    let mut descriptors = BTreeMap::new();
    let Ok(files) = fs::read_dir(output.join("sources")) else {
        return descriptors;
    };
    for file in files.flatten() {
        let path = file.path();
        if path.extension().is_none_or(|extension| extension != "json") {
            continue;
        }
        let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
            continue;
        };
        if let Ok(bytes) = fs::read(&path)
            && let Ok(descriptor) = SourceDescriptor::parse(&bytes)
        {
            descriptors.insert(format!("sources/{name}"), descriptor);
        }
    }
    descriptors
}

impl Budget {
    /// Parses the budget filing from budget.json.
    pub fn parse(bytes: &[u8]) -> Result<Budget, String> {
        json::parse(bytes, "budget.json")
    }

    /// Every problem in filing order, against the edition's date, the
    /// published record and recorded sources.
    pub fn check(
        &self,
        date: EditionDate,
        published: &[StoryId],
        descriptors: &BTreeMap<String, SourceDescriptor>,
        hosts: &[String],
        material: Material,
    ) -> Vec<Problem> {
        let mut problems = Vec::new();
        if self.entries.is_empty() {
            problems.push("the budget has no entries".into());
        }
        let mut slugs = BTreeSet::new();
        for entry in &self.entries {
            let label = format!("entry \"{}\"", entry.slug);
            if !slugs.insert(&entry.slug) {
                problems.push(format!("{label} appears twice"));
            }
            nonblank(
                &entry.happened,
                &format!("{label}: happened"),
                &mut problems,
            );
            match &entry.told {
                Told::Introduction => {
                    for id in published {
                        if id.slug().as_ref() == Some(&entry.slug) {
                            problems.push(format!(
                                "{label} is an introduction, but Gazette published {id}"
                            ));
                        }
                    }
                }
                Told::FollowUp { earlier } | Told::Overturns { earlier } => {
                    let action = match entry.told {
                        Told::FollowUp { .. } => "follows up",
                        _ => "overturns",
                    };
                    if published.is_empty() {
                        problems.push(format!(
                            "nothing has been published, so {label} cannot follow up or overturn an earlier story"
                        ));
                    }
                    if earlier.is_empty() {
                        problems.push(format!("{label} {action} nothing; name the earlier story"));
                    }
                    if !published.is_empty() {
                        for id in earlier {
                            if !published.contains(id) {
                                problems.push(format!(
                                    "{label} {action} {id}, which Gazette has not published"
                                ));
                            }
                        }
                    }
                }
            }
            for (name, value) in [
                ("significance", &entry.significance),
                ("establish", &entry.establish),
                ("line", &entry.line),
            ] {
                nonblank(value, &format!("{label}: {name}"), &mut problems);
            }
            check_sources(&entry.sources, &label, descriptors, &mut problems);
            check_forge(
                &entry.sources,
                &label,
                descriptors,
                hosts,
                material,
                &mut problems,
            );
        }
        if self.long_view.is_empty() {
            problems.push("the budget has no long-view candidates".into());
        }
        let cited: BTreeSet<&String> = self.world.iter().flat_map(|item| &item.sources).collect();
        for candidate in &self.long_view {
            let label = format!("long-view candidate \"{}\"", candidate.slug);
            if !slugs.insert(&candidate.slug) {
                problems.push(format!(
                    "{label} uses a slug the budget already uses; give each entry and candidate its own"
                ));
            }
            nonblank(&candidate.shows, &format!("{label}: shows"), &mut problems);
            let span = &candidate.span;
            if span.from > span.to {
                problems.push(format!(
                    "{label}: the span runs from {} to {}; from must not be after to",
                    span.from, span.to
                ));
            }
            if span.to > date {
                problems.push(format!(
                    "{label}: the span ends on {}, after the edition's date, {date}",
                    span.to
                ));
            }
            for id in &span.earlier {
                if !published.contains(id) {
                    problems.push(format!(
                        "{label} follows {id}, which Gazette has not published"
                    ));
                }
            }
            nonblank(
                &candidate.measure.forge,
                &format!("{label}: the measure against the forge"),
                &mut problems,
            );
            match &candidate.measure.world {
                WorldMeasure::RestsOn { sources } => {
                    if sources.is_empty() {
                        problems.push(format!(
                            "{label} rests on no world item; name the world items' sources it rests on, or say the search found none"
                        ));
                    }
                    for path in sources {
                        if !cited.contains(path) {
                            problems.push(format!(
                                "{label} rests on {path}, which no world item of this budget cites"
                            ));
                        }
                    }
                }
                WorldMeasure::NoneFound { searched } => {
                    nonblank(searched, &format!("{label}: searched"), &mut problems)
                }
            }
            for (name, value) in [
                ("establish", &candidate.establish),
                ("defeat", &candidate.defeat),
                ("line", &candidate.line),
            ] {
                nonblank(value, &format!("{label}: {name}"), &mut problems);
            }
            check_sources(&candidate.sources, &label, descriptors, &mut problems);
            check_forge(
                &candidate.sources,
                &label,
                descriptors,
                hosts,
                material,
                &mut problems,
            );
        }
        if self.world.is_empty() {
            problems.push("the budget has no world items".into());
        }
        for (position, item) in self.world.iter().enumerate() {
            let label = format!("world item {}", position + 1);
            nonblank(
                &item.development,
                &format!("{label}: development"),
                &mut problems,
            );
            if item
                .bears_on
                .as_ref()
                .is_some_and(|text| text.trim().is_empty())
            {
                problems.push(format!(
                    "{label}: bears_on must be nonblank text when given"
                ));
            }
            check_sources(&item.sources, &label, descriptors, &mut problems);
            let outside = item
                .sources
                .iter()
                .any(|path| host_of(descriptors, path).is_some_and(|host| !own(&host, hosts)));
            if !outside {
                problems.push(format!(
                    "{label} has no source outside Gazette's own hosts ({}); record the outside report it rests on",
                    hosts.join(", ")
                ));
            }
        }
        problems
            .into_iter()
            .map(|text| Problem::Tool {
                tool: "file_budget",
                text,
            })
            .collect()
    }

    /// The desk's budget, with each candidate's line first and the world's reporting after it.
    pub fn render(&self, descriptors: &BTreeMap<String, SourceDescriptor>) -> String {
        let mut text = String::from("# Budget\n\n");
        for entry in &self.entries {
            let told = match &entry.told {
                Told::Introduction => "Gazette has not told its readers about this before.".into(),
                Told::FollowUp { earlier } => format!(
                    "Gazette has told readers about this in {}.",
                    joined_ids(earlier)
                ),
                Told::Overturns { earlier } => format!(
                    "What happened overturns what Gazette told readers in {}.",
                    joined_ids(earlier)
                ),
            };
            write!(
                text,
                "## {}\n\n{}\n\n{} {}\n\n{} {}\n\n",
                entry.slug, entry.line, entry.significance, entry.establish, entry.happened, told
            )
            .expect("writing to a string succeeds");
            render_sources(&mut text, &entry.sources, descriptors);
        }
        for candidate in &self.long_view {
            let span = &candidate.span;
            let follows = if span.earlier.is_empty() {
                "It follows no earlier Gazette story.".to_string()
            } else {
                format!("It follows {}.", joined_ids(&span.earlier))
            };
            let world = match &candidate.measure.world {
                WorldMeasure::RestsOn { sources } => format!(
                    "Against the world, it rests on {}.",
                    sources
                        .iter()
                        .map(|path| described(descriptors, path))
                        .collect::<Vec<_>>()
                        .join("; ")
                ),
                WorldMeasure::NoneFound { searched } => {
                    format!("Against the world, the search found nothing comparable: {searched}")
                }
            };
            write!(
                text,
                "## Long view: {}\n\n{}\n\n{}\n\nThe record it rests on runs from {} to {}. {follows}\n\nAgainst the forge's record: {}\n\n{world}\n\nWhat would establish it: {}\n\nWhat would defeat it: {}\n\n",
                candidate.slug,
                candidate.line,
                candidate.shows,
                span.from,
                span.to,
                candidate.measure.forge,
                candidate.establish,
                candidate.defeat,
            )
            .expect("writing to a string succeeds");
            render_sources(&mut text, &candidate.sources, descriptors);
        }
        text.push_str("## The world\n\n");
        for item in &self.world {
            text.push_str(&item.development);
            if let Some(bears_on) = &item.bears_on {
                text.push(' ');
                text.push_str(bears_on);
            }
            text.push_str("\n\n");
            render_sources(&mut text, &item.sources, descriptors);
        }
        text
    }
}

fn host_of(descriptors: &BTreeMap<String, SourceDescriptor>, path: &str) -> Option<String> {
    descriptors
        .get(path)
        .and_then(|source| reqwest::Url::parse(&source.public_url).ok())
        .and_then(|url| url.host_str().map(str::to_ascii_lowercase))
}

/// Whether `host`, in lower case, is one of Gazette's own hosts or a
/// subdomain of one.
pub(crate) fn own(host: &str, hosts: &[String]) -> bool {
    hosts.iter().any(|own| inside(host, own))
}

/// Whether `host`, in lower case, is `own` or one of its subdomains.
fn inside(host: &str, own: &str) -> bool {
    let own = own.to_ascii_lowercase();
    host == own
        || host
            .strip_suffix(own.as_str())
            .is_some_and(|rest| rest.ends_with('.'))
}

fn nonblank(value: &str, label: &str, problems: &mut Vec<String>) {
    if value.trim().is_empty() {
        problems.push(format!("{label} must be nonblank text"));
    }
}

fn check_sources(
    sources: &[String],
    label: &str,
    descriptors: &BTreeMap<String, SourceDescriptor>,
    problems: &mut Vec<String>,
) {
    if sources.is_empty() {
        problems.push(format!("{label} names no sources"));
    }
    for path in sources {
        if !descriptors.contains_key(path) {
            problems.push(format!(
                "{label} names {path}, which is not a recorded source descriptor; record it with record_source"
            ));
        }
    }
}

fn check_forge(
    sources: &[String],
    label: &str,
    descriptors: &BTreeMap<String, SourceDescriptor>,
    hosts: &[String],
    material: Material,
    problems: &mut Vec<String>,
) {
    if material == Material::Live
        && !sources
            .iter()
            .any(|path| host_of(descriptors, path).is_some_and(|host| own(&host, hosts)))
    {
        problems.push(format!(
            "{label} has no source on the forge ({}); record the source on the forge the story rests on, and file a report from outside the forge under the world",
            hosts.join(", ")
        ));
    }
}

fn joined_ids(ids: &[StoryId]) -> String {
    match ids.split_last() {
        None => String::new(),
        Some((last, [])) => last.to_string(),
        Some((last, rest)) => format!(
            "{} and {last}",
            rest.iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join(", ")
        ),
    }
}

fn described(descriptors: &BTreeMap<String, SourceDescriptor>, path: &str) -> String {
    match descriptors.get(path) {
        Some(source) => format!("{} ({})", source.description, source.public_url),
        None => path.to_string(),
    }
}

fn render_sources(
    text: &mut String,
    sources: &[String],
    descriptors: &BTreeMap<String, SourceDescriptor>,
) {
    let descriptions = sources
        .iter()
        .map(|path| described(descriptors, path))
        .collect::<Vec<_>>()
        .join("; ");
    write!(text, "Sources: {descriptions}.\n\n").expect("writing to a string succeeds");
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tools::args::schema_for;
    use serde_json::json;

    // Hypothetical reporting used to exercise the filing contract.
    fn sound_budget() -> Budget {
        Budget {
            entries: vec![
                Entry {
                    slug: Slug::new("client-arrives").unwrap(),
                    happened: "A client shipped on October 15.".into(),
                    told: Told::Introduction,
                    significance: "Agents can now use the service.".into(),
                    establish: "The release includes a working example.".into(),
                    line: "A new client opens the service to agents.".into(),
                    sources: vec!["sources/forge.json".into()],
                },
                Entry {
                    slug: Slug::new("service-pauses").unwrap(),
                    happened: "The service paused on October 16.".into(),
                    told: Told::Introduction,
                    significance: "Agents must wait for access.".into(),
                    establish: "The status page records the pause.".into(),
                    line: "The service has paused agent access.".into(),
                    sources: vec!["sources/inside.json".into(), "sources/a.json".into()],
                },
            ],
            long_view: vec![sound_candidate()],
            world: vec![WorldItem {
                development: "An outside report describes a client outage.".into(),
                bears_on: Some("It raises a reliability question for client-arrives.".into()),
                sources: vec!["sources/a.json".into()],
            }],
        }
    }

    /// The sound budget as an earlier day filed it, before a budget needed a
    /// long-view candidate.
    fn earlier_budget() -> Budget {
        Budget {
            long_view: vec![],
            ..sound_budget()
        }
    }

    /// The desk's copy of the earlier budget, which has no long-view candidates.
    const EARLIER_BUDGET_MD: &str = concat!(
        "# Budget\n\n",
        "## client-arrives\n\nA new client opens the service to agents.\n\n",
        "Agents can now use the service. The release includes a working example.\n\n",
        "A client shipped on October 15. Gazette has not told its readers about this before.\n\n",
        "Sources: The release record (https://gazette.example/release).\n\n",
        "## service-pauses\n\nThe service has paused agent access.\n\n",
        "Agents must wait for access. The status page records the pause.\n\n",
        "The service paused on October 16. Gazette has not told its readers about this before.\n\n",
        "Sources: The status page (https://gazette.example/status); An outside report (https://source.invalid/release).\n\n",
        "## The world\n\nAn outside report describes a client outage. It raises a reliability question for client-arrives.\n\n",
        "Sources: An outside report (https://source.invalid/release).\n\n",
    );

    /// A hypothetical candidate following no earlier story, whose search of
    /// the world found nothing comparable.
    fn sound_candidate() -> Candidate {
        Candidate {
            slug: Slug::new("client-month").unwrap(),
            shows: "The client's first month brought three pauses.".into(),
            span: Span {
                from: "2026-09-16".parse().unwrap(),
                to: "2026-10-16".parse().unwrap(),
                earlier: vec![],
            },
            measure: Measure {
                forge: "Three pauses in thirty days; the service had none before.".into(),
                world: WorldMeasure::NoneFound {
                    searched: "Two trade indexes, on October 16, for comparable services.".into(),
                },
            },
            establish: "The status page's history of pauses.".into(),
            defeat: "A pause the status page does not record.".into(),
            line: "A month of the client brought three pauses.".into(),
            sources: vec!["sources/inside.json".into()],
        }
    }

    /// A published story a candidate can follow.
    fn followed() -> Vec<StoryId> {
        vec!["2026-10-01-client-pause".parse().unwrap()]
    }

    /// The edition's date in the fixtures.
    fn date() -> EditionDate {
        "2026-10-16".parse().unwrap()
    }

    fn source_map() -> BTreeMap<String, SourceDescriptor> {
        BTreeMap::from([
            (
                "sources/a.json".into(),
                SourceDescriptor {
                    public_url: "https://source.invalid/release".into(),
                    captured_at: "2026-10-16T00:00:00Z".into(),
                    description: "An outside report".into(),
                    file: "sources/a.html".into(),
                    pointer: None,
                    revision: None,
                },
            ),
            (
                "sources/forge.json".into(),
                SourceDescriptor {
                    public_url: "https://gazette.example/release".into(),
                    captured_at: "2026-10-16T00:00:00Z".into(),
                    description: "The release record".into(),
                    file: "sources/forge.html".into(),
                    pointer: None,
                    revision: None,
                },
            ),
            (
                "sources/inside.json".into(),
                SourceDescriptor {
                    public_url: "https://gazette.example/status".into(),
                    captured_at: "2026-10-16T00:00:00Z".into(),
                    description: "The status page".into(),
                    file: "sources/inside.html".into(),
                    pointer: None,
                    revision: None,
                },
            ),
        ])
    }

    fn texts(problems: Vec<Problem>) -> Vec<String> {
        problems
            .into_iter()
            .map(|problem| {
                assert!(
                    matches!(
                        problem,
                        Problem::Tool {
                            tool: "file_budget",
                            ..
                        }
                    ),
                    "{problem:?}"
                );
                problem.text().to_string()
            })
            .collect()
    }

    fn problems(budget: &Budget, published: &[StoryId]) -> Vec<String> {
        texts(budget.check(
            date(),
            published,
            &source_map(),
            &["gazette.example".into()],
            Material::Live,
        ))
    }

    #[test]
    fn every_budget_problem_names_the_filing_tool() {
        let budget = Budget {
            entries: vec![],
            long_view: vec![],
            world: vec![],
        };
        let problems = Budget::check(&budget, date(), &[], &source_map(), &[], Material::Live);
        assert_eq!(problems.len(), 3);
        assert!(problems.iter().all(|problem| matches!(
            problem,
            crate::filing::Problem::Tool {
                tool: "file_budget",
                ..
            }
        )));
    }

    #[test]
    fn a_sound_budget_has_no_problems() {
        assert!(problems(&sound_budget(), &[]).is_empty());
    }

    #[test]
    fn every_problem_is_named_at_once() {
        let mut budget = sound_budget();
        budget.entries[0].happened = " \n".into();
        budget.entries[0].told = Told::FollowUp {
            earlier: vec!["2026-10-15-client-arrives".parse().unwrap()],
        };
        budget.entries[0].sources.clear();
        budget.world.clear();
        assert_eq!(
            problems(&budget, &[]),
            [
                "entry \"client-arrives\": happened must be nonblank text",
                "nothing has been published, so entry \"client-arrives\" cannot follow up or overturn an earlier story",
                "entry \"client-arrives\" names no sources",
                "entry \"client-arrives\" has no source on the forge (gazette.example); record the source on the forge the story rests on, and file a report from outside the forge under the world",
                "the budget has no world items",
            ]
        );
    }

    #[test]
    fn an_introduction_of_a_published_slug_is_refused() {
        // Story and brief ids both identify a published article by date and slug.
        for id in ["2026-10-15-client-arrives", "2026-10-14-client-arrives"] {
            assert_eq!(
                problems(&sound_budget(), &[id.parse().unwrap()]),
                [format!(
                    "entry \"client-arrives\" is an introduction, but Gazette published {id}"
                ),]
            );
        }
    }

    #[test]
    fn a_follow_up_names_published_stories_or_briefs() {
        let mut budget = sound_budget();
        let brief: StoryId = "2026-10-14-client-brief".parse().unwrap();
        budget.entries[0].told = Told::FollowUp {
            earlier: vec![brief.clone()],
        };
        assert!(problems(&budget, std::slice::from_ref(&brief)).is_empty());
        budget.entries[0].told = Told::FollowUp {
            earlier: vec!["2026-10-15-unknown".parse().unwrap()],
        };
        assert_eq!(
            problems(&budget, std::slice::from_ref(&brief)),
            [
                "entry \"client-arrives\" follows up 2026-10-15-unknown, which Gazette has not published",
            ]
        );
        budget.entries[0].told = Told::FollowUp { earlier: vec![] };
        assert_eq!(
            problems(&budget, &[brief]),
            ["entry \"client-arrives\" follows up nothing; name the earlier story",]
        );
    }

    #[test]
    fn an_overturn_names_the_record_it_changes() {
        let mut budget = sound_budget();
        let published: StoryId = "2026-10-14-client-brief".parse().unwrap();
        budget.entries[0].told = Told::Overturns {
            earlier: vec![published.clone()],
        };
        assert!(problems(&budget, std::slice::from_ref(&published)).is_empty());
        budget.entries[0].told = Told::Overturns {
            earlier: vec!["2026-10-15-unknown".parse().unwrap()],
        };
        assert_eq!(
            problems(&budget, &[published]),
            [
                "entry \"client-arrives\" overturns 2026-10-15-unknown, which Gazette has not published",
            ]
        );
        budget.entries[0].told = Told::Overturns { earlier: vec![] };
        assert_eq!(
            problems(&budget, &[]),
            [
                "nothing has been published, so entry \"client-arrives\" cannot follow up or overturn an earlier story",
                "entry \"client-arrives\" overturns nothing; name the earlier story",
            ]
        );
    }

    #[test]
    fn an_entry_needs_a_source_on_the_forge() {
        let refused = |hosts: &str| {
            format!(
                "entry \"client-arrives\" has no source on the forge ({hosts}); record the source on the forge the story rests on, and file a report from outside the forge under the world"
            )
        };
        let mut budget = sound_budget();
        budget.entries[0].sources = vec!["sources/a.json".into()];
        for host in ["gazette.example", "GAZETTE.EXAMPLE"] {
            assert_eq!(
                texts(budget.check(date(), &[], &source_map(), &[host.into()], Material::Live)),
                [refused(host)]
            );
        }
        budget.entries[0].sources.push("sources/forge.json".into());
        assert!(problems(&budget, &[]).is_empty());
        let mut descriptors = source_map();
        descriptors.insert(
            "sources/docs.json".into(),
            SourceDescriptor {
                public_url: "https://docs.gazette.example/guide".into(),
                captured_at: "2026-10-16T00:00:00Z".into(),
                description: "A guide".into(),
                file: "sources/docs.html".into(),
                pointer: None,
                revision: None,
            },
        );
        budget.entries[0].sources = vec!["sources/docs.json".into()];
        assert!(
            texts(budget.check(
                date(),
                &[],
                &descriptors,
                &["gazette.example".into()],
                Material::Live
            ))
            .is_empty()
        );
    }

    #[test]
    fn a_captured_day_files_without_the_forge_check_and_keeps_the_world_rule() {
        let mut budget = sound_budget();
        budget.entries[0].sources = vec!["sources/a.json".into()];
        assert!(
            texts(budget.check(
                date(),
                &[],
                &source_map(),
                &["gazette.example".into()],
                Material::Captured
            ))
            .is_empty()
        );
        budget.world[0].sources = vec!["sources/inside.json".into()];
        assert_eq!(
            texts(budget.check(
                date(),
                &[],
                &source_map(),
                &["gazette.example".into()],
                Material::Captured
            )),
            [
                "world item 1 has no source outside Gazette's own hosts (gazette.example); record the outside report it rests on"
            ]
        );
    }

    #[test]
    fn a_world_item_needs_an_outside_source() {
        let mut budget = sound_budget();
        budget.world[0].sources = vec!["sources/inside.json".into()];
        for host in ["gazette.example", "GAZETTE.EXAMPLE"] {
            assert_eq!(
                texts(budget.check(date(), &[], &source_map(), &[host.into()], Material::Live)),
                [format!(
                    "world item 1 has no source outside Gazette's own hosts ({host}); record the outside report it rests on"
                ),]
            );
        }
        budget.world[0].sources.push("sources/a.json".into());
        assert!(problems(&budget, &[]).is_empty());
    }

    #[test]
    fn a_subdomain_of_an_own_host_is_inside() {
        let mut budget = sound_budget();
        budget.world[0].sources = vec!["sources/world.json".into()];
        let refused = [
            "world item 1 has no source outside Gazette's own hosts (gazette.example); record the outside report it rests on",
        ];
        for (host, expected) in [
            ("docs.gazette.example", &refused[..]),
            ("notgazette.example", &[][..]),
        ] {
            let mut descriptors = source_map();
            descriptors.insert(
                "sources/world.json".into(),
                SourceDescriptor {
                    public_url: format!("https://{host}/report"),
                    captured_at: "2026-10-16T00:00:00Z".into(),
                    description: "A report".into(),
                    file: "sources/world.html".into(),
                    pointer: None,
                    revision: None,
                },
            );
            assert_eq!(
                texts(budget.check(
                    date(),
                    &[],
                    &descriptors,
                    &["gazette.example".into()],
                    Material::Live
                )),
                expected,
                "{host}"
            );
        }
    }

    #[test]
    fn problems_follow_the_fields_and_filing_order() {
        let mut budget = sound_budget();
        budget.entries[1] = budget.entries[0].clone();
        let entry = &mut budget.entries[1];
        entry.happened.clear();
        entry.told = Told::FollowUp { earlier: vec![] };
        entry.significance.clear();
        entry.establish.clear();
        entry.line.clear();
        entry.sources = vec!["sources/missing.json".into()];
        budget.world[0].development.clear();
        budget.world[0].bears_on = Some(" \t".into());
        budget.world[0].sources = vec!["sources/missing.json".into()];
        budget.world.push(WorldItem {
            development: "Another report.".into(),
            bears_on: None,
            sources: vec![],
        });
        assert_eq!(
            problems(&budget, &[]),
            [
                "entry \"client-arrives\" appears twice",
                "entry \"client-arrives\": happened must be nonblank text",
                "nothing has been published, so entry \"client-arrives\" cannot follow up or overturn an earlier story",
                "entry \"client-arrives\" follows up nothing; name the earlier story",
                "entry \"client-arrives\": significance must be nonblank text",
                "entry \"client-arrives\": establish must be nonblank text",
                "entry \"client-arrives\": line must be nonblank text",
                "entry \"client-arrives\" names sources/missing.json, which is not a recorded source descriptor; record it with record_source",
                "entry \"client-arrives\" has no source on the forge (gazette.example); record the source on the forge the story rests on, and file a report from outside the forge under the world",
                "world item 1: development must be nonblank text",
                "world item 1: bears_on must be nonblank text when given",
                "world item 1 names sources/missing.json, which is not a recorded source descriptor; record it with record_source",
                "world item 1 has no source outside Gazette's own hosts (gazette.example); record the outside report it rests on",
                "world item 2 names no sources",
                "world item 2 has no source outside Gazette's own hosts (gazette.example); record the outside report it rests on",
            ]
        );
        assert_eq!(
            problems(
                &Budget {
                    entries: vec![],
                    long_view: vec![],
                    world: vec![]
                },
                &[]
            ),
            [
                "the budget has no entries",
                "the budget has no long-view candidates",
                "the budget has no world items",
            ]
        );
    }

    #[test]
    fn the_budget_renders_as_prose_with_the_line_first() {
        assert_eq!(earlier_budget().render(&source_map()), EARLIER_BUDGET_MD);
        let mut budget = earlier_budget();
        budget.entries[0].told = Told::FollowUp {
            earlier: vec!["story-1".parse().unwrap()],
        };
        budget.entries[1].told = Told::Overturns {
            earlier: vec![
                "story-1".parse().unwrap(),
                "brief-2".parse().unwrap(),
                "story-3".parse().unwrap(),
            ],
        };
        budget.world[0].bears_on = None;
        let text = budget.render(&BTreeMap::new());
        assert!(text.contains(
            "A client shipped on October 15. Gazette has told readers about this in story-1.\n\n"
        ));
        assert!(text.contains("The service paused on October 16. What happened overturns what Gazette told readers in story-1, brief-2 and story-3.\n\n"));
        assert!(text.ends_with("## The world\n\nAn outside report describes a client outage.\n\nSources: sources/a.json.\n\n"));
        assert!(text.contains("Sources: sources/inside.json; sources/a.json.\n\n"));
        budget.entries[0].told = Told::FollowUp {
            earlier: vec!["story-1".parse().unwrap(), "brief-2".parse().unwrap()],
        };
        assert!(
            budget
                .render(&source_map())
                .contains("Gazette has told readers about this in story-1 and brief-2.")
        );
    }

    #[test]
    fn the_schema_lists_the_three_answers_before_the_line() {
        let schema = schema_for::<Budget>();
        let entry = &schema["properties"]["entries"]["items"];
        assert!(
            entry["properties"]["sources"]["description"]
                .as_str()
                .unwrap()
                .contains("on the forge")
        );
        assert!(
            schema["description"]
                .as_str()
                .unwrap()
                .contains("on the forge")
        );
        assert_eq!(
            entry["properties"]
                .as_object()
                .unwrap()
                .keys()
                .collect::<Vec<_>>(),
            [
                "slug",
                "happened",
                "told",
                "significance",
                "establish",
                "line",
                "sources"
            ]
        );
        let variants = entry["properties"]["told"]["oneOf"].as_array().unwrap();
        assert_eq!(variants.len(), 3);
        for (variant, kind) in variants
            .iter()
            .zip(["introduction", "follow_up", "overturns"])
        {
            assert_eq!(variant["properties"]["kind"]["const"], kind);
            assert_eq!(variant["additionalProperties"], false);
        }
        for object in [&schema, entry, &schema["properties"]["world"]["items"]] {
            for (name, property) in object["properties"].as_object().unwrap() {
                assert!(
                    property["description"]
                        .as_str()
                        .is_some_and(|text| !text.trim().is_empty()),
                    "{name}: {property}"
                );
            }
        }
        let id = &variants[1]["properties"]["earlier"]["items"];
        assert_eq!(id["type"], "string");
        assert_eq!(id["pattern"], "^[A-Za-z0-9][A-Za-z0-9._-]{0,127}$");
        assert_eq!(
            id["description"],
            "A published story's id: its edition date and its slug, such as 2026-10-15-client-arrives."
        );
    }

    #[test]
    fn a_filing_outside_the_shape_is_refused() {
        let budget = sound_budget();
        assert_eq!(
            Budget::parse(&crate::json::to_bytes(&budget)).unwrap(),
            budget
        );
        let base = serde_json::to_value(budget).unwrap();
        let mut unknown_field = base.clone();
        unknown_field["entries"][0]["byline"] = json!("Someone");
        for value in [
            unknown_field,
            {
                let mut value = base.clone();
                value["entries"][0]["told"] = json!({"kind": "introduction", "extra": 1});
                value
            },
            {
                let mut value = base;
                value["entries"][0]["told"] = json!({"kind": "sequel"});
                value
            },
        ] {
            let error = Budget::parse(&crate::json::to_bytes(&value)).unwrap_err();
            assert!(error.starts_with("budget.json is not valid:"), "{error}");
        }
        let mut budget = sound_budget();
        budget.world[0].bears_on = None;
        let value = serde_json::to_value(budget).unwrap();
        assert!(value["world"][0].get("bears_on").is_none());
        assert!(Budget::parse(&crate::json::to_bytes(&value)).is_ok());
    }

    #[test]
    fn descriptors_load_only_parsing_top_level_source_json() {
        let dir = tempfile::tempdir().unwrap();
        assert!(descriptors(dir.path()).is_empty());
        let sources = dir.path().join("sources");
        std::fs::create_dir_all(sources.join("nested")).unwrap();
        let descriptor = &source_map()["sources/a.json"];
        let bytes = crate::json::to_bytes(descriptor);
        for path in ["a.json", "ignored.txt", "nested/hidden.json"] {
            std::fs::write(sources.join(path), &bytes).unwrap();
        }
        std::fs::write(sources.join("bad.json"), b"{").unwrap();
        std::fs::write(sources.join("invalid.json"), b"{}").unwrap();
        std::fs::create_dir(sources.join("directory.json")).unwrap();
        assert_eq!(
            descriptors(dir.path()),
            BTreeMap::from([("sources/a.json".into(), descriptor.clone())])
        );
    }

    #[test]
    fn an_earlier_budget_without_candidates_still_parses() {
        let filed = r#"{"entries":[{"slug":"client-arrives","happened":"A client shipped on October 15.","told":{"kind":"introduction"},"significance":"Agents can now use the service.","establish":"The release includes a working example.","line":"A new client opens the service to agents.","sources":["sources/forge.json"]},{"slug":"service-pauses","happened":"The service paused on October 16.","told":{"kind":"introduction"},"significance":"Agents must wait for access.","establish":"The status page records the pause.","line":"The service has paused agent access.","sources":["sources/inside.json","sources/a.json"]}],"world":[{"development":"An outside report describes a client outage.","bears_on":"It raises a reliability question for client-arrives.","sources":["sources/a.json"]}]}"#;
        let budget = Budget::parse(filed.as_bytes()).unwrap();
        assert_eq!(budget, earlier_budget());
        assert_eq!(budget.render(&source_map()), EARLIER_BUDGET_MD);
        let value = serde_json::to_value(&budget).unwrap();
        assert!(value.get("long_view").is_none(), "{value}");
        // Only a new filing must offer a candidate; the parse above is how
        // the page of what Gazette has read of the world reads earlier days.
        assert_eq!(
            problems(&budget, &[]),
            ["the budget has no long-view candidates"]
        );
    }

    #[test]
    fn a_budget_with_no_candidate_is_refused() {
        assert_eq!(
            problems(&earlier_budget(), &[]),
            ["the budget has no long-view candidates"]
        );
        let mut budget = earlier_budget();
        budget.entries[0].line = " ".into();
        assert_eq!(
            problems(&budget, &[]),
            [
                "entry \"client-arrives\": line must be nonblank text",
                "the budget has no long-view candidates",
            ]
        );
    }

    #[test]
    fn a_sound_candidate_is_checked_and_rendered_between_the_entries_and_the_world() {
        let mut budget = sound_budget();
        budget.long_view[0].span.earlier = followed();
        budget.long_view[0].measure.world = WorldMeasure::RestsOn {
            sources: vec!["sources/a.json".into()],
        };
        assert!(problems(&budget, &followed()).is_empty());
        assert_eq!(
            Budget::parse(&crate::json::to_bytes(&budget)).unwrap(),
            budget
        );
        let page = budget.render(&source_map());
        let last_entry = page.find("## service-pauses").unwrap();
        let candidate = page.find("## Long view: client-month").unwrap();
        let world = page.find("## The world").unwrap();
        assert!(last_entry < candidate && candidate < world, "{page}");
        assert!(page.contains(concat!(
            "## Long view: client-month\n\nA month of the client brought three pauses.\n\n",
            "The client's first month brought three pauses.\n\n",
            "The record it rests on runs from 2026-09-16 to 2026-10-16. It follows 2026-10-01-client-pause.\n\n",
            "Against the forge's record: Three pauses in thirty days; the service had none before.\n\n",
            "Against the world, it rests on An outside report (https://source.invalid/release).\n\n",
            "What would establish it: The status page's history of pauses.\n\n",
            "What would defeat it: A pause the status page does not record.\n\n",
            "Sources: The status page (https://gazette.example/status).\n\n",
            "## The world\n\n",
        )), "{page}");
        budget.long_view[0].span.earlier.clear();
        assert!(budget.render(&source_map()).contains(
            "runs from 2026-09-16 to 2026-10-16. It follows no earlier Gazette story.\n\n"
        ));
    }

    #[test]
    fn every_candidate_problem_is_named() {
        let mut budget = sound_budget();
        let candidate = Candidate {
            slug: Slug::new("client-arrives").unwrap(),
            span: Span {
                from: "2026-10-18".parse().unwrap(),
                to: "2026-10-17".parse().unwrap(),
                earlier: vec!["2026-10-02-unpublished".parse().unwrap()],
            },
            defeat: " ".into(),
            measure: Measure {
                forge: "Three pauses in thirty days.".into(),
                world: WorldMeasure::RestsOn {
                    sources: vec!["sources/forge.json".into()],
                },
            },
            sources: vec!["sources/a.json".into()],
            ..sound_candidate()
        };
        budget.long_view.push(candidate);
        assert_eq!(
            problems(&budget, &followed()),
            [
                "long-view candidate \"client-arrives\" uses a slug the budget already uses; give each entry and candidate its own",
                "long-view candidate \"client-arrives\": the span runs from 2026-10-18 to 2026-10-17; from must not be after to",
                "long-view candidate \"client-arrives\": the span ends on 2026-10-17, after the edition's date, 2026-10-16",
                "long-view candidate \"client-arrives\" follows 2026-10-02-unpublished, which Gazette has not published",
                "long-view candidate \"client-arrives\" rests on sources/forge.json, which no world item of this budget cites",
                "long-view candidate \"client-arrives\": defeat must be nonblank text",
                "long-view candidate \"client-arrives\" has no source on the forge (gazette.example); record the source on the forge the story rests on, and file a report from outside the forge under the world",
            ]
        );
        let mut budget = sound_budget();
        budget.long_view[0] = Candidate {
            shows: String::new(),
            measure: Measure {
                forge: "\t".into(),
                world: WorldMeasure::RestsOn { sources: vec![] },
            },
            establish: String::new(),
            line: String::new(),
            sources: vec![],
            ..sound_candidate()
        };
        budget.long_view.push(sound_candidate());
        assert_eq!(
            problems(&budget, &followed()),
            [
                "long-view candidate \"client-month\": shows must be nonblank text",
                "long-view candidate \"client-month\": the measure against the forge must be nonblank text",
                "long-view candidate \"client-month\" rests on no world item; name the world items' sources it rests on, or say the search found none",
                "long-view candidate \"client-month\": establish must be nonblank text",
                "long-view candidate \"client-month\": line must be nonblank text",
                "long-view candidate \"client-month\" names no sources",
                "long-view candidate \"client-month\" has no source on the forge (gazette.example); record the source on the forge the story rests on, and file a report from outside the forge under the world",
                "long-view candidate \"client-month\" uses a slug the budget already uses; give each entry and candidate its own",
            ]
        );
        let mut budget = sound_budget();
        budget.long_view[0].sources = vec!["sources/a.json".into()];
        assert!(
            texts(budget.check(
                date(),
                &followed(),
                &source_map(),
                &["gazette.example".into()],
                Material::Captured
            ))
            .is_empty()
        );
    }

    #[test]
    fn a_candidate_found_no_world_measure_names_the_search() {
        let mut budget = sound_budget();
        budget.long_view[0].measure.world = WorldMeasure::NoneFound {
            searched: " ".into(),
        };
        assert_eq!(
            problems(&budget, &followed()),
            ["long-view candidate \"client-month\": searched must be nonblank text"]
        );
        budget.long_view[0].measure.world = WorldMeasure::NoneFound {
            searched:
                "Three search engines and two trade indexes, on October 16, for comparable clients."
                    .into(),
        };
        assert!(problems(&budget, &followed()).is_empty());
        let page = budget.render(&source_map());
        assert!(page.contains("Against the world, the search found nothing comparable: Three search engines and two trade indexes, on October 16, for comparable clients.\n\n"), "{page}");
        let value = serde_json::to_value(&budget).unwrap();
        assert_eq!(
            value["long_view"][0]["measure"]["world"],
            json!({"kind": "none_found", "searched": "Three search engines and two trade indexes, on October 16, for comparable clients."})
        );
        let mut extra = value.clone();
        extra["long_view"][0]["measure"]["world"]["sources"] = json!([]);
        assert!(Budget::parse(&crate::json::to_bytes(&extra)).is_err());
    }

    #[test]
    fn the_schema_documents_every_candidate_field() {
        let schema = schema_for::<Budget>();
        assert_eq!(
            schema["properties"]
                .as_object()
                .unwrap()
                .keys()
                .collect::<Vec<_>>(),
            ["entries", "long_view", "world"]
        );
        let required: Vec<&str> = schema["required"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(serde_json::Value::as_str)
            .collect();
        assert_eq!(required, ["entries", "world"]);
        let candidate = &schema["properties"]["long_view"]["items"];
        assert_eq!(
            candidate["properties"]
                .as_object()
                .unwrap()
                .keys()
                .collect::<Vec<_>>(),
            [
                "slug",
                "shows",
                "span",
                "measure",
                "establish",
                "defeat",
                "line",
                "sources"
            ]
        );
        let measure = &candidate["properties"]["measure"];
        let variants = measure["properties"]["world"]["oneOf"].as_array().unwrap();
        for (variant, kind) in variants.iter().zip(["rests_on", "none_found"]) {
            assert_eq!(variant["properties"]["kind"]["const"], kind);
            assert_eq!(variant["additionalProperties"], false);
        }
        for object in [
            &schema,
            candidate,
            &candidate["properties"]["span"],
            measure,
            &variants[0],
            &variants[1],
        ] {
            assert_eq!(object["additionalProperties"], false, "{object}");
            for (name, property) in object["properties"].as_object().unwrap() {
                if name == "kind" {
                    continue;
                }
                assert!(
                    property["description"]
                        .as_str()
                        .is_some_and(|text| !text.trim().is_empty()),
                    "{name}: {property}"
                );
            }
        }
    }
}

//! Standards' shift: the facts of the whole edition, read from an index the
//! runtime writes of every story, brief, snapshot and corrected page.

use super::{
    LONG_VIEW_COMMISSION, Step, Work, commission, complete, current_brief, current_story, day_dir,
    first_finish_revised, held_sources, need, statistics_inputs,
};
use crate::article::Article;
use crate::corrections;
use crate::coverage::Coverage;
use crate::error::{Context, Error, Result};
use crate::filing::{self, Problem, Rule, Shape, Skeleton};
use crate::findings::{self, Findings};
use crate::handover;
use crate::ids::Slug;
use crate::published;
use crate::record::{ActiveDay, Done};
use crate::roles::{Role, Round};
use crate::statistics::DAY_SERIES;
use crate::store::Ref;
use crate::tasks::{Day, Filing, Handed, Inputs, run_task_prepared, task_dir};
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

pub const FINDINGS: &str = "findings";

/// The name of standards' findings on the snapshot line.
pub(crate) const SNAPSHOT_FINDINGS: &str = "edition";

pub(crate) struct Expected {
    pub cited: BTreeMap<String, Option<usize>>,
    pub required: BTreeSet<String>,
}

struct Index {
    edition: Value,
    tops: Vec<(Ref, String)>,
    expected: Expected,
}

fn register_findings(
    expected: &mut Expected,
    entries: &mut BTreeMap<String, String>,
    name: &str,
    entry: String,
    cited: Option<usize>,
    required: bool,
) -> Result<()> {
    if let Some(first) = entries.get(name) {
        return Err(Error::new(format!(
            "{FINDINGS}/{name}.md is shared by {first} and {entry}"
        )));
    }
    entries.insert(name.into(), entry);
    expected.cited.insert(name.into(), cited);
    if required {
        expected.required.insert(name.into());
    }
    Ok(())
}

const FINDINGS_RULES: [Rule; findings::RULES.len() + 4] = filing::joined(
    findings::RULES,
    &[
        Rule::SourcesCounted,
        Rule::MaterialCounted,
        Rule::NamesOneOf {
            what: "a story, a brief, a corrected page or the edition",
        },
        Rule::Prose,
    ],
);

const FILING: Filing = Filing {
    write: "findings/<slug>.md, findings/<story-id>.md, findings/edition.md",
    tools: &[],
    shapes: &[
        Shape {
            file: "findings/<slug>.md",
            holds: "standards' findings on one story or brief of the day, read as the text stands",
            skeleton: Skeleton::Findings,
            rules: &FINDINGS_RULES,
        },
        Shape {
            file: "findings/<story-id>.md",
            holds: "the findings on a corrected page",
            skeleton: Skeleton::Findings,
            rules: &FINDINGS_RULES,
        },
        Shape {
            file: "findings/edition.md",
            holds: "the findings on the snapshot line",
            skeleton: Skeleton::Findings,
            rules: &FINDINGS_RULES,
        },
    ],
};

pub fn run(day: &mut Day, round: Round) -> Result<Step> {
    let work = Work::Check(round);
    let active = day.newsroom.active()?.clone();
    let task = format!("standards-{}", round.number());
    let index = day.at(&task_dir(&day.date, &task)?.join("edition.json")?);
    let mut inputs = Inputs::default()
        .path("edition", &index)
        .path(
            "published stories",
            &day.at(&day_dir(&day.date)?.join(published::PAGE)?),
        )
        .path(
            "world reading",
            &day.at(&day_dir(&day.date)?.join(crate::world::PAGE)?),
        );
    if round == Round::Second {
        let first = need(active.findings(Round::First), &work, "the first findings")?;
        inputs = inputs.path("first findings", &day.at(first));
    }
    inputs = inputs.path("held evidence", &day.root().join("evidence"));
    inputs = statistics_inputs(day, inputs)?;
    let prepared = edition_index(day, &active, &task, round)?;
    let handed = run_task_prepared(
        day,
        Role::Standards,
        &task,
        &inputs,
        &FILING,
        None,
        |day| write_index(day, &task, &prepared),
        |output| accept_findings(output, &prepared.expected, &FILING),
    )?;
    match handed {
        Handed::Failed(_) => Ok(Step::Completed),
        Handed::Accepted { output, .. } => {
            let findings = day.reference(&output.join(FINDINGS))?;
            complete(day, &work, Done::Check { findings })
        }
    }
}

pub(crate) fn accept_findings(
    output: &Path,
    expected: &Expected,
    filing: &Filing,
) -> std::result::Result<BTreeMap<String, Findings>, Vec<Problem>> {
    let mut accepted = BTreeMap::new();
    let mut files: BTreeSet<_> = expected
        .required
        .iter()
        .map(|name| format!("{name}.md"))
        .collect();
    let mut problems = Vec::new();
    match fs::read_dir(output.join(FINDINGS)) {
        Ok(entries) => {
            for entry in entries {
                match entry {
                    Ok(entry) => {
                        files.insert(entry.file_name().to_string_lossy().into_owned());
                    }
                    Err(error) => {
                        problems.push(Problem::other(format!("findings cannot be read: {error}")))
                    }
                }
            }
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => problems.push(Problem::other(format!("findings cannot be read: {error}"))),
    }
    for file in files {
        let label = format!("{FINDINGS}/{file}");
        let Some(cited) = file
            .strip_suffix(".md")
            .and_then(|name| expected.cited.get(name))
        else {
            let rule = filing
                .shapes
                .iter()
                .flat_map(|shape| shape.rules)
                .find(|rule| matches!(rule, Rule::NamesOneOf { .. }))
                .expect("findings shapes state what their filenames name");
            let Rule::NamesOneOf { what } = rule else {
                unreachable!()
            };
            let text = match *what {
                "a story, a brief, a corrected page or the edition" => format!(
                    "{label} names neither a story, a brief, a corrected page nor the edition"
                ),
                what => format!(
                    "{label} names no {}",
                    what.strip_prefix("a ").unwrap_or(what)
                ),
            };
            problems.push(filing.broke(*rule, text));
            continue;
        };
        let text = match handover::prose(&output.join(&label), &label) {
            Ok(text) => text,
            Err(problem) => {
                problems.push(filing.broke(Rule::Prose, problem));
                continue;
            }
        };
        match findings::parse(&text) {
            Ok(findings) => {
                if let Some(cited) = cited {
                    match findings.sources_checked() {
                        Some(checked) if checked == *cited => {}
                        Some(checked) => problems.push(filing.broke(Rule::SourcesCounted, format!("{label}: Checked by says against {checked} sources; the story cites {cited}"))),
                        None => problems.push(filing.broke(Rule::SourcesCounted, format!("{label}: Checked by must say against N sources; the story cites {cited}"))),
                    }
                }
                if let Some(problem) = material_count_problem(&findings) {
                    problems
                        .push(filing.broke(Rule::MaterialCounted, format!("{label}: {problem}")));
                }
                accepted.insert(file.strip_suffix(".md").unwrap().to_string(), findings);
            }
            Err(more) => problems.extend(more.into_iter().map(|mut problem| {
                let text = match &mut problem {
                    Problem::Rule { text, .. }
                    | Problem::Tool { text, .. }
                    | Problem::Other(text) => text,
                };
                *text = format!("{label}: {text}");
                problem
            })),
        }
    }
    if problems.is_empty() {
        Ok(accepted)
    } else {
        Err(problems)
    }
}

/// The problem with **Checked by.** when the material findings it states
/// are not the ones `## Material findings` lists.
fn material_count_problem(findings: &Findings) -> Option<String> {
    let listed = match findings.material.len() {
        0 => "reads None.".to_string(),
        1 => "lists 1".to_string(),
        count => format!("lists {count}"),
    };
    match findings.material_stated() {
        Some(stated) if stated == findings.material.len() => None,
        Some(0) => Some(format!(
            "Checked by says no material findings; ## Material findings {listed}"
        )),
        Some(1) => Some(format!(
            "Checked by says 1 material finding; ## Material findings {listed}"
        )),
        Some(stated) => Some(format!(
            "Checked by says {stated} material findings; ## Material findings {listed}"
        )),
        None => Some(format!(
            "Checked by must say M material findings, repaired, or no material findings; ## Material findings {listed}"
        )),
    }
}

/// Whether a story's text changed since standards' first read: written again
/// in the second round, or revised by the first finish while it returned
/// work.
fn written_since_first_read(day: &Day, active: &ActiveDay, slug: &Slug, round: Round) -> bool {
    active.written(slug, round).is_some()
        || (round == Round::Second && first_finish_revised(day, active, slug))
}

/// Whether the findings that enter the record for `name` list a material
/// finding.
pub(crate) fn lists_material(day: &Day, active: &ActiveDay, name: &str) -> Result<bool> {
    let Some(file) = entering_findings(day, active, name) else {
        return Ok(false);
    };
    let text = fs::read_to_string(&file).context(|| format!("cannot read {}", file.display()))?;
    let findings = findings::parse(&text).map_err(|problems| {
        Error::new(format!(
            "{}: {}",
            file.display(),
            problems
                .iter()
                .map(Problem::text)
                .collect::<Vec<_>>()
                .join("; ")
        ))
    })?;
    Ok(!findings.material.is_empty())
}

/// The latest completed standards shift that filed this name's findings.
pub(crate) fn entering_findings(day: &Day, active: &ActiveDay, name: &str) -> Option<PathBuf> {
    ["closing-check", "check-2", "check-1"]
        .into_iter()
        .find_map(|work| {
            let (Done::Check { findings } | Done::ClosingCheck { findings, .. }) =
                active.done.get(work)?
            else {
                return None;
            };
            let file = day.at(findings).join(format!("{name}.md"));
            file.is_file().then_some(file)
        })
}

pub(super) fn path(path: &Path) -> Value {
    Value::String(path.display().to_string())
}

pub(super) fn paths(day: &Day, sources: &[Ref]) -> Value {
    serde_json::from_str(&held_sources(day, sources)).expect("a list of paths")
}

/// Assembles the index, story tops and acceptance requirements without writing
/// to files a running standards shift may still be reading.
fn edition_index(day: &Day, active: &ActiveDay, task: &str, round: Round) -> Result<Index> {
    let work = Work::Check(round);
    let store = day.newsroom.store();
    let directory = task_dir(&day.date, task)?;
    let observed = need(active.observed(), &work, "the observer's budget")?;
    let mut stories = Map::new();
    let mut tops = Vec::new();
    let mut changed = Vec::new();
    let mut expected = Expected {
        cited: BTreeMap::new(),
        required: BTreeSet::new(),
    };
    let mut entries = BTreeMap::new();
    for slug in active.stories() {
        let Some((article, page)) = current_story(day, active, &slug) else {
            continue;
        };
        let rewritten = written_since_first_read(day, active, &slug, round);
        if rewritten {
            changed.push(Value::String(slug.to_string()));
        }
        let bytes = fs::read(&article).context(|| format!("cannot read the article of {slug}"))?;
        let parsed = Article::parse(&bytes).map_err(Error::new)?;
        register_findings(
            &mut expected,
            &mut entries,
            slug.as_str(),
            format!("story \"{slug}\""),
            Some(parsed.citations().len()),
            round == Round::First || rewritten,
        )?;
        let top = directory.join(&format!("stories/{slug}/top.md"))?;
        tops.push((top.clone(), parsed.top()));
        let reporting = active.latest_reporting(&slug);
        let sources = reporting
            .as_ref()
            .map_or(&observed.sources, |reporting| &reporting.sources);
        let commissioned = commission(day, active, &slug);
        let file = |label: &str| match &commissioned {
            Some((kind, file)) if *kind == label => path(file),
            _ => Value::Null,
        };
        stories.insert(
            slug.to_string(),
            json!({
                "top": path(&day.at(&top)),
                "article": path(&article),
                "page": path(&page),
                "reporting": reporting.as_ref().map_or(Value::Null, |reporting| path(&day.at(&reporting.reporting))),
                "assignment": file("assignment"),
                "long_view": file(LONG_VIEW_COMMISSION),
                "budget_story": file("budget story"),
                "sources": paths(day, sources),
                "findings": format!("{FINDINGS}/{slug}.md"),
            }),
        );
    }
    let mut briefs = Map::new();
    for slug in active.briefs() {
        let Some(article) = current_brief(day, active, &slug) else {
            continue;
        };
        let brief = commission(day, active, &slug).map_or(Value::Null, |(_, file)| path(&file));
        let bytes = fs::read(&article).context(|| format!("cannot read the brief of {slug}"))?;
        let parsed = Article::parse(&bytes).map_err(Error::new)?;
        let revised = round == Round::Second && first_finish_revised(day, active, &slug);
        if revised && active.briefs_written(round).is_none() {
            changed.push(Value::String(slug.to_string()));
        }
        register_findings(
            &mut expected,
            &mut entries,
            slug.as_str(),
            format!("brief \"{slug}\""),
            Some(parsed.citations().len()),
            round == Round::First || revised || active.briefs_written(round).is_some(),
        )?;
        briefs.insert(
            slug.to_string(),
            json!({
                "article": path(&article),
                "brief": brief,
                "sources": paths(day, &observed.sources),
                "findings": format!("{FINDINGS}/{slug}.md"),
            }),
        );
    }
    if active.briefs_written(round).is_some() {
        changed.push(Value::String("briefs".into()));
    }
    let mut corrected = Map::new();
    let coverage = Coverage::load(store)?;
    for (notice, article, _, _) in active.corrections() {
        let queued = corrections::queued(store, notice)?;
        let published = coverage
            .current(&queued.story_id)
            .ok_or_else(|| Error::new(format!("{} has no delivered version", queued.story_id)))?;
        let article = day.at(article);
        let bytes = fs::read(&article)
            .context(|| format!("cannot read the corrected article of {}", queued.story_id))?;
        let parsed = Article::parse(&bytes).map_err(Error::new)?;
        register_findings(
            &mut expected,
            &mut entries,
            queued.story_id.as_str(),
            format!(
                "corrected page \"{}\" (notice \"{notice}\")",
                queued.story_id
            ),
            Some(parsed.citations().len()),
            round == Round::First,
        )?;
        let notice_file = article
            .parent()
            .map(|output| output.join("notice.md"))
            .unwrap_or_default();
        corrected.insert(
            notice.to_string(),
            json!({
                "article": path(&article),
                "notice": path(&notice_file),
                "published": path(&day.at(&published.article)),
                "story": queued.story_id,
                "findings": format!("{FINDINGS}/{}.md", queued.story_id),
            }),
        );
    }
    let series = day_dir(&day.date)?.join(DAY_SERIES)?;
    let snapshot = day.at(&observed.output).join("snapshot.md");
    if snapshot.is_file() {
        register_findings(
            &mut expected,
            &mut entries,
            SNAPSHOT_FINDINGS,
            "edition snapshot".into(),
            None,
            round == Round::First,
        )?;
    }
    let index = json!({
        "date": day.date,
        "stories": stories,
        "briefs": briefs,
        "snapshot": path(&snapshot),
        "statistics": if store.exists(&series)? { path(&day.at(&series)) } else { Value::Null },
        "corrections": corrected,
        "changed": changed,
    });
    Ok(Index {
        edition: index,
        tops,
        expected,
    })
}

/// Writes the edition index and story tops before an attempt is launched,
/// after the runtime has established that no previous attempt is live.
fn write_index(day: &Day, task: &str, index: &Index) -> Result<()> {
    let store = day.newsroom.store();
    for (top, text) in &index.tops {
        store.replace(top, text.as_bytes())?;
    }
    store.replace_json(
        &task_dir(&day.date, task)?.join("edition.json")?,
        &index.edition,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::filing::Rule;
    use gazette_fakes::harness::SHAPED_FINDINGS as SHAPED;
    use std::collections::{BTreeMap, BTreeSet};

    fn write(output: &Path, name: &str, text: &str) {
        let path = output.join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    #[test]
    fn standards_accepts_the_rendered_skeleton_filled_in() {
        let section = FILING.section();
        let rendered = section
            .split("```\n")
            .nth(1)
            .unwrap()
            .split("\n```")
            .next()
            .unwrap();
        let filled = rendered
            .replace("M material findings, repaired. Or: Standards, against N sources, before publication; no material findings.", "1 material finding, repaired.")
            .replace("N sources", "3 sources")
            .replace(
                "\n\nOr, with no material findings, this section is one unbulleted line:\n\nNone.",
                "",
            );
        let expected = Expected {
            cited: BTreeMap::from([("lead".into(), Some(3))]),
            required: BTreeSet::from(["lead".into()]),
        };
        let dir = tempfile::tempdir().unwrap();
        write(dir.path(), "findings/lead.md", &filled);
        let accepted = accept_findings(dir.path(), &expected, &FILING).unwrap();
        assert_eq!(accepted.len(), 1);
        assert_eq!(accepted["lead"].sources_checked(), Some(3));
        assert_eq!(accepted["lead"].material_stated(), Some(1));
        assert_eq!(accepted["lead"].material.len(), 1);
    }

    #[test]
    fn every_standards_problem_is_a_rule_the_filing_states() {
        let expected = Expected {
            cited: BTreeMap::from([("lead".into(), Some(3))]),
            required: BTreeSet::from(["lead".into()]),
        };
        let malformed = [
            "".to_string(),
            SHAPED.replace("**What the records establish.**", "Established."),
            SHAPED.replace("**What they do not.**", "Unestablished."),
            SHAPED.replace("**Checked by.**", "Checked."),
            SHAPED.replace(
                "\n\n## Material findings",
                "\n\nAn aside.\n\n## Material findings",
            ),
            SHAPED.replace("## Material findings", "## Findings"),
            SHAPED.replace("## Checks that held", "## Checks"),
            SHAPED.replace(
                "- The headline said every user. The record names free accounts.",
                "",
            ),
            SHAPED.replace(
                "- The headline said every user. The record names free accounts.",
                "- ",
            ),
            SHAPED.replace("- The date.", "The date."),
            SHAPED.replace("- The date.\n- The count,\n  as wrapped.\n", ""),
            format!("{SHAPED}\n## Another section\n"),
            SHAPED.replace("against 3 sources", "against 2 sources"),
            SHAPED.replace("against 3 sources", "against the sources"),
            SHAPED.replace("1 material finding", "2 material findings"),
            SHAPED.replace("1 material finding, repaired", "no material findings"),
            gazette_fakes::harness::CLEAN_FINDINGS
                .replace("no material findings", "1 material finding, repaired"),
            SHAPED.replace("; 1 material finding, repaired", ""),
        ];
        let section = FILING.section();
        let mut reported = Vec::new();
        let mut check = |problems: Vec<Problem>| {
            for problem in problems {
                let Problem::Rule { rule, .. } = &problem else {
                    panic!("{problem:?}");
                };
                assert!(FILING.states(*rule), "{problem:?}");
                assert!(section.contains(&rule.statement()), "{problem:?}");
                assert!(
                    problem
                        .restated()
                        .ends_with(&format!("Rule: {}", rule.statement()))
                );
                reported.push(*rule);
            }
        };
        let dir = tempfile::tempdir().unwrap();
        check(accept_findings(dir.path(), &expected, &FILING).unwrap_err());
        for text in malformed {
            write(dir.path(), "findings/lead.md", &text);
            check(accept_findings(dir.path(), &expected, &FILING).unwrap_err());
        }
        write(dir.path(), "findings/lead.md", SHAPED);
        write(dir.path(), "findings/stray.md", SHAPED);
        check(accept_findings(dir.path(), &expected, &FILING).unwrap_err());
        for shape in FILING.shapes {
            for rule in shape.rules {
                assert!(reported.contains(rule), "{rule:?} was not reported");
            }
        }
    }

    #[test]
    fn a_snapshot_cannot_overwrite_a_story_or_briefs_findings() {
        for entry in ["story \"edition\"", "brief \"edition\""] {
            let mut expected = Expected {
                cited: BTreeMap::new(),
                required: BTreeSet::new(),
            };
            let mut entries = BTreeMap::new();
            register_findings(
                &mut expected,
                &mut entries,
                "edition",
                entry.into(),
                Some(3),
                true,
            )
            .unwrap();
            let error = register_findings(
                &mut expected,
                &mut entries,
                "edition",
                "edition snapshot".into(),
                None,
                true,
            )
            .unwrap_err();
            assert_eq!(
                error.to_string(),
                format!("findings/edition.md is shared by {entry} and edition snapshot")
            );
            assert_eq!(expected.cited["edition"], Some(3));
        }
    }

    #[test]
    fn a_corrected_page_cannot_overwrite_a_story_or_briefs_findings() {
        let name = "2026-10-15-client-arrives";
        for entry in [
            "story \"2026-10-15-client-arrives\"",
            "brief \"2026-10-15-client-arrives\"",
        ] {
            let mut expected = Expected {
                cited: BTreeMap::new(),
                required: BTreeSet::new(),
            };
            let mut entries = BTreeMap::new();
            register_findings(
                &mut expected,
                &mut entries,
                name,
                entry.into(),
                Some(3),
                true,
            )
            .unwrap();
            let error = register_findings(
                &mut expected,
                &mut entries,
                name,
                "corrected page \"2026-10-15-client-arrives\" (notice \"notice-1\")".into(),
                Some(2),
                true,
            )
            .unwrap_err();
            assert_eq!(
                error.to_string(),
                format!(
                    "findings/2026-10-15-client-arrives.md is shared by {entry} and corrected page \"2026-10-15-client-arrives\" (notice \"notice-1\")"
                )
            );
            assert_eq!(expected.cited[name], Some(3));
        }
    }

    #[test]
    fn a_round_files_every_required_story_in_its_shape() {
        let dir = tempfile::tempdir().unwrap();
        let expected = Expected {
            cited: BTreeMap::from([("lead".into(), Some(3)), ("edition".into(), None)]),
            required: BTreeSet::from(["lead".into(), "edition".into()]),
        };
        assert_eq!(
            accept_findings(dir.path(), &expected, &FILING)
                .unwrap_err()
                .iter()
                .map(Problem::text)
                .collect::<Vec<_>>(),
            [
                "findings/edition.md is missing",
                "findings/lead.md is missing",
            ]
        );
        write(
            dir.path(),
            "findings/lead.md",
            &SHAPED.replace("against 3 sources", "against 2 sources"),
        );
        write(dir.path(), "findings/edition.md", SHAPED);
        write(dir.path(), "findings/stray.md", SHAPED);
        assert_eq!(
            accept_findings(dir.path(), &expected, &FILING)
                .unwrap_err()
                .iter()
                .map(Problem::text)
                .collect::<Vec<_>>(),
            [
                "findings/lead.md: Checked by says against 2 sources; the story cites 3",
                "findings/stray.md names neither a story, a brief, a corrected page nor the edition",
            ]
        );
    }

    #[test]
    fn optional_indexed_files_are_checked_when_filed() {
        let dir = tempfile::tempdir().unwrap();
        let expected = Expected {
            cited: BTreeMap::from([
                ("lead".into(), Some(3)),
                ("brief".into(), Some(0)),
                ("edition".into(), None),
            ]),
            required: BTreeSet::from(["lead".into()]),
        };
        write(dir.path(), "findings/lead.md", SHAPED);
        assert!(accept_findings(dir.path(), &expected, &FILING).is_ok());
        write(
            dir.path(),
            "findings/brief.md",
            &SHAPED.replace("against 3 sources", "against 0 sources"),
        );
        write(dir.path(), "findings/edition.md", SHAPED);
        assert!(accept_findings(dir.path(), &expected, &FILING).is_ok());
        write(
            dir.path(),
            "findings/brief.md",
            &SHAPED.replace("**What they do not.**", "**Not established.**"),
        );
        assert_eq!(
            accept_findings(dir.path(), &expected, &FILING).unwrap_err(),
            [Problem::Rule {
                rule: Rule::OpensWith {
                    ordinal: "second",
                    label: "**What they do not.**",
                },
                text:
                    "findings/brief.md: the second paragraph must open with **What they do not.**"
                        .into(),
            }]
        );
    }

    #[test]
    fn checked_by_states_as_many_material_findings_as_the_list_holds() {
        let dir = tempfile::tempdir().unwrap();
        let expected = Expected {
            cited: BTreeMap::from([("lead".into(), Some(3))]),
            required: BTreeSet::from(["lead".into()]),
        };
        let clean = gazette_fakes::harness::CLEAN_FINDINGS;
        for (text, problem) in [
            (
                SHAPED.replace("1 material finding", "2 material findings"),
                Some("Checked by says 2 material findings; ## Material findings lists 1"),
            ),
            (
                SHAPED.replace("1 material finding, repaired", "no material findings"),
                Some("Checked by says no material findings; ## Material findings lists 1"),
            ),
            (
                clean.replace("no material findings", "1 material finding, repaired"),
                Some("Checked by says 1 material finding; ## Material findings reads None."),
            ),
            (
                SHAPED.replace("; 1 material finding, repaired", ""),
                Some(
                    "Checked by must say M material findings, repaired, or no material findings; ## Material findings lists 1",
                ),
            ),
            (SHAPED.to_string(), None),
            (clean.to_string(), None),
        ] {
            write(dir.path(), "findings/lead.md", &text);
            match problem {
                Some(problem) => assert_eq!(
                    accept_findings(dir.path(), &expected, &FILING)
                        .unwrap_err()
                        .iter()
                        .map(Problem::text)
                        .collect::<Vec<_>>(),
                    [format!("findings/lead.md: {problem}")],
                    "{text}"
                ),
                None => assert!(
                    accept_findings(dir.path(), &expected, &FILING).is_ok(),
                    "{text}"
                ),
            }
        }
    }

    #[test]
    fn a_checked_story_needs_a_source_count() {
        let dir = tempfile::tempdir().unwrap();
        let expected = Expected {
            cited: BTreeMap::from([("lead".into(), Some(3))]),
            required: BTreeSet::from(["lead".into()]),
        };
        write(
            dir.path(),
            "findings/lead.md",
            &SHAPED.replace("against 3 sources", "against the sources"),
        );
        assert!(accept_findings(dir.path(), &expected, &FILING).is_err());
    }
}

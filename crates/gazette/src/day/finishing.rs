//! The desk's finish: it answers the findings, finishes the pages and either
//! makes up the edition or, once a day, returns work for a second round.
//! When the closing check holds what the finish revised, the desk makes up
//! the edition once more, revising nothing.

use super::conference::{COMMISSION_RULES, commissions};
use super::launched::story_roles;
use super::standards::{SNAPSHOT_FINDINGS, entering_findings, lists_material};
use super::writing::{check_brief, render_article};
use super::{
    LONG_VIEW_COMMISSION, Step, Work, commission, complete, current_brief, current_story, day_dir,
    need, output_of,
};
use crate::article::Article;
use crate::corrections;
use crate::error::{Context, Error, Result};
use crate::filing::{Problem, Rule, Shape, Skeleton};
use crate::handover::{self, Makeup, Return, Returnable, Returns, Shift};
use crate::ids::{Slug, StoryId};
use crate::publish::candidate::{self, Corrected, Edition, Placed, Snapshot};
use crate::published;
use crate::record::{ActiveDay, Done, FinishOutcome, Observed, Sealed};
use crate::roles::{Role, Round};
use crate::statistics;
use crate::store::{Ref, Store};
use crate::tasks::{Day, Filing, Handed, Inputs, ToolShift, run_task, task_dir};
use crate::tools::ShiftKind;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

const FINISH: Shape = Shape {
    file: "finish.md",
    holds: "the desk's account of what the reporting changed and why the page stands as it does",
    skeleton: Skeleton::Prose,
    rules: &[Rule::Prose],
};

const MAKEUP: Shape = Shape {
    file: "makeup.json",
    holds: "the place of every story and brief in the edition",
    skeleton: Skeleton::Prose,
    rules: &[Rule::ToolFiled {
        tool: "make_up",
        file: "makeup.json",
    }],
};

const REVISION: Shape = Shape {
    file: "articles/<slug>/article.json",
    holds: "the revised article",
    skeleton: Skeleton::Prose,
    rules: &[Rule::ToolFiled {
        tool: "revise_article",
        file: "articles/<slug>/article.json",
    }],
};

const FIRST: Filing = Filing {
    write: "finish.md, assignments/<slug>.md, budget-stories/<slug>.md, briefs/<slug>.md",
    tools: &["revise_article", "make_up", "return_work"],
    shapes: &[
        FINISH,
        Shape {
            file: "assignments/<slug>.md",
            holds: "a commission: what the story is, what it rests on and what the role must establish",
            skeleton: Skeleton::Prose,
            rules: COMMISSION_RULES,
        },
        Shape {
            file: "budget-stories/<slug>.md",
            holds: "a commission: what the story is, what it rests on and what the role must establish",
            skeleton: Skeleton::Prose,
            rules: COMMISSION_RULES,
        },
        Shape {
            file: "briefs/<slug>.md",
            holds: "a commission: what the story is, what it rests on and what the role must establish",
            skeleton: Skeleton::Prose,
            rules: COMMISSION_RULES,
        },
        MAKEUP,
        Shape {
            file: "returns.json",
            holds: "the work returned for another round",
            skeleton: Skeleton::Prose,
            rules: &[Rule::ToolFiled {
                tool: "return_work",
                file: "returns.json",
            }],
        },
        REVISION,
    ],
};

const SECOND: Filing = Filing {
    write: "finish.md",
    tools: &["revise_article", "make_up"],
    shapes: &[FINISH, MAKEUP, REVISION],
};

/// What a finish filed.
enum Finished {
    Makeup(Makeup),
    Returns {
        returns: Vec<Return>,
        assignments: Vec<Slug>,
        budget_stories: Vec<Slug>,
        briefs: Vec<Slug>,
    },
}

/// What the acceptance judges a finish against.
struct Judging {
    store: Store,
    base_url: String,
    date: crate::ids::EditionDate,
    round: Round,
    stories: Vec<Slug>,
    briefs: Vec<Slug>,
    assignments: Vec<Slug>,
    /// The conference's long view, the story the long view's place belongs to.
    long_view: Option<Slug>,
    current: BTreeMap<Slug, PathBuf>,
    /// The stories and briefs whose findings list a material finding.
    material: BTreeSet<Slug>,
}

pub fn run(day: &mut Day, round: Round) -> Result<Step> {
    let work = Work::Finish(round);
    let active = day.newsroom.active()?.clone();
    let observed = need(active.observed(), &work, "the observer's budget")?;
    let conference = need(active.conference(), &work, "the conference")?;
    let findings_directory = need(active.findings(round), &work, "the standards findings")?;
    let index = day
        .at(&task_dir(
            &day.date,
            &format!("standards-{}", round.number()),
        )?)
        .join("edition.json");
    let budget = day.at(&observed.output);
    let mut inputs = Inputs::default()
        .path(
            "published stories",
            &day.at(&day_dir(&day.date)?.join(published::PAGE)?),
        )
        .path(
            "front page",
            &day.at(&conference.output).join("front-page.md"),
        )
        .path("edition", &index)
        .path("standards findings", &day.at(findings_directory))
        .path("budget", &budget.join("budget.md"))
        .path("snapshot", &budget.join("snapshot.md"));
    for slug in active.stories() {
        if let Some(written) = active.latest_written(&slug) {
            inputs = inputs.path(
                &format!("writer's note ({slug})"),
                &output_of(day, &written.article).join("writing.md"),
            );
        }
    }
    let task = format!("desk-finish-{}", round.number());
    if round == Round::Second {
        let (note, _) = need(active.finish(Round::First), &work, "the first finish")?;
        inputs = inputs.path("first finishing note", &day.at(note));
    }
    let filing = if round == Round::First { FIRST } else { SECOND };
    let store = day.newsroom.store().clone();
    let judging = Judging {
        store: store.clone(),
        base_url: day.config.public_base_url.clone(),
        date: day.date,
        round,
        stories: active.stories(),
        briefs: active.briefs(),
        assignments: active.assignments(),
        long_view: conference.long_view.clone(),
        current: current_articles(day, &active),
        material: material(
            day,
            &active,
            active.stories().into_iter().chain(active.briefs()),
        )?,
    };
    let handed = run_task(
        day,
        Role::Desk,
        &task,
        &inputs,
        &filing,
        Some(ToolShift {
            kind: ShiftKind::Finish,
            story: None,
            long_view: judging.long_view.clone(),
        }),
        |output| accept(output, &judging),
    )?;
    let (output, finished) = match handed {
        Handed::Failed(_) => return Ok(Step::Completed),
        Handed::Accepted { output, value } => (output, value),
    };
    let note = day.reference(&output.join("finish.md"))?;
    let decision = match finished {
        Finished::Returns {
            returns,
            assignments,
            budget_stories,
            briefs,
        } => FinishOutcome::Returns {
            returns,
            assignments,
            budget_stories,
            briefs,
        },
        Finished::Makeup(makeup) => {
            let printed: Vec<&Slug> = on_the_page(&makeup).collect();
            let revisions = revised(&output)
                .map_err(Error::new)?
                .into_iter()
                .filter(|slug| printed.contains(&slug))
                .collect();
            let name = format!("edition-{}", day.date);
            let candidate = seal(day, &active, &observed, &output, &makeup, &name)?;
            FinishOutcome::Makeup {
                makeup: day.reference(&output.join("makeup.json"))?,
                candidate,
                held: makeup.held.clone(),
                revised: revisions,
            }
        }
    };
    complete(day, &work, Done::Finish { note, decision })
}

/// The stories and briefs a makeup puts on the page: the lead, the long view
/// (or the talker of a makeup filed before it), the other stories and the
/// briefs.
fn on_the_page(makeup: &Makeup) -> impl Iterator<Item = &Slug> {
    std::iter::once(&makeup.lead)
        .chain(&makeup.talker)
        .chain(&makeup.long_view)
        .chain(&makeup.stories)
        .chain(&makeup.briefs)
}

/// Problems with permanent records cited by an article, checked against the
/// newsroom's mirrors before the article can be published.
pub(crate) fn pointer_problems(
    store: &Store,
    label: &str,
    article: &Article,
    tool: &'static str,
) -> Vec<Problem> {
    let mut problems = Vec::new();
    for citation in article.citations() {
        let descriptor = Ref::new(citation)
            .and_then(|reference| store.read(&reference))
            .map_err(|error| error.to_string())
            .and_then(|bytes| handover::SourceDescriptor::parse(&bytes));
        match descriptor {
            Ok(descriptor) => {
                if let Some(pointer) = &descriptor.pointer
                    && let Err(problem) = Ref::new(&descriptor.file)
                        .and_then(|copy| store.read(&copy))
                        .map_err(|error| error.to_string())
                        .and_then(|copy| {
                            crate::pointers::resolve_copy(store.root(), pointer, &copy)
                        })
                {
                    problems.push(Problem::Tool { tool, text: format!(
                        "{label} cites {}, whose {} does not resolve: {problem}; hold the story or return it to reporting",
                        descriptor.description,
                        pointer.token(),
                    ) });
                }
            }
            Err(problem) => problems.push(Problem::Tool {
                tool,
                text: format!("{label}: {citation}: {problem}"),
            }),
        }
    }
    problems
}

/// The stories and briefs among `slugs` whose entering findings list a
/// material finding.
fn material(
    day: &Day,
    active: &ActiveDay,
    slugs: impl IntoIterator<Item = Slug>,
) -> Result<BTreeSet<Slug>> {
    let mut found = BTreeSet::new();
    for slug in slugs {
        if lists_material(day, active, slug.as_str())? {
            found.insert(slug);
        }
    }
    Ok(found)
}

/// The problem with each story or brief a finish's makeup places whose
/// findings list a material finding and which that finish did not revise:
/// only a revision sends it to the closing check, which reads the repair.
fn unrepaired_problems(makeup: &Makeup, material: &BTreeSet<Slug>, finish: &Path) -> Vec<Problem> {
    on_the_page(makeup)
        .filter(|slug| material.contains(*slug))
        .filter(|slug| {
            !finish
                .join("articles")
                .join(slug.as_str())
                .join("article.json")
                .is_file()
        })
        .map(|slug| {
            Problem::Tool { tool: "make_up", text: format!(
                "makeup.json places \"{slug}\", whose findings list a material finding, without revising it; revise it so the closing check reads the repair, or hold it"
            ) }
        })
        .collect()
}

/// Checks only the articles placed on the page, taking a finish's revision
/// when it has one and otherwise the article supplied to the task.
fn placed_pointer_problems(
    store: &Store,
    current: &BTreeMap<Slug, PathBuf>,
    makeup: &Makeup,
    finish: Option<&Path>,
) -> Vec<Problem> {
    let tool = "revise_article";
    let mut problems = Vec::new();
    for slug in on_the_page(makeup) {
        let revision = finish
            .map(|output| {
                output
                    .join("articles")
                    .join(slug.as_str())
                    .join("article.json")
            })
            .filter(|path| path.is_file());
        let Some(path) = revision.as_ref().or_else(|| current.get(slug)) else {
            problems.push(Problem::Tool {
                tool,
                text: format!("the article for {slug} is missing"),
            });
            continue;
        };
        let article = fs::read(path)
            .map_err(|error| format!("cannot read {}: {error}", path.display()))
            .and_then(|bytes| Article::parse(&bytes));
        match article {
            Ok(article) => problems.extend(pointer_problems(store, slug.as_str(), &article, tool)),
            Err(problem) => problems.push(Problem::Tool {
                tool,
                text: format!("{slug}: {problem}"),
            }),
        }
    }
    problems
}

/// Seals the edition a makeup describes as the candidate `name`, from the
/// articles as the finish whose output is `finish` left them, and keeps what
/// the makeup holds for tomorrow.
fn seal(
    day: &Day,
    active: &ActiveDay,
    observed: &Observed,
    finish: &Path,
    makeup: &Makeup,
    name: &str,
) -> Result<Sealed> {
    let store = day.newsroom.store();
    let articles = finals(day, active, finish, makeup)?;
    let snapshot = day.at(&observed.output).join("snapshot.md");
    let corrections = corrections_to_press(day, active)?;
    let edition = edition(day, active, &snapshot, makeup, &articles, &corrections)?;
    let corrected = corrections
        .iter()
        .map(|(notice, article, _, _)| {
            let bytes = fs::read(day.at(article))
                .context(|| format!("cannot read the correction of {notice}"))?;
            Ok((notice.to_string(), bytes))
        })
        .collect::<Result<BTreeMap<_, _>>>()?;
    let selection = candidate::record_edition_named(store, name, &edition, &articles, &corrected)?;
    hold(day, active, makeup, &articles, &observed.sources)?;
    candidate::sealed_edition(store, &selection)
}

/// A correction made today, as the record holds it: the notice, the
/// corrected article, the sources it cites and the public notice.
type Correction<'a> = (&'a str, &'a Ref, &'a [Ref], &'a str);

/// The day's corrections whose findings list no material finding. A
/// corrected page whose findings list one stays off the edition and its
/// notice stays pending, so a later day's correction takes it up with those
/// findings beside it.
fn corrections_to_press<'a>(day: &Day, active: &'a ActiveDay) -> Result<Vec<Correction<'a>>> {
    let store = day.newsroom.store();
    let mut pressed = Vec::new();
    for correction in active.corrections() {
        let story = corrections::queued(store, correction.0)?.story_id;
        match entering_findings(day, active, story.as_str()) {
            Some(file) if lists_material(day, active, story.as_str())? => {
                let bytes =
                    fs::read(&file).context(|| format!("cannot read {}", file.display()))?;
                store.replace(&corrections::held_findings(correction.0)?, &bytes)?;
            }
            _ => pressed.push(correction),
        }
    }
    Ok(pressed)
}

/// The make-up's filing: the note and the makeup, and no revision.
const MAKE_UP: Filing = Filing {
    write: "finish.md",
    tools: &["make_up"],
    shapes: &[FINISH, MAKEUP],
};

/// The make-up's task.
const MAKE_UP_TASK: &str = "desk-make-up";

/// The problem with a revision filed in the make-up.
const NO_REVISION: &str = "this finish makes up the edition only; the closing check read the text that will be published, so file no revision under articles/";

/// What the acceptance judges a make-up against.
struct MakingUp {
    store: Store,
    current: BTreeMap<Slug, PathBuf>,
    /// The day's stories and briefs.
    articles: Vec<Slug>,
    /// What the closing check held.
    held: Vec<Slug>,
    /// The makeup of the finish the closing check followed.
    earlier: Makeup,
    /// The stories and briefs that finish revised, placed or held.
    revisions: Vec<Slug>,
    /// The stories and briefs whose findings list a material finding that
    /// the closing check did not read repaired.
    unrepaired: BTreeSet<Slug>,
}

/// The desk's make-up after the closing check held a story or brief: it
/// holds what the closing check held, places nothing the earlier finish
/// neither placed nor held, revises nothing, and seals its own candidate.
pub fn run_make_up(day: &mut Day) -> Result<Step> {
    let work = Work::MakeUp;
    let active = day.newsroom.active()?.clone();
    let observed = need(active.observed(), &work, "the observer's budget")?;
    let (findings, held) = need(active.closing(), &work, "the closing check")?;
    let (note, decision) = need(
        active.round_makeup(),
        &work,
        "the finish that made up the edition",
    )?;
    let FinishOutcome::Makeup {
        makeup: earlier_makeup,
        ..
    } = decision
    else {
        return Err(Error::new(format!(
            "{work} needs a finish that made up the edition"
        )));
    };
    let earlier_output = output_of(day, note);
    let bytes =
        fs::read(day.at(earlier_makeup)).context(|| format!("cannot read {earlier_makeup}"))?;
    let earlier: Makeup =
        crate::json::parse(&bytes, earlier_makeup.as_str()).map_err(Error::new)?;
    let index = task_dir(&day.date, super::closing::TASK)?.join("edition.json")?;
    let inputs = Inputs::default()
        .path("closing findings", &output_of(day, findings))
        .path(super::closing::REVISIONS, &day.at(&index))
        .path("finishing note", &day.at(note))
        .path("makeup", &day.at(earlier_makeup));
    let revisions = revised(&earlier_output).map_err(Error::new)?;
    let mut current = current_articles(day, &active);
    for slug in &revisions {
        current.insert(
            slug.clone(),
            earlier_output
                .join("articles")
                .join(slug.as_str())
                .join("article.json"),
        );
    }
    let articles: Vec<Slug> = active
        .stories()
        .into_iter()
        .chain(active.briefs())
        .collect();
    let closing = day.at(findings);
    let unrepaired = material(
        day,
        &active,
        articles
            .iter()
            .filter(|slug| !closing.join(format!("{slug}.md")).is_file())
            .cloned(),
    )?;
    let judging = MakingUp {
        store: day.newsroom.store().clone(),
        current,
        articles,
        held: held.to_vec(),
        revisions,
        earlier,
        unrepaired,
    };
    let handed = run_task(
        day,
        Role::Desk,
        MAKE_UP_TASK,
        &inputs,
        &MAKE_UP,
        Some(ToolShift {
            kind: ShiftKind::Finish,
            story: None,
            long_view: judging.earlier.long_view.clone(),
        }),
        |output| accept_make_up(output, &judging),
    )?;
    let (output, makeup) = match handed {
        Handed::Failed(_) => return Ok(Step::Completed),
        Handed::Accepted { output, value } => (output, value),
    };
    let note = day.reference(&output.join("finish.md"))?;
    release(day, &judging.earlier, &makeup)?;
    let name = format!("edition-{}-make-up", day.date);
    let candidate = seal(day, &active, &observed, &earlier_output, &makeup, &name)?;
    let decision = FinishOutcome::Makeup {
        makeup: day.reference(&output.join("makeup.json"))?,
        candidate,
        held: makeup.held.clone(),
        revised: Vec::new(),
    };
    complete(day, &work, Done::Finish { note, decision })
}

/// Every problem with a make-up: the note, any revision, the makeup's
/// placement, what the closing check held, what the earlier makeup did not
/// place or hold, and commission files.
fn accept_make_up(output: &Path, judging: &MakingUp) -> std::result::Result<Makeup, Vec<Problem>> {
    let mut problems = Vec::new();
    if let Err(problem) = handover::prose(&output.join("finish.md"), "finish.md") {
        problems.push(MAKE_UP.broke(Rule::Prose, problem));
    }
    if fs::read_dir(output.join("articles")).is_ok_and(|mut entries| entries.next().is_some()) {
        problems.push(Problem::Tool {
            tool: "revise_article",
            text: NO_REVISION.to_string(),
        });
    }
    let path = output.join("makeup.json");
    if !path.exists() {
        problems.push(Problem::Tool {
            tool: "make_up",
            text: "makeup.json is missing; file it with the make_up tool".into(),
        });
        return Err(problems);
    }
    let makeup: Makeup = match fs::read(&path)
        .map_err(|error| format!("makeup.json cannot be read: {error}"))
        .and_then(|bytes| crate::json::parse(&bytes, "makeup.json"))
    {
        Ok(makeup) => makeup,
        Err(problem) => {
            problems.push(Problem::Tool {
                tool: "make_up",
                text: problem,
            });
            return Err(problems);
        }
    };
    problems.extend(makeup.check(&judging.articles));
    problems.extend(makeup.empty_place(judging.earlier.long_view.as_ref()));
    problems.extend(placed_pointer_problems(
        &judging.store,
        &judging.current,
        &makeup,
        None,
    ));
    for slug in &judging.held {
        if !makeup.held.contains(slug) {
            problems.push(Problem::Tool {
                tool: "make_up",
                text: format!(
                    "makeup.json places \"{slug}\", which the closing check held; hold it"
                ),
            });
        }
    }
    let earlier = &judging.earlier;
    for slug in on_the_page(&makeup).filter(|slug| !judging.held.contains(slug)) {
        if earlier.held.contains(slug) {
            if judging.revisions.contains(slug) {
                problems.push(Problem::Tool { tool: "make_up", text: format!(
                    "makeup.json places \"{slug}\", which the finish revised and held, so standards never read the revision; hold it"
                ) });
            } else if judging.unrepaired.contains(slug) {
                problems.push(Problem::Tool { tool: "make_up", text: format!(
                    "makeup.json places \"{slug}\", whose findings list a material finding no revision has repaired; hold it"
                ) });
            }
        } else if !on_the_page(earlier).any(|placed| placed == slug) {
            problems.push(Problem::Tool { tool: "make_up", text: format!(
                "makeup.json places \"{slug}\", which the earlier makeup neither placed nor held"
            ) });
        }
    }
    problems.extend(commissions_beside_makeup(output, false));
    if problems.is_empty() {
        Ok(makeup)
    } else {
        Err(problems)
    }
}

/// Removes from `days/<date>/held/` each story or brief the earlier makeup
/// held and the make-up does not, so tomorrow's budget does not take up a
/// story already published.
fn release(day: &Day, earlier: &Makeup, makeup: &Makeup) -> Result<()> {
    release_from(&day.at(&day_dir(&day.date)?.join("held")?), earlier, makeup)
}

/// Removes from `held` the folder of each story or brief the earlier makeup
/// held and the make-up does not, and `held` itself once it is empty.
fn release_from(held: &Path, earlier: &Makeup, makeup: &Makeup) -> Result<()> {
    for slug in earlier
        .held
        .iter()
        .filter(|slug| !makeup.held.contains(slug))
    {
        let folder = held.join(slug.as_str());
        match fs::remove_dir_all(&folder) {
            Ok(()) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => {
                return Err(Error::new(format!(
                    "cannot release {}: {error}",
                    folder.display()
                )));
            }
        }
    }
    // An emptied folder holds nothing for tomorrow; one still holding a
    // story stays.
    let _ = fs::remove_dir(held);
    Ok(())
}

/// Every problem with a finish: the note, each revised article, and the
/// makeup or the returns, judged together.
fn accept(output: &Path, judging: &Judging) -> std::result::Result<Finished, Vec<Problem>> {
    let filing = if judging.round == Round::First {
        &FIRST
    } else {
        &SECOND
    };
    let mut problems = Vec::new();
    if let Err(problem) = handover::prose(&output.join("finish.md"), "finish.md") {
        problems.push(filing.broke(Rule::Prose, problem));
    }
    match revised(output) {
        Ok(slugs) => {
            for slug in slugs {
                if let Err(problem) = check_revision(output, judging, &slug) {
                    problems.push(problem);
                }
            }
        }
        Err(problem) => problems.push(Problem::Tool {
            tool: "revise_article",
            text: problem,
        }),
    }
    let finished = match decision(output, judging) {
        Ok(finished) => Some(finished),
        Err(more) => {
            problems.extend(more);
            None
        }
    };
    match finished {
        Some(finished) if problems.is_empty() => Ok(finished),
        _ => Err(problems),
    }
}

fn check_revision(
    output: &Path,
    judging: &Judging,
    slug: &Slug,
) -> std::result::Result<(), Problem> {
    let story = StoryId::of(&judging.date, slug);
    let directory = output.join("articles").join(slug.as_str());
    let result = if judging.stories.contains(slug) {
        render_article(
            &judging.store,
            &directory,
            &story,
            &judging.base_url,
            "revise_article",
        )
        .map_err(|problem| format!("articles/{slug}: {problem}"))
    } else if judging.briefs.contains(slug) {
        let label = format!("articles/{slug}/article.json");
        check_brief(
            &judging.store,
            &directory.join("article.json"),
            &label,
            &story,
            &judging.base_url,
            "revise_article",
        )
    } else {
        Err(format!(
            "articles/{slug}/ names neither a story nor a brief of the day"
        ))
    };
    result.map_err(|text| Problem::Tool {
        tool: "revise_article",
        text,
    })
}

/// The makeup or the returns, with every problem of the one filed.
fn decision(output: &Path, judging: &Judging) -> std::result::Result<Finished, Vec<Problem>> {
    let makeup = output.join("makeup.json");
    let returns = output.join("returns.json");
    match (makeup.exists(), returns.exists()) {
        (true, true) => Err(vec![Problem::Tool { tool: "make_up", text: "file makeup.json or returns.json, not both".into() }]),
        (false, true) if judging.round == Round::Second => {
            Err(vec![Problem::Tool { tool: "return_work", text: "the second finish makes up the edition".into() }])
        }
        (false, true) => accept_returns(output, judging, &returns),
        (true, false) => {
            let bytes = fs::read(&makeup)
                .map_err(|error| vec![Problem::Tool { tool: "make_up", text: format!("makeup.json cannot be read: {error}") }])?;
            let parsed: Makeup = crate::json::parse(&bytes, "makeup.json").map_err(|text| vec![Problem::Tool { tool: "make_up", text }])?;
            let articles: Vec<Slug> = judging
                .stories
                .iter()
                .chain(&judging.briefs)
                .cloned()
                .collect();
            let mut problems = parsed.check(&articles);
            problems.extend(parsed.empty_place(judging.long_view.as_ref()));
            problems.extend(placed_pointer_problems(
                &judging.store,
                &judging.current,
                &parsed,
                Some(output),
            ));
            problems.extend(unrepaired_problems(&parsed, &judging.material, output));
            problems.extend(commissions_beside_makeup(
                output,
                judging.round == Round::First,
            ));
            if problems.is_empty() {
                Ok(Finished::Makeup(parsed))
            } else {
                Err(problems)
            }
        }
        (false, false) if judging.round == Round::First => Err(vec![
            Problem::Tool { tool: "make_up", text: "the finish files neither makeup.json nor returns.json; make up the edition with the make_up tool, or return work with the return_work tool".into() },
        ]),
        (false, false) => Err(vec![
            Problem::Tool { tool: "make_up", text: "makeup.json is missing; file it with the make_up tool".into() },
        ]),
    }
}

/// The directories a finish files new commissions in.
const COMMISSIONS: [&str; 3] = ["assignments", "budget-stories", "briefs"];

/// The problem with a long-view commission in a finish's output, filed
/// through `tool`: only the news conference commissions the long view.
fn long_view_commissioned(output: &Path, tool: &'static str) -> Vec<Problem> {
    let Ok(entries) = fs::read_dir(output.join("long-view")) else {
        return Vec::new();
    };
    let mut files: Vec<String> = entries
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|name| name.ends_with(".md"))
        .map(|name| format!("long-view/{name}"))
        .collect();
    if files.is_empty() {
        return Vec::new();
    }
    files.sort();
    vec![Problem::Tool {
        tool,
        text: format!(
            "{} would commission a long view, which only the news conference commissions; remove it, and place any of the day's full stories as the long view",
            files.join(", ")
        ),
    }]
}

/// The problem with commission files beside a makeup, which publishes the
/// edition and commissions nothing, when there are any. `can_return` says
/// whether the finish may return work instead.
pub(crate) fn commissions_beside_makeup(output: &Path, can_return: bool) -> Vec<Problem> {
    let mut problems = long_view_commissioned(output, "make_up");
    let mut files = Vec::new();
    for directory in COMMISSIONS {
        let Ok(entries) = fs::read_dir(output.join(directory)) else {
            continue;
        };
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.ends_with(".md") {
                files.push(format!("{directory}/{name}"));
            }
        }
    }
    if files.is_empty() {
        return problems;
    }
    files.sort();
    let them = if files.len() == 1 { "it" } else { "them" };
    let mut problem = format!(
        "a makeup commissions nothing, so {} would be dropped; remove {them}",
        files.join(", "),
    );
    if can_return {
        problem.push_str(&format!(
            ", or return work with the return_work tool to commission {them}"
        ));
    }
    problems.push(Problem::Tool {
        tool: "make_up",
        text: problem,
    });
    problems
}

/// What returns are judged against: the day's stories, briefs and
/// assignments.
pub(crate) struct Commissioned<'a> {
    pub stories: &'a [Slug],
    pub briefs: &'a [Slug],
    pub assignments: &'a [Slug],
}

/// The commissions a finish filed beside its returns, by directory.
#[derive(Debug, Default)]
pub(crate) struct NewCommissions {
    pub assignments: Vec<Slug>,
    pub budget_stories: Vec<Slug>,
    pub briefs: Vec<Slug>,
}

/// The new commissions in a finish's output, with every problem in them and
/// in `returns`, judged as the acceptance judges them: a commission must be
/// a prose file with a slug for a name, new today, and in one directory; a
/// return must name work that exists, counting the new commissions.
pub(crate) fn judge_returns(
    output: &Path,
    returns: &Returns,
    day: &Commissioned,
) -> (NewCommissions, Vec<Problem>) {
    let mut problems = long_view_commissioned(output, "return_work");
    let mut new: BTreeMap<Slug, &str> = BTreeMap::new();
    let mut found = Vec::new();
    for directory in COMMISSIONS {
        let slugs = match commissions(output, directory, &FIRST) {
            Ok(slugs) => slugs,
            Err(more) => {
                problems.extend(more);
                Vec::new()
            }
        };
        for slug in &slugs {
            if day.stories.contains(slug) || day.briefs.contains(slug) {
                problems.push(FIRST.broke(
                    Rule::CommissionedOnce,
                    format!("\"{slug}\" is already commissioned today"),
                ));
            }
            if let Some(first) = new.insert(slug.clone(), directory) {
                problems.push(FIRST.broke(
                    Rule::CommissionedOnce,
                    format!("\"{slug}\" is commissioned in both {first}/ and {directory}/"),
                ));
            }
        }
        found.push(slugs);
    }
    let briefs = found.pop().unwrap_or_default();
    let budget_stories = found.pop().unwrap_or_default();
    let assignments = found.pop().unwrap_or_default();
    let eligible: Vec<Slug> = day
        .assignments
        .iter()
        .chain(&assignments)
        .cloned()
        .collect();
    let writable: Vec<Slug> = day.stories.iter().chain(&budget_stories).cloned().collect();
    let all_briefs: Vec<Slug> = day.briefs.iter().chain(&briefs).cloned().collect();
    problems.extend(returns.check(&Returnable {
        assignments: &eligible,
        stories: &writable,
        briefs: &all_briefs,
    }));
    (
        NewCommissions {
            assignments,
            budget_stories,
            briefs,
        },
        problems,
    )
}

/// The returns the desk named, with the returns its new commissions imply
/// added, so the desk names only returns of work that already existed.
fn accept_returns(
    output: &Path,
    judging: &Judging,
    returns: &Path,
) -> std::result::Result<Finished, Vec<Problem>> {
    let bytes = fs::read(returns).map_err(|error| {
        vec![Problem::Tool {
            tool: "return_work",
            text: format!("returns.json cannot be read: {error}"),
        }]
    })?;
    let parsed: Returns = crate::json::parse(&bytes, "returns.json").map_err(|text| {
        vec![Problem::Tool {
            tool: "return_work",
            text,
        }]
    })?;
    let (
        NewCommissions {
            assignments: added,
            budget_stories: written,
            briefs: new_briefs,
        },
        mut problems,
    ) = judge_returns(
        output,
        &parsed,
        &Commissioned {
            stories: &judging.stories,
            briefs: &judging.briefs,
            assignments: &judging.assignments,
        },
    );
    let mut combined = parsed.returns;
    let implied = added
        .iter()
        .map(|slug| (Shift::Report, slug.to_string()))
        .chain(written.iter().map(|slug| (Shift::Write, slug.to_string())))
        .chain(
            new_briefs
                .first()
                .map(|_| (Shift::Write, "briefs".to_string())),
        );
    for (shift, story) in implied {
        if !combined
            .iter()
            .any(|item| item.shift == shift && item.story == story)
        {
            combined.push(Return { shift, story });
        }
    }
    if combined.is_empty() {
        problems.push(Problem::Tool {
            tool: "return_work",
            text: "returns.json returns nothing and the finish commissions nothing".into(),
        });
    }
    if !problems.is_empty() {
        return Err(problems);
    }
    Ok(Finished::Returns {
        returns: combined,
        assignments: added,
        budget_stories: written,
        briefs: new_briefs,
    })
}

/// The slugs of the articles a finish changed, from `articles/<slug>/`.
fn revised(output: &Path) -> std::result::Result<Vec<Slug>, String> {
    let directory = output.join("articles");
    let entries = match fs::read_dir(&directory) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(format!("cannot read articles/: {error}")),
    };
    let mut slugs = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|error| format!("cannot read articles/: {error}"))?;
        let name = entry
            .file_name()
            .into_string()
            .map_err(|_| "a name in articles/ is not UTF-8".to_string())?;
        let slug = Slug::new(&name).map_err(|problem| format!("articles/{name}: {problem}"))?;
        slugs.push(slug);
    }
    slugs.sort();
    Ok(slugs)
}

/// Each story's and brief's current article before the desk starts its task.
fn current_articles(day: &Day, active: &ActiveDay) -> BTreeMap<Slug, PathBuf> {
    active
        .stories()
        .into_iter()
        .filter_map(|slug| current_story(day, active, &slug).map(|(path, _)| (slug, path)))
        .chain(
            active
                .briefs()
                .into_iter()
                .filter_map(|slug| current_brief(day, active, &slug).map(|path| (slug, path))),
        )
        .collect()
}

/// The final article of every story and brief the makeup names: the
/// finish's own revision when it filed one, otherwise the current version.
fn finals(
    day: &Day,
    active: &ActiveDay,
    output: &Path,
    makeup: &Makeup,
) -> Result<BTreeMap<Slug, Vec<u8>>> {
    let briefs = active.briefs();
    let mut articles = BTreeMap::new();
    let placed = std::iter::once(&makeup.lead)
        .chain(&makeup.talker)
        .chain(&makeup.long_view)
        .chain(&makeup.stories)
        .chain(&makeup.briefs)
        .chain(&makeup.held);
    for slug in placed {
        let revised = output
            .join("articles")
            .join(slug.as_str())
            .join("article.json");
        let current = if briefs.contains(slug) {
            current_brief(day, active, slug)
        } else {
            current_story(day, active, slug).map(|(article, _)| article)
        };
        let path = if revised.is_file() {
            Some(revised)
        } else {
            current
        };
        if let Some(path) = path {
            let bytes = fs::read(&path).context(|| format!("cannot read {}", path.display()))?;
            articles.insert(slug.clone(), bytes);
        }
    }
    Ok(articles)
}

fn placed(day: &Day, slug: &Slug, articles: &BTreeMap<Slug, Vec<u8>>) -> Result<Placed> {
    let bytes = articles
        .get(slug)
        .ok_or_else(|| Error::new(format!("the article for {slug} is missing")))?;
    Ok(Placed {
        slug: slug.clone(),
        story: StoryId::of(&day.date, slug),
        article: Ref::new("unrecorded.json")?,
        article_sha256: String::new(),
        sources: citations(bytes)?,
    })
}

fn citations(bytes: &[u8]) -> Result<Vec<Ref>> {
    Article::parse(bytes)
        .map_err(Error::new)?
        .citations()
        .into_iter()
        .map(Ref::new)
        .collect()
}

/// The dated edition the makeup describes, with the snapshot and the
/// corrections going to press. The snapshot's table prints without the
/// observer's line when standards' findings on the line list a material
/// finding, since no shift revises the line.
fn edition(
    day: &Day,
    active: &ActiveDay,
    snapshot: &Path,
    makeup: &Makeup,
    articles: &BTreeMap<Slug, Vec<u8>>,
    pressed: &[Correction<'_>],
) -> Result<Edition> {
    let store = day.newsroom.store();
    let snapshot = match active
        .collected()
        .and_then(|collected| collected.statistics)
    {
        Some(current) => {
            let text =
                fs::read_to_string(snapshot).context(|| "cannot read snapshot.md".to_string())?;
            let line = if lists_material(day, active, SNAPSHOT_FINDINGS)? {
                String::new()
            } else {
                snapshot_line(&text)
            };
            Some(Snapshot {
                line,
                current,
                previous: statistics::previous_statistics(store, &day.date)?,
            })
        }
        None => None,
    };
    let mut corrections = Vec::new();
    for (notice, _, sources, text) in pressed {
        corrections.push(Corrected {
            notice_id: notice.to_string(),
            story: corrections::queued(store, notice)?.story_id,
            article: Ref::new("unrecorded.json")?,
            article_sha256: String::new(),
            sources: sources.to_vec(),
            notice: text.to_string(),
        });
    }
    Ok(Edition {
        date: day.date,
        lead: placed(day, &makeup.lead, articles)?,
        talker: makeup
            .talker
            .as_ref()
            .map(|slug| placed(day, slug, articles))
            .transpose()?,
        long_view: makeup
            .long_view
            .as_ref()
            .map(|slug| placed(day, slug, articles))
            .transpose()?,
        stories: makeup
            .stories
            .iter()
            .map(|slug| placed(day, slug, articles))
            .collect::<Result<_>>()?,
        briefs: makeup
            .briefs
            .iter()
            .map(|slug| placed(day, slug, articles))
            .collect::<Result<_>>()?,
        snapshot,
        corrections,
    })
}

/// The observer's line for the snapshot: the first nonblank line of
/// `snapshot.md` that is neither a heading nor a source line, since the page
/// prints its own.
fn snapshot_line(text: &str) -> String {
    text.lines()
        .map(str::trim)
        .find(|line| {
            let bare = line
                .trim_start_matches(['*', '_', '>', '-', ' '])
                .to_ascii_lowercase();
            !line.is_empty()
                && !line.starts_with('#')
                && !bare.starts_with("source:")
                && !bare.starts_with("sources:")
        })
        .unwrap_or_default()
        .to_string()
}

/// Keeps each held story's or brief's commission, latest reporting, latest
/// article and the held sources behind it in `days/<date>/held/<slug>/` for
/// tomorrow's budget. The sources are the reporting's, or the observer's
/// `budgeted` sources for work written from the budget; `sources.json` lists
/// their descriptors by their paths within the newsroom. `roles.json` names
/// the reporter and writer whose work the story carries.
fn hold(
    day: &Day,
    active: &ActiveDay,
    makeup: &Makeup,
    articles: &BTreeMap<Slug, Vec<u8>>,
    budgeted: &[Ref],
) -> Result<()> {
    let store = day.newsroom.store();
    for slug in &makeup.held {
        let held = day_dir(&day.date)?.join(&format!("held/{slug}"))?;
        let mut files: Vec<(&str, PathBuf)> = Vec::new();
        match commission(day, active, slug) {
            Some(("assignment", file)) => files.push(("assignment.md", file)),
            Some((LONG_VIEW_COMMISSION, file)) => files.push(("long-view.md", file)),
            Some(("brief", file)) => files.push(("brief.md", file)),
            Some((_, file)) => files.push(("budget-story.md", file)),
            None => return Err(Error::new(format!("{slug} has no commission"))),
        }
        let reporting = active.latest_reporting(slug);
        if let Some(reporting) = &reporting {
            files.push(("reporting.md", day.at(&reporting.reporting)));
        }
        for (name, file) in files {
            let bytes = fs::read(&file).context(|| format!("cannot read {}", file.display()))?;
            store.replace(&held.join(name)?, &bytes)?;
        }
        let sources = reporting.map_or_else(|| budgeted.to_vec(), |reporting| reporting.sources);
        store.replace(
            &held.join("sources.json")?,
            &crate::json::to_bytes(&sources),
        )?;
        let mut roles = story_roles(day, active, slug, active.briefs().contains(slug))?;
        roles.retain(|role, _| matches!(role, Role::Reporter | Role::Writer));
        store.replace_json(&held.join("roles.json")?, &roles)?;
        if let Some(bytes) = articles.get(slug) {
            store.replace(&held.join("article.json")?, bytes)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::handover::{Pointer, SourceDescriptor};
    use crate::test_support::mirror_with_file;

    fn pointed_article(store: &Store, commit: &str, path: &str) -> Article {
        store
            .write_once(&Ref::new("evidence/held/guide").unwrap(), b"text\n")
            .unwrap();
        store
            .write_json_once(
                &Ref::new("evidence/sources/x.json").unwrap(),
                &SourceDescriptor {
                    public_url: "https://example.org/guide".into(),
                    captured_at: "2026-10-25T00:00:00Z".into(),
                    description: "The guide".into(),
                    file: "evidence/held/guide".into(),
                    revision: None,
                    pointer: Some(Pointer::File {
                        repository: "rad:zMirror".into(),
                        commit: commit.into(),
                        path: path.into(),
                    }),
                },
            )
            .unwrap();
        Article::parse(
            br#"{"title":"The guide","standfirst":"A hypothetical guide.","body":[{"type":"paragraph","text":"The guide describes the service.","citations":["evidence/sources/x.json"]}]}"#,
        )
        .unwrap()
    }

    fn texts(problems: Vec<Problem>) -> Vec<String> {
        problems
            .into_iter()
            .map(|problem| {
                match &problem {
                    Problem::Rule { rule, .. } => assert!(FIRST.states(*rule), "{problem:?}"),
                    Problem::Tool { tool, .. } => assert!(
                        ["make_up", "return_work", "revise_article"].contains(tool),
                        "{problem:?}"
                    ),
                    Problem::Other(_) => panic!("{problem:?}"),
                }
                problem.text().to_string()
            })
            .collect()
    }

    #[test]
    fn every_finish_problem_names_its_rule_or_filing_tool() {
        for round in [Round::First, Round::Second] {
            for (makeup, returns, tool) in [
                (None, None, "make_up"),
                (Some("{}"), Some("{}"), "make_up"),
                (Some("bad json"), None, "make_up"),
                (
                    Some(r#"{"lead":"unknown","stories":[],"briefs":[],"held":[]}"#),
                    None,
                    "make_up",
                ),
                (None, Some("bad json"), "return_work"),
                (None, Some(r#"{"returns":[]}"#), "return_work"),
                (
                    None,
                    Some(r#"{"returns":[{"shift":"write","story":"unknown"}]}"#),
                    "return_work",
                ),
            ] {
                let dir = tempfile::tempdir().unwrap();
                let judging = judging(dir.path(), round);
                let output = dir.path().join("finish");
                write(&output, "finish.md", "The finish.");
                if let Some(text) = makeup {
                    write(&output, "makeup.json", text);
                }
                if let Some(text) = returns {
                    write(&output, "returns.json", text);
                }
                let problems = accept(&output, &judging).err().unwrap();
                assert!(!problems.is_empty());
                assert!(problems.iter().any(|problem| matches!(problem, Problem::Tool { tool: found, .. } if *found == tool)), "{problems:?}");
                texts(problems);
            }
        }
        let dir = tempfile::tempdir().unwrap();
        let judging = judging(dir.path(), Round::First);
        let output = dir.path().join("finish");
        write(&output, "returns.json", r#"{"returns":[]}"#);
        for (file, text, rule) in [
            (
                "assignments/client-arrives.md",
                "Already here.",
                Rule::CommissionedOnce,
            ),
            ("assignments/Bad Slug.md", "A commission.", Rule::Slug),
            ("assignments/late-release.md", " ", Rule::Prose),
        ] {
            write(&output, "finish.md", "The finish.");
            write(&output, file, text);
            let problems = accept(&output, &judging).err().unwrap();
            assert!(
                problems.iter().any(
                    |problem| matches!(problem, Problem::Rule { rule: found, .. } if *found == rule)
                ),
                "{problems:?}"
            );
            texts(problems);
            fs::remove_dir_all(output.join("assignments")).unwrap();
        }
        write(&output, "finish.md", " ");
        let problems = accept(&output, &judging).err().unwrap();
        assert!(problems.iter().any(|problem| matches!(
            problem,
            Problem::Rule {
                rule: Rule::Prose,
                ..
            }
        )));
        texts(problems);
        for name in ["unknown", "client-arrives", "cache-rules"] {
            fs::create_dir_all(output.join("articles").join(name)).unwrap();
            let problem = check_revision(&output, &judging, &slug(name)).unwrap_err();
            assert!(
                matches!(
                    problem,
                    Problem::Tool {
                        tool: "revise_article",
                        ..
                    }
                ),
                "{problem:?}"
            );
        }
        write(&output, "articles/Bad Slug/article.json", "{}");
        let problems = accept(&output, &judging).err().unwrap();
        assert!(problems.iter().any(|problem| matches!(
            problem,
            Problem::Tool {
                tool: "revise_article",
                ..
            }
        )));
        texts(problems);
    }

    #[test]
    fn each_finish_accepts_the_filing_it_describes() {
        for (round, filing) in [(Round::First, &FIRST), (Round::Second, &SECOND)] {
            let dir = tempfile::tempdir().unwrap();
            let judging = judging(dir.path(), round);
            let section = filing.section();
            assert!(section.contains("## makeup.json"));
            let note = section
                .split("## finish.md\n\n")
                .nth(1)
                .unwrap()
                .split("\n\nRules:")
                .next()
                .unwrap();
            let output = dir.path().join("finish");
            write(&output, "finish.md", note);
            write(
                &output,
                "makeup.json",
                r#"{"lead":"client-arrives","stories":[],"briefs":["cache-rules"],"held":[]}"#,
            );
            assert!(accept(&output, &judging).is_ok());
            if round == Round::First {
                fs::remove_file(output.join("makeup.json")).unwrap();
                write(&output, "returns.json", r#"{"returns":[]}"#);
                for (index, shape) in filing
                    .shapes
                    .iter()
                    .filter(|shape| shape.file.ends_with("<slug>.md"))
                    .enumerate()
                {
                    write(
                        &output,
                        &shape.file.replace("<slug>", &format!("new-story-{index}")),
                        shape.holds,
                    );
                }
                assert!(accept(&output, &judging).is_ok());
            }
        }
        let dir = tempfile::tempdir().unwrap();
        let judging = making_up(dir.path());
        let output = dir.path().join("finish");
        write(&output, "finish.md", MAKE_UP.shapes[0].holds);
        write(
            &output,
            "makeup.json",
            r#"{"lead":"cache-rules","stories":[],"briefs":[],"held":["client-arrives","registration-delay"],"folded":["late-release"]}"#,
        );
        assert!(accept_make_up(&output, &judging).is_ok());
    }

    #[test]
    fn unreadable_decisions_name_the_tool_that_files_them() {
        for (file, tool) in [("makeup.json", "make_up"), ("returns.json", "return_work")] {
            let dir = tempfile::tempdir().unwrap();
            let judging = judging(dir.path(), Round::First);
            let output = dir.path().join("finish");
            write(&output, "finish.md", "The finish.");
            fs::create_dir(output.join(file)).unwrap();
            let problems = accept(&output, &judging).err().unwrap();
            assert!(
                matches!(problems.as_slice(), [Problem::Tool { tool: found, .. }] if *found == tool),
                "{problems:?}"
            );
        }
        for makeup in [None, Some("bad json"), Some("{}")] {
            let dir = tempfile::tempdir().unwrap();
            let judging = making_up(dir.path());
            let output = dir.path().join("finish");
            write(&output, "finish.md", "The finish.");
            if let Some(text) = makeup {
                write(&output, "makeup.json", text);
            }
            let problems = accept_make_up(&output, &judging).unwrap_err();
            assert!(!problems.is_empty());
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
        let dir = tempfile::tempdir().unwrap();
        let judging = making_up(dir.path());
        let output = dir.path().join("finish");
        write(&output, "finish.md", " ");
        fs::create_dir(output.join("makeup.json")).unwrap();
        let problems = accept_make_up(&output, &judging).unwrap_err();
        assert!(
            matches!(
                problems.as_slice(),
                [
                    Problem::Rule {
                        rule: Rule::Prose,
                        ..
                    },
                    Problem::Tool {
                        tool: "make_up",
                        ..
                    }
                ]
            ),
            "{problems:?}"
        );
    }

    #[test]
    fn a_cited_file_pointer_must_resolve_in_the_mirror() {
        let (dir, commit) = mirror_with_file("README.md");
        let store = Store::new(dir.path());
        let article = pointed_article(&store, &commit, "docs/guide.md");
        let short = &commit[..7];
        assert_eq!(
            texts(pointer_problems(
                &store,
                "client-arrives",
                &article,
                "revise_article"
            )),
            [format!(
                "client-arrives cites The guide, whose commit {short} does not resolve: commit {short} in sources/rad:zMirror holds no docs/guide.md; hold the story or return it to reporting"
            )]
        );
    }

    fn slug(name: &str) -> Slug {
        Slug::new(name).unwrap()
    }

    fn judging(dir: &Path, round: Round) -> Judging {
        Judging {
            store: Store::new(dir),
            base_url: "https://gazette.example.org".into(),
            date: "2026-10-16".parse().unwrap(),
            round,
            stories: vec![slug("client-arrives")],
            briefs: vec![slug("cache-rules")],
            assignments: vec![slug("client-arrives")],
            long_view: None,
            current: current_fixtures(dir, &["client-arrives", "cache-rules"]),
            material: BTreeSet::new(),
        }
    }

    const ARTICLE: &str = r#"{"title":"The guide","standfirst":"A hypothetical guide.","body":[{"type":"paragraph","text":"The guide describes the service."}]}"#;

    fn current_fixtures(dir: &Path, slugs: &[&str]) -> BTreeMap<Slug, PathBuf> {
        slugs
            .iter()
            .map(|name| {
                let file = format!("current/{name}.json");
                write(dir, &file, ARTICLE);
                (slug(name), dir.join(file))
            })
            .collect()
    }

    #[test]
    fn each_finish_checks_placed_stories_and_briefs_and_clears_held_or_folded_ones() {
        for round in [Round::First, Round::Second] {
            for name in ["client-arrives", "cache-rules"] {
                let (dir, commit) = mirror_with_file("README.md");
                let mut judging = judging(dir.path(), round);
                let article = pointed_article(&judging.store, &commit, "docs/guide.md");
                let current = judging.current.get(&slug(name)).unwrap();
                fs::write(current, crate::json::to_bytes(&article)).unwrap();
                let output = dir.path().join("finish");
                write(&output, "finish.md", "The finish.\n");
                write(
                    &output,
                    "makeup.json",
                    r#"{"lead":"client-arrives","stories":[],"briefs":["cache-rules"],"held":[]}"#,
                );
                let expected = texts(pointer_problems(
                    &judging.store,
                    name,
                    &article,
                    "revise_article",
                ));
                assert_eq!(problems(&output, &judging), expected);

                for disposition in ["held", "folded"] {
                    let lead = if name == "client-arrives" {
                        "cache-rules"
                    } else {
                        "client-arrives"
                    };
                    let mut makeup = serde_json::json!({"lead": lead, "stories": [], "briefs": [], "held": [], "folded": []});
                    makeup[disposition] = serde_json::json!([name]);
                    write(&output, "makeup.json", &makeup.to_string());
                    assert!(problems(&output, &judging).is_empty());
                }

                judging.current.remove(&slug(name));
                write(
                    &output,
                    "makeup.json",
                    r#"{"lead":"client-arrives","stories":[],"briefs":["cache-rules"],"held":[]}"#,
                );
                assert!(!problems(&output, &judging).is_empty());
            }
        }
    }

    #[test]
    fn a_finish_checks_its_revision_instead_of_the_current_article() {
        for name in ["client-arrives", "cache-rules"] {
            let (dir, commit) = mirror_with_file("README.md");
            let judging = judging(dir.path(), Round::First);
            let article = pointed_article(&judging.store, &commit, "docs/guide.md");
            let output = dir.path().join("finish");
            write(&output, "finish.md", "The finish.\n");
            write(
                &output,
                "makeup.json",
                r#"{"lead":"client-arrives","stories":[],"briefs":["cache-rules"],"held":[]}"#,
            );
            write(
                &output,
                &format!("articles/{name}/article.json"),
                &String::from_utf8(crate::json::to_bytes(&article)).unwrap(),
            );
            let problems = match accept(&output, &judging) {
                Ok(_) => Vec::new(),
                Err(problems) => texts(problems),
            };
            assert_eq!(
                problems,
                texts(pointer_problems(
                    &judging.store,
                    name,
                    &article,
                    "revise_article"
                ))
            );

            fs::write(
                judging.current.get(&slug(name)).unwrap(),
                crate::json::to_bytes(&article),
            )
            .unwrap();
            write(&output, &format!("articles/{name}/article.json"), ARTICLE);
            assert!(accept(&output, &judging).is_ok());
        }
    }

    #[test]
    fn resolved_pointers_and_captures_do_not_stop_an_article() {
        let (dir, commit) = mirror_with_file("docs/guide.md");
        let store = Store::new(dir.path());
        let article = pointed_article(&store, &commit, "docs/guide.md");
        assert!(pointer_problems(&store, "client-arrives", &article, "revise_article").is_empty());
        let reference = Ref::new("evidence/sources/x.json").unwrap();
        let mut descriptor: SourceDescriptor = store.read_json(&reference).unwrap();
        descriptor.pointer = None;
        store.replace_json(&reference, &descriptor).unwrap();
        fs::remove_dir_all(dir.path().join("sources")).unwrap();
        assert!(pointer_problems(&store, "client-arrives", &article, "revise_article").is_empty());
    }

    fn write(output: &Path, name: &str, text: &str) {
        let path = output.join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn problems(output: &Path, judging: &Judging) -> Vec<String> {
        match decision(output, judging) {
            Ok(_) => Vec::new(),
            Err(problems) => texts(problems),
        }
    }

    #[test]
    fn a_first_finish_filing_neither_decision_names_both_tools() {
        let dir = tempfile::tempdir().unwrap();
        let problems = problems(dir.path(), &judging(dir.path(), Round::First));
        assert_eq!(problems.len(), 1, "{problems:?}");
        assert!(problems[0].contains("make_up"), "{problems:?}");
        assert!(problems[0].contains("return_work"), "{problems:?}");
        let problems = super::tests::problems(dir.path(), &judging(dir.path(), Round::Second));
        assert_eq!(
            problems,
            ["makeup.json is missing; file it with the make_up tool"]
        );
    }

    #[test]
    fn a_makeup_beside_commission_files_names_them() {
        let dir = tempfile::tempdir().unwrap();
        let output = dir.path();
        write(
            output,
            "makeup.json",
            r#"{"lead":"client-arrives","talker":null,"stories":[],"briefs":["cache-rules"],"held":[]}"#,
        );
        assert!(problems(output, &judging(output, Round::First)).is_empty());
        write(output, "assignments/late-release.md", "Establish it.\n");
        let problems = problems(output, &judging(output, Round::First));
        assert_eq!(problems.len(), 1, "{problems:?}");
        assert!(
            problems[0].contains("assignments/late-release.md")
                && problems[0].contains("return_work"),
            "{problems:?}"
        );
    }

    fn making_up(dir: &Path) -> MakingUp {
        MakingUp {
            store: Store::new(dir),
            current: current_fixtures(
                dir,
                &[
                    "client-arrives",
                    "registration-delay",
                    "late-release",
                    "cache-rules",
                ],
            ),
            articles: vec![
                slug("client-arrives"),
                slug("registration-delay"),
                slug("late-release"),
                slug("cache-rules"),
            ],
            held: vec![slug("client-arrives")],
            earlier: Makeup {
                lead: slug("client-arrives"),
                talker: None,
                long_view: None,
                stories: vec![],
                briefs: vec![slug("cache-rules")],
                held: vec![slug("registration-delay")],
                folded: vec![slug("late-release")],
            },
            revisions: vec![slug("client-arrives"), slug("registration-delay")],
            unrepaired: BTreeSet::new(),
        }
    }

    fn make_up_problems(output: &Path, makeup: &str) -> Vec<String> {
        write(output, "finish.md", "The make-up.\n");
        write(output, "makeup.json", makeup);
        match accept_make_up(output, &making_up(output)) {
            Ok(_) => Vec::new(),
            Err(problems) => texts(problems),
        }
    }

    #[test]
    fn the_make_up_checks_placed_stories_and_briefs_and_clears_a_hold() {
        for name in ["registration-delay", "cache-rules"] {
            let (dir, commit) = mirror_with_file("README.md");
            let mut judging = making_up(dir.path());
            judging.revisions.clear();
            let article = pointed_article(&judging.store, &commit, "docs/guide.md");
            fs::write(
                judging.current.get(&slug(name)).unwrap(),
                crate::json::to_bytes(&article),
            )
            .unwrap();
            let output = dir.path().join("make-up");
            write(&output, "finish.md", "The make-up.\n");
            write(
                &output,
                "makeup.json",
                r#"{"lead":"registration-delay","stories":[],"briefs":["cache-rules"],"held":["client-arrives"],"folded":["late-release"]}"#,
            );
            assert_eq!(
                accept_make_up(&output, &judging).unwrap_err(),
                pointer_problems(&judging.store, name, &article, "revise_article")
            );
            for disposition in ["held", "folded"] {
                let lead = if name == "registration-delay" {
                    "cache-rules"
                } else {
                    "registration-delay"
                };
                let mut makeup = serde_json::json!({"lead": lead, "stories": [], "briefs": [], "held": ["client-arrives"], "folded": ["late-release"]});
                makeup[disposition]
                    .as_array_mut()
                    .unwrap()
                    .push(serde_json::json!(name));
                write(&output, "makeup.json", &makeup.to_string());
                assert!(accept_make_up(&output, &judging).is_ok());
            }
        }
    }

    #[test]
    fn a_finish_leaves_the_long_views_place_empty_only_when_it_holds_or_leads_with_it() {
        let dir = tempfile::tempdir().unwrap();
        let output = dir.path();
        let mut judging = judging(output, Round::First);
        judging.stories.push(slug("client-pattern"));
        judging.long_view = Some(slug("client-pattern"));
        judging
            .current
            .extend(current_fixtures(output, &["client-pattern"]));
        let refused = "makeup.json leaves the long view's place empty while \"client-pattern\" is neither held nor the lead; place a long view or hold it";
        for (makeup, expected) in [
            (
                r#"{"lead":"client-arrives","stories":[],"briefs":["client-pattern","cache-rules"],"held":[]}"#,
                vec![refused],
            ),
            (
                r#"{"lead":"client-arrives","stories":[],"briefs":["cache-rules"],"held":["client-pattern"]}"#,
                vec![],
            ),
            (
                r#"{"lead":"client-pattern","stories":[],"briefs":["cache-rules"],"held":["client-arrives"]}"#,
                vec![],
            ),
            (
                r#"{"lead":"client-arrives","long_view":"client-pattern","stories":[],"briefs":["cache-rules"],"held":[]}"#,
                vec![],
            ),
        ] {
            write(output, "makeup.json", makeup);
            assert_eq!(problems(output, &judging), expected, "{makeup}");
        }
    }

    #[test]
    fn a_make_up_after_the_closing_check_keeps_the_place_or_holds_its_piece() {
        let dir = tempfile::tempdir().unwrap();
        let output = dir.path();
        let mut judging = making_up(output);
        // The closing check held the earlier makeup's long view.
        judging.earlier.long_view = judging.earlier.folded.pop();
        judging.held = vec![slug("late-release")];
        judging.revisions.clear();
        let check = |judging: &MakingUp, makeup: &str| {
            write(output, "finish.md", "The make-up.\n");
            write(output, "makeup.json", makeup);
            match accept_make_up(output, judging) {
                Ok(_) => Vec::new(),
                Err(problems) => texts(problems),
            }
        };
        assert_eq!(
            check(
                &judging,
                r#"{"lead":"client-arrives","stories":[],"briefs":["cache-rules"],"held":["registration-delay","late-release"]}"#
            ),
            Vec::<String>::new()
        );
        assert_eq!(
            check(
                &judging,
                r#"{"lead":"client-arrives","stories":[],"briefs":["late-release","cache-rules"],"held":["registration-delay"]}"#
            ),
            [
                "makeup.json leaves the long view's place empty while \"late-release\" is neither held nor the lead; place a long view or hold it",
                "makeup.json places \"late-release\", which the closing check held; hold it",
            ]
        );
        // Another full story may take the place.
        assert_eq!(
            check(
                &judging,
                r#"{"lead":"client-arrives","long_view":"registration-delay","stories":[],"briefs":["cache-rules"],"held":["late-release"]}"#
            ),
            Vec::<String>::new()
        );
        // A place the earlier makeup left empty may stay empty.
        judging.earlier.held.push(slug("late-release"));
        judging.earlier.long_view = None;
        assert_eq!(
            check(
                &judging,
                r#"{"lead":"client-arrives","stories":[],"briefs":["cache-rules"],"held":["registration-delay","late-release"]}"#
            ),
            Vec::<String>::new()
        );
    }

    #[test]
    fn a_make_up_places_only_what_the_earlier_makeup_placed_or_held_unrevised() {
        let dir = tempfile::tempdir().unwrap();
        let output = dir.path();
        assert_eq!(
            make_up_problems(
                output,
                r#"{"lead":"cache-rules","talker":null,"stories":[],"briefs":[],"held":["client-arrives","registration-delay"],"folded":["late-release"]}"#,
            ),
            Vec::<String>::new()
        );
        assert_eq!(
            make_up_problems(
                output,
                r#"{"lead":"late-release","long_view":"registration-delay","stories":[],"briefs":["cache-rules"],"held":["client-arrives"],"folded":[]}"#,
            ),
            [
                "makeup.json places \"late-release\", which the earlier makeup neither placed nor held",
                "makeup.json places \"registration-delay\", which the finish revised and held, so standards never read the revision; hold it",
            ]
        );
        assert_eq!(
            make_up_problems(
                output,
                r#"{"lead":"cache-rules","talker":null,"stories":[],"briefs":[],"held":["registration-delay"],"folded":["late-release","client-arrives"]}"#,
            ),
            ["makeup.json places \"client-arrives\", which the closing check held; hold it"]
        );
    }

    #[test]
    fn a_finish_places_a_material_finding_only_in_its_own_revision() {
        for name in ["client-arrives", "cache-rules"] {
            let dir = tempfile::tempdir().unwrap();
            let mut judging = judging(dir.path(), Round::First);
            judging.material.insert(slug(name));
            let output = dir.path().join("finish");
            write(&output, "finish.md", "The finish.\n");
            write(
                &output,
                "makeup.json",
                r#"{"lead":"client-arrives","stories":[],"briefs":["cache-rules"],"held":[]}"#,
            );
            assert_eq!(
                problems(&output, &judging),
                [format!(
                    "makeup.json places \"{name}\", whose findings list a material finding, without revising it; revise it so the closing check reads the repair, or hold it"
                )]
            );
            write(&output, &format!("articles/{name}/article.json"), ARTICLE);
            assert!(problems(&output, &judging).is_empty());
            fs::remove_dir_all(output.join("articles")).unwrap();
            let lead = if name == "client-arrives" {
                "cache-rules"
            } else {
                "client-arrives"
            };
            write(
                &output,
                "makeup.json",
                &serde_json::json!({"lead": lead, "stories": [], "briefs": [], "held": [name]})
                    .to_string(),
            );
            assert!(problems(&output, &judging).is_empty());
        }
    }

    #[test]
    fn a_make_up_keeps_held_a_story_whose_material_finding_no_revision_repaired() {
        let dir = tempfile::tempdir().unwrap();
        let output = dir.path();
        write(output, "finish.md", "The make-up.\n");
        let mut judging = making_up(output);
        judging.revisions = vec![slug("client-arrives")];
        judging.unrepaired.insert(slug("registration-delay"));
        let placed = r#"{"lead":"registration-delay","talker":null,"stories":[],"briefs":["cache-rules"],"held":["client-arrives"],"folded":["late-release"]}"#;
        write(output, "makeup.json", placed);
        assert_eq!(
            texts(accept_make_up(output, &judging).unwrap_err()),
            [
                "makeup.json places \"registration-delay\", whose findings list a material finding no revision has repaired; hold it"
            ]
        );
        judging.unrepaired.clear();
        assert!(accept_make_up(output, &judging).is_ok());
    }

    #[test]
    fn the_make_up_releases_the_held_folder_of_a_story_it_places() {
        let dir = tempfile::tempdir().unwrap();
        let held = dir.path().join("held");
        write(&held, "registration-delay/article.json", "{}");
        write(&held, "client-arrives/article.json", "{}");
        let earlier = making_up(dir.path()).earlier;
        let mut makeup = earlier.clone();
        makeup.held = vec![slug("client-arrives")];
        makeup.lead = slug("registration-delay");
        release_from(&held, &earlier, &makeup).unwrap();
        assert!(!held.join("registration-delay").exists());
        assert!(held.join("client-arrives/article.json").is_file());
        makeup.held.clear();
        let mut earlier = earlier;
        earlier.held = vec![slug("client-arrives")];
        release_from(&held, &earlier, &makeup).unwrap();
        assert!(!held.exists());
        release_from(&held, &earlier, &makeup).unwrap();
    }

    #[test]
    fn a_make_up_files_no_revision_and_no_commission() {
        let dir = tempfile::tempdir().unwrap();
        let output = dir.path();
        write(output, "articles/cache-rules/article.json", "{}");
        write(output, "assignments/late-note.md", "Establish it.\n");
        let problems = make_up_problems(
            output,
            r#"{"lead":"cache-rules","talker":null,"stories":[],"briefs":[],"held":["client-arrives","registration-delay"],"folded":["late-release"]}"#,
        );
        let typed = accept_make_up(output, &making_up(output)).unwrap_err();
        assert!(
            matches!(
                typed.as_slice(),
                [
                    Problem::Tool {
                        tool: "revise_article",
                        ..
                    },
                    Problem::Tool {
                        tool: "make_up",
                        ..
                    }
                ]
            ),
            "{typed:?}"
        );
        assert_eq!(problems.len(), 2, "{problems:?}");
        assert_eq!(problems[0], NO_REVISION);
        assert!(
            problems[1].contains("assignments/late-note.md")
                && !problems[1].contains("return_work"),
            "{problems:?}"
        );
    }

    #[test]
    fn the_snapshot_line_skips_a_source_line_the_page_prints_itself() {
        assert_eq!(
            snapshot_line("\nThree repositories, no releases yet.\nMore.\n"),
            "Three repositories, no releases yet."
        );
        assert_eq!(
            snapshot_line(
                "Source: WeForge's published statistics.\n\n*Sources:* the seed.\nPatches doubled.\n"
            ),
            "Patches doubled."
        );
        assert_eq!(
            snapshot_line("Source: WeForge's published statistics.\n"),
            ""
        );
    }

    #[test]
    fn the_snapshot_line_skips_a_heading() {
        assert_eq!(
            snapshot_line("## Snapshot\n\nNo release yet.\n"),
            "No release yet."
        );
    }
}

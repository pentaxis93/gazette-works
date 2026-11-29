//! The reader's editor's shift: the memo, any revised skills or reader page,
//! and correction notices for later days. It closes the day.

use super::launched::launched;
use super::{Step, Work, complete, conclude, day_dir, need};
use crate::corrections;
use crate::coverage::Coverage;
use crate::craft::{self, Craft, CraftPush};
use crate::doctrine;
use crate::error::{Error, Result};
use crate::filing::{Problem, Rule, Shape, Skeleton, form_stated};
use crate::handover;
use crate::ids::{EditionDate, StoryId};
use crate::paper::Paper;
use crate::publish;
use crate::published;
use crate::record::{ActiveDay, Done, MEMO_TASK, TaskResult, correction_task};
use crate::roles::Role;
use crate::store::{Ref, Store};
use crate::tasks::{Day, Filing, Handed, Inputs, run_task_prepared, task_dir};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use time::OffsetDateTime;

const MEMO: Shape = Shape {
    file: "memo.md",
    holds: "the reader's editor's judgment of the edition, one page, addressed to the role whose choice made the difference",
    skeleton: Skeleton::Prose,
    rules: &[Rule::Prose],
};
const READER: Shape = Shape {
    file: "reader.md",
    holds: "the standing finding about the reader, filed only when evidence supports a change",
    skeleton: Skeleton::Prose,
    rules: &[Rule::Prose],
};
const CORRECTION: Shape = Shape {
    file: "corrections/<story-id>.md",
    holds: "a correction notice: the story, the mistaken claim, the right account and its evidence by descriptor path or public address",
    skeleton: Skeleton::Notice,
    rules: &[Rule::Prose, Rule::StoryId, Rule::CorrectsDelivered],
};
const PASSAGE: Shape = Shape {
    file: "singled-out/<story-id>.md",
    holds: "the memo's passage about that story",
    skeleton: Skeleton::Passage,
    rules: &[
        Rule::Prose,
        Rule::StoryId,
        Rule::SinglesOutPublished,
        Rule::QuotedFromMemo,
    ],
};

pub(crate) const FILING: Filing = Filing {
    write: "memo.md, reader.md, skills/<role>/<name>/SKILL.md, corrections/<story-id>.md, singled-out/<story-id>.md",
    tools: &[],
    shapes: &[
        MEMO,
        READER,
        CORRECTION,
        PASSAGE,
        Shape {
            file: "skills/<role>/<name>/SKILL.md",
            holds: "a complete replacement of one skill: judgment and technique, never the form of a filing",
            skeleton: Skeleton::Skill,
            rules: &[
                Rule::Prose,
                Rule::RoleDirectory,
                Rule::SkillName,
                Rule::SkillFrontmatter,
                Rule::PluginName,
                Rule::NoFilingForm,
            ],
        },
    ],
};

const DIRTY: &str = "the craft repository was edited in place, and those edits are discarded; file the memo and any revision in the output directory";

/// Written before the reader's editor is launched, so a restart queues the
/// same corrections and judges the craft against the same commit.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct MemoOutcome {
    date: EditionDate,
    #[serde(with = "time::serde::rfc3339")]
    started_at: OffsetDateTime,
    /// The craft commit the shift starts from. Every attempt is launched
    /// from it, and an attempt that moved the craft away from it edited the
    /// craft in place.
    #[serde(default)]
    craft: Option<String>,
    /// The branch of the craft checkout holding a revision the developers'
    /// side won over in a conflict, which the shift receives and which is
    /// deleted once it has filed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    unmerged: Option<String>,
    /// The checkout's `main` as the shift's revision left it, saved before
    /// its reconciliation starts: from then on the revision is never applied
    /// again, and a restarted reconciliation resumes from it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pushing: Option<String>,
    /// What the push of the craft checkout did, once it ran, or, in a trial,
    /// where `main` was kept.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pushed: Option<CraftPush>,
}

/// What the reader's editor filed beyond the memo.
struct Filed {
    reader: Option<PathBuf>,
    skills: BTreeMap<(Role, String), PathBuf>,
    corrections: Vec<(StoryId, String)>,
    /// The normalized passage on each story or brief the memo singles out.
    singled_out: BTreeMap<StoryId, String>,
}

pub fn run(day: &mut Day) -> Result<Step> {
    let work = Work::Memo;
    let store = day.newsroom.store().clone();
    let active = day.newsroom.active()?.clone();
    let craft = Craft::open(&day.config)?;
    let gathered = gather(&store, &active, &day.config.public_base_url, craft.path())?;
    let directory = day_dir(&day.date)?;
    let outcome_ref = directory.join("memo-outcome.json")?;
    let unmerged_ref = directory.join("unmerged-revision.diff")?;
    let mut saved = if store.exists(&outcome_ref)? {
        let saved: MemoOutcome = store.read_json(&outcome_ref)?;
        if saved.date != day.date {
            return Err(Error::new("the saved memo outcome names another day"));
        }
        saved
    } else {
        let unmerged = match craft::unmerged_revision(&craft)? {
            Some((branch, diff)) => {
                store.replace(&unmerged_ref, diff.as_bytes())?;
                Some(branch)
            }
            None => None,
        };
        let fresh = MemoOutcome {
            date: day.date,
            started_at: OffsetDateTime::now_utc(),
            craft: Some(craft::head(&craft)?),
            unmerged,
            pushing: None,
            pushed: None,
        };
        store.replace_json(&outcome_ref, &fresh)?;
        fresh
    };
    let mut inputs = gathered.inputs;
    if saved.unmerged.is_some() {
        inputs = inputs.path("unmerged revision", &store.path(&unmerged_ref));
    }
    let base = match &saved.craft {
        Some(base) => base.clone(),
        None => craft::head(&craft)?,
    };
    let already_accepted = matches!(
        active.tasks.get(MEMO_TASK),
        Some(TaskResult::Accepted { .. })
    );
    let handed = run_task_prepared(
        day,
        Role::ReadersEditor,
        MEMO_TASK,
        &inputs,
        &FILING,
        None,
        |day| {
            // Each attempt starts from the base commit with a clean worktree,
            // so an attempt is never charged with its predecessor's edits.
            craft::restore(&craft, &base)?;
            prepare(day.newsroom.store(), &gathered.copies)
        },
        |output| {
            // An attempt that moved the craft away from its base is repaired
            // from the restored base.
            if !already_accepted
                && craft::restore(&craft, &base)
                    .map_err(|error| vec![Problem::other(error.to_string())])?
            {
                return Err(vec![Problem::other(DIRTY)]);
            }
            accept(&store, output, &FILING)
        },
    )?;
    let memo = match handed {
        Handed::Failed(problem) => {
            let diagnostic =
                format!("The reader's editor's hand-over failed after its repair: {problem}\n");
            store.write_once(&directory.join("memo-failure.txt")?, diagnostic.as_bytes())?;
            None
        }
        Handed::Accepted { output, value } => {
            let proposals = craft::Proposals {
                reader: value.reader,
                skills: value.skills,
            };
            let paper = Paper::open_at(craft.path(), &day.config)?;
            // Once its reconciliation has started, main may hold the
            // developers' side of a conflict the revision lost, and the
            // revision is kept on its branch; it is never applied again.
            if saved.pushing.is_none() && saved.pushed.is_none() {
                craft::apply(&craft, &paper, &proposals)?;
            }
            for (position, (story, notice)) in value.corrections.iter().enumerate() {
                corrections::queue(&store, &day.date, story, notice, saved.started_at, position)?;
            }
            let memo = day.reference(&output.join("memo.md"))?;
            let material = publish::MemoMaterial {
                date: day.date,
                memo: &memo,
                singled_out: value.singled_out,
                launched: launched(&store, &day.reference(&output)?)?,
            };
            let result = publish::deliver_memo(
                &mut day.newsroom,
                &day.config,
                &day.edges.publisher,
                &material,
            )?;
            if !matches!(result, publish::DeliveryResult::Delivered(_)) {
                return Ok(Step::Waiting(result.describe()));
            }
            if saved.pushed.is_none() {
                let revision = match &saved.pushing {
                    Some(revision) => revision.clone(),
                    None => {
                        let revision = craft::head(&craft)?;
                        saved.pushing = Some(revision.clone());
                        store.replace_json(&outcome_ref, &saved)?;
                        revision
                    }
                };
                saved.pushed = settle(day, &craft, &paper, saved.unmerged.as_deref(), &revision)?;
                store.replace_json(&outcome_ref, &saved)?;
            }
            Some(memo)
        }
    };
    complete(
        day,
        &work,
        Done::Memo {
            memo,
            craft: saved.pushed,
        },
    )?;
    conclude(day)?;
    Ok(Step::Completed)
}

/// Deletes the unmerged revision the shift received, reconciles the
/// checkout's main, from `revision`, with the developers', and outside a
/// trial publishes it. A trial writes nothing to the network. Nothing here
/// fails the day: the outcome or the day's craft note says what could not
/// be done.
fn settle(
    day: &mut Day,
    craft: &Craft,
    paper: &Paper,
    unmerged: Option<&str>,
    revision: &str,
) -> Result<Option<CraftPush>> {
    let trial = day.config.trial;
    let mut problems = Vec::new();
    // The node's copy goes first, so a deletion the node refused leaves the
    // checkout's branch to be tried again after the next shift. A trial's
    // branch never left its checkout.
    if let Some(branch) = unmerged
        && let Err(error) = if trial { Ok(()) } else { paper.delete(branch) }
            .and_then(|()| craft::drop_unmerged(craft, branch))
    {
        problems.push(format!("deleting {branch} failed: {error}"));
    }
    let outcome = match craft::reconcile(
        craft,
        paper,
        &day.config,
        &day.date,
        revision,
        &mut problems,
    ) {
        Ok(reconciled) if trial => Some(reconciled.kept()),
        Ok(reconciled) => Some(craft::publish(
            craft,
            paper,
            &day.config,
            reconciled,
            &mut problems,
        )),
        Err(error) => {
            let waits = if trial {
                "the next memo shift"
            } else {
                "the next memo shift's push"
            };
            problems.push(format!("the revision waits on main for {waits}: {error}"));
            None
        }
    };
    if !problems.is_empty() {
        let doing = if trial { "reconciliation" } else { "push" };
        let note = format!(
            "the memo shift's {doing} of the craft checkout: {}",
            problems.join("; ")
        );
        day.newsroom.update(|record| {
            if let Some(active) = record.day.as_mut() {
                active.craft_note = Some(match active.craft_note.take() {
                    Some(earlier) => format!("{earlier}; {note}"),
                    None => note,
                });
            }
        })?;
    }
    Ok(outcome)
}

/// The copy of the copy desk report made for the shift, in the day's folder.
const COPY_DESK_REPORT: &str = "copy-desk-report.md";

/// The reader's editor's inputs, in prompt order, but for the unmerged
/// revision the shift's run adds, and the copies the works makes for the
/// shift: each file with its bytes, written before every attempt over
/// whatever stands there.
#[derive(Debug, PartialEq)]
pub(crate) struct Gathered {
    pub inputs: Inputs,
    pub copies: Vec<(Ref, Vec<u8>)>,
}

/// Gathers the reader's editor's inputs from the active day and the store,
/// with the site's address and the craft checkout, so the same day gathers
/// the same inputs on a rerun.
pub(crate) fn gather(
    store: &Store,
    active: &ActiveDay,
    public_base_url: &str,
    craft: &Path,
) -> Result<Gathered> {
    let work = Work::Memo;
    let collected = need(active.collected(), &work, "the collection")?;
    let observed = need(active.observed(), &work, "the observer's budget")?;
    let conference = need(active.conference(), &work, "the conference")?;
    let (_, makeup) = need(active.made_up(), &work, "the makeup")?;
    let receipt = need(active.pressed(), &work, "the published edition")?;
    let directory = day_dir(&active.date)?;
    let at = |reference: &Ref| store.path(reference);
    let page = publish::edition_page(store, receipt)?
        .ok_or_else(|| Error::new(format!("{receipt} published no edition page")))?;
    let mut inputs = Inputs::default()
        .text(
            "edition address",
            format!("{public_base_url}/editions/{}/", active.date),
        )
        .path("edition page", &page)
        .path("day folder", &at(&directory))
        .path("budget", &at(&observed.output).join("budget.md"))
        .path("front page", &at(&conference.output).join("front-page.md"))
        .path("makeup", &at(makeup))
        .path("capture", &at(&collected.baseline))
        .path("changes", &at(&collected.changes))
        .path("craft repository", craft)
        .path("published stories", &at(&directory.join(published::PAGE)?))
        .path("world reading", &at(&directory.join(crate::world::PAGE)?))
        .path("delivered coverage", &at(&Ref::new("coverage.json")?));
    let mut copies = Vec::new();
    if let Some((reference, listed)) = failed_corrections(store, active)? {
        inputs = inputs.path("failed corrections", &at(&reference));
        copies.push((reference, crate::json::to_bytes(&listed)));
    }
    // The report the published delivery began with, or none: the intent
    // alone decides, so a rerun gathers what the first run did.
    if let Some(report) = publish::printed_by(store, receipt).report {
        let reference = directory.join(COPY_DESK_REPORT)?;
        inputs = inputs.path("copy desk report", &at(&reference));
        copies.push((reference, report.into_bytes()));
    }
    Ok(Gathered { inputs, copies })
}

/// Writes each copy made for the shift, replacing whatever stands there.
pub(crate) fn prepare(store: &Store, copies: &[(Ref, Vec<u8>)]) -> Result<()> {
    for (reference, bytes) in copies {
        store.replace(reference, bytes)?;
    }
    Ok(())
}

/// `days/<date>/failed-corrections.json` and what it lists: each correction
/// that failed today. `None` when every correction succeeded.
fn failed_corrections(
    store: &Store,
    active: &ActiveDay,
) -> Result<Option<(Ref, Vec<serde_json::Value>)>> {
    let failures = active.correction_failures();
    if failures.is_empty() {
        return Ok(None);
    }
    let mut listed = Vec::new();
    for (notice, problem) in failures {
        let queued = corrections::queued(store, &notice)?;
        listed.push(serde_json::json!({
            "notice": notice,
            "story": queued.story_id,
            "notice_file": store.path(&queued.notice).display().to_string(),
            "problem": problem,
            "task": store
                .path(&task_dir(&active.date, &correction_task(&notice))?)
                .display()
                .to_string(),
        }));
    }
    let reference = day_dir(&active.date)?.join("failed-corrections.json")?;
    Ok(Some((reference, listed)))
}

/// `memo.md` is prose; each `skills/<role>/<name>/SKILL.md` names a role
/// and a skill and opens with frontmatter giving its plugin name;
/// `reader.md` is prose; each `corrections/<story-id>.md` is a prose notice
/// for a delivered story; `singled-out/<story-id>.md` quotes the memo on a
/// published story or brief.
fn accept(
    store: &Store,
    output: &Path,
    filing: &Filing,
) -> std::result::Result<Filed, Vec<Problem>> {
    let mut problems = Vec::new();
    let memo = match handover::prose(&output.join("memo.md"), "memo.md") {
        Ok(text) => text,
        Err(problem) => {
            problems.push(filing.broke(Rule::Prose, problem));
            String::new()
        }
    };
    let reader = output.join("reader.md");
    let reader = if fs::symlink_metadata(&reader).is_ok() {
        if let Err(problem) = handover::prose(&reader, "reader.md") {
            problems.push(filing.broke(Rule::Prose, problem));
        }
        Some(reader)
    } else {
        None
    };
    let mut skills = BTreeMap::new();
    match entries(&output.join("skills"), "skills") {
        Err(problem) => problems.push(problem),
        Ok(roles) => {
            for role_name in roles {
                match accept_skills(output, &role_name, filing) {
                    Ok(filed) => skills.extend(filed),
                    Err(more) => problems.extend(more),
                }
            }
        }
    }
    let mut corrections = Vec::new();
    let mut singled_out = BTreeMap::new();
    match Coverage::load(store) {
        Ok(coverage) => {
            match entries(&output.join("corrections"), "corrections") {
                Ok(names) => {
                    for name in names {
                        match accept_correction(output, &coverage, &name, filing) {
                            Ok(correction) => corrections.push(correction),
                            Err(problem) => problems.push(problem),
                        }
                    }
                }
                Err(problem) => problems.push(problem),
            }
            match entries(&output.join("singled-out"), "singled-out") {
                Ok(names) => {
                    for name in names {
                        match accept_passage(output, &coverage, &memo, &name, filing) {
                            Ok((story, passage)) => {
                                singled_out.insert(story, passage);
                            }
                            Err(problem) => problems.push(problem),
                        }
                    }
                }
                Err(problem) => problems.push(problem),
            }
        }
        Err(error) => problems.push(Problem::other(error.to_string())),
    }
    if problems.is_empty() {
        Ok(Filed {
            reader,
            skills,
            corrections,
            singled_out,
        })
    } else {
        Err(problems)
    }
}

/// Raw Markdown with wrapping and repeated whitespace removed within paragraphs.
pub(crate) fn normalized(text: &str) -> String {
    let mut paragraphs = Vec::new();
    let mut words = Vec::new();
    for line in text.lines() {
        if line.trim().is_empty() {
            if !words.is_empty() {
                paragraphs.push(words.join(" "));
                words.clear();
            }
        } else {
            words.extend(line.split_whitespace());
        }
    }
    if !words.is_empty() {
        paragraphs.push(words.join(" "));
    }
    paragraphs.join("\n\n")
}

/// A nonblank passage must appear verbatim after paragraph normalization,
/// starting and ending at word boundaries.
pub(crate) fn passage_in(memo: &str, passage: &str) -> bool {
    let passage = normalized(passage);
    if passage.is_empty() {
        return false;
    }
    let memo = normalized(memo);
    let word = |character: Option<char>| character.is_some_and(char::is_alphanumeric);
    let opens = word(passage.chars().next());
    let closes = word(passage.chars().next_back());
    let mut from = 0;
    while let Some(found) = memo[from..].find(&passage) {
        let start = from + found;
        let end = start + passage.len();
        if !(opens && word(memo[..start].chars().next_back()))
            && !(closes && word(memo[end..].chars().next()))
        {
            return true;
        }
        from = start + memo[start..].chars().next().map_or(1, char::len_utf8);
    }
    false
}

/// One passage of the memo about a published story or brief.
fn accept_passage(
    output: &Path,
    coverage: &Coverage,
    memo: &str,
    name: &str,
    filing: &Filing,
) -> std::result::Result<(StoryId, String), Problem> {
    let label = format!("singled-out/{name}");
    let story = name
        .strip_suffix(".md")
        .and_then(|id| id.parse::<StoryId>().ok())
        .filter(|id| coverage.current(id).is_some())
        .ok_or_else(|| {
            filing.broke(
                Rule::SinglesOutPublished,
                format!("{label} names no published story or brief"),
            )
        })?;
    let passage = handover::prose(&output.join(&label), &label)
        .map_err(|problem| filing.broke(Rule::Prose, problem))?;
    if !passage_in(memo, &passage) {
        return Err(filing.broke(
            Rule::QuotedFromMemo,
            format!("{label} does not appear in memo.md word for word"),
        ));
    }
    Ok((story, normalized(&passage)))
}

/// The skills filed for one role directory, or every problem with them.
fn accept_skills(
    output: &Path,
    role_name: &str,
    filing: &Filing,
) -> std::result::Result<BTreeMap<(Role, String), PathBuf>, Vec<Problem>> {
    let Some(role) = Role::parse(role_name) else {
        let names: Vec<&str> = Role::ALL.iter().map(|role| role.name()).collect();
        let (last, rest) = names.split_last().expect("there are roles");
        return Err(vec![filing.broke(
            Rule::RoleDirectory,
            format!(
                "skills/{role_name}/ names no role; the roles are {} and {last}",
                rest.join(", ")
            ),
        )]);
    };
    let names = entries(
        &output.join("skills").join(role_name),
        &format!("skills/{role_name}"),
    )
    .map_err(|problem| vec![problem])?;
    let mut skills = BTreeMap::new();
    let mut problems = Vec::new();
    for name in names {
        let valid = name.starts_with(|c: char| c.is_ascii_lowercase())
            && name
                .bytes()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-');
        if !valid {
            problems.push(filing.broke(Rule::SkillName, format!(
                "skills/{role_name}/{name}/ must be named with lowercase letters, digits and hyphens"
            )));
            continue;
        }
        let label = format!("skills/{role_name}/{name}/SKILL.md");
        let path = output.join(&label);
        let text = match handover::prose(&path, &label) {
            Ok(text) => text,
            Err(problem) => {
                problems.push(filing.broke(Rule::Prose, problem));
                continue;
            }
        };
        let Some((named, _, body)) = doctrine::skill_frontmatter(&text) else {
            problems.push(filing.broke(
                Rule::SkillFrontmatter,
                format!("{label} needs frontmatter with name and description"),
            ));
            continue;
        };
        if body.trim().is_empty() {
            problems.push(filing.broke(
                Rule::Prose,
                format!("{label} has no prose after its frontmatter"),
            ));
            continue;
        }
        let expected = craft::plugin_name(role, &name);
        if named != expected {
            problems.push(filing.broke(
                Rule::PluginName,
                format!("{label} is named {named}; the plugin names it {expected}"),
            ));
            continue;
        }
        if let Some(found) = form_stated(body) {
            problems.push(filing.broke(Rule::NoFilingForm, format!("{label} states {found:?}; the works states the form of a filing, a skill states the judgment")));
            continue;
        }
        skills.insert((role, name), path);
    }
    if problems.is_empty() {
        Ok(skills)
    } else {
        Err(problems)
    }
}

/// One correction notice, for a delivered story.
fn accept_correction(
    output: &Path,
    coverage: &Coverage,
    name: &str,
    filing: &Filing,
) -> std::result::Result<(StoryId, String), Problem> {
    let label = format!("corrections/{name}");
    let story: StoryId = name
        .strip_suffix(".md")
        .ok_or_else(|| filing.broke(Rule::StoryId, format!("{label} is not a .md notice")))?
        .parse()
        .map_err(|problem| filing.broke(Rule::StoryId, format!("{label}: {problem}")))?;
    if coverage.current(&story).is_none() {
        return Err(filing.broke(
            Rule::CorrectsDelivered,
            format!("{label} corrects {story}, which has not been delivered"),
        ));
    }
    let notice = handover::prose(&output.join(&label), &label)
        .map_err(|problem| filing.broke(Rule::Prose, problem))?;
    Ok((story, notice))
}

/// The sorted names in `directory`, which may be absent.
fn entries(directory: &Path, label: &str) -> std::result::Result<Vec<String>, Problem> {
    let listing = match fs::read_dir(directory) {
        Ok(listing) => listing,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return match fs::symlink_metadata(directory) {
                Err(_) => Ok(Vec::new()),
                Ok(_) => Err(Problem::other(format!("{label}/ is not a directory"))),
            };
        }
        Err(error) => return Err(Problem::other(format!("cannot read {label}/: {error}"))),
    };
    let mut names = Vec::new();
    for entry in listing {
        let entry =
            entry.map_err(|error| Problem::other(format!("cannot read {label}/: {error}")))?;
        names.push(
            entry
                .file_name()
                .into_string()
                .map_err(|_| Problem::other(format!("a name in {label}/ is not UTF-8")))?,
        );
    }
    names.sort();
    Ok(names)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::Ref;

    fn write(output: &Path, name: &str, text: &str) {
        let path = output.join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    #[test]
    fn a_filed_skill_that_states_a_findings_label_is_refused_as_form() {
        let dir = tempfile::tempdir().unwrap();
        write(
            dir.path(),
            "skills/standards/check-the-facts/SKILL.md",
            "---\nname: standards-check-the-facts\ndescription: Read when a claim needs evidence.\n---\n\n# Check the facts\n\n**Checked by.** reads against the sources.\n",
        );
        let problems = accept_skills(dir.path(), "standards", &FILING).unwrap_err();
        assert_eq!(problems.len(), 1);
        assert!(matches!(
            &problems[0],
            Problem::Rule {
                rule: Rule::NoFilingForm,
                ..
            }
        ));
        assert!(problems[0].text().ends_with("a skill states the judgment"));
    }

    #[test]
    fn a_filed_skill_needs_frontmatter_giving_its_name_and_description() {
        let dir = tempfile::tempdir().unwrap();
        let label = "skills/standards/check-the-facts/SKILL.md";
        for text in [
            "# Check the facts\n\nRead when a claim needs evidence.\n",
            "---\nname: check-the-facts\n---\n\n# Check the facts\n",
        ] {
            write(dir.path(), label, text);
            assert_eq!(
                accept_skills(dir.path(), "standards", &FILING).unwrap_err(),
                [Problem::Rule {
                    rule: Rule::SkillFrontmatter,
                    text: format!("{label} needs frontmatter with name and description")
                }],
            );
        }
    }

    #[test]
    fn a_filed_skill_carries_the_name_the_plugin_gives_it() {
        let dir = tempfile::tempdir().unwrap();
        let skill = |name: &str| {
            format!(
                "---\nname: {name}\ndescription: Read when a claim needs evidence.\n---\n\n# Check the facts\n\nCheck every claim against its source.\n"
            )
        };
        for (directory, named, expected) in [
            (
                "check-the-facts",
                "check-the-facts",
                "standards-check-the-facts",
            ),
            ("shift", "shift", "standards"),
            ("shift", "standards-shift", "standards"),
            ("check-the-facts", "standards", "standards-check-the-facts"),
        ] {
            let output = dir.path().join(format!("{directory}-{named}"));
            let label = format!("skills/standards/{directory}/SKILL.md");
            write(&output, &label, &skill(named));
            assert_eq!(
                accept_skills(&output, "standards", &FILING).unwrap_err(),
                [Problem::Rule {
                    rule: Rule::PluginName,
                    text: format!("{label} is named {named}; the plugin names it {expected}"),
                }],
            );
            write(&output, &label, &skill(expected));
            assert_eq!(
                accept_skills(&output, "standards", &FILING).unwrap().len(),
                1,
            );
        }
    }

    #[test]
    fn a_filed_skill_with_an_empty_body_is_refused_as_prose() {
        let dir = tempfile::tempdir().unwrap();
        write(
            dir.path(),
            "skills/standards/check-the-facts/SKILL.md",
            "---\nname: standards-check-the-facts\ndescription: Read when checking claims.\n---\n",
        );
        assert_eq!(
            accept_skills(dir.path(), "standards", &FILING).unwrap_err(),
            [Problem::Rule {
                rule: Rule::Prose,
                text:
                    "skills/standards/check-the-facts/SKILL.md has no prose after its frontmatter"
                        .into(),
            }],
        );
    }

    #[test]
    fn a_filed_skill_with_a_whitespace_only_body_is_refused_as_prose() {
        let dir = tempfile::tempdir().unwrap();
        write(
            dir.path(),
            "skills/standards/check-the-facts/SKILL.md",
            "---\nname: standards-check-the-facts\ndescription: Read when checking claims.\n---\n\n \t\r\n",
        );
        assert_eq!(
            accept_skills(dir.path(), "standards", &FILING).unwrap_err(),
            [Problem::Rule {
                rule: Rule::Prose,
                text:
                    "skills/standards/check-the-facts/SKILL.md has no prose after its frontmatter"
                        .into(),
            }],
        );
    }

    #[test]
    fn skills_refuse_each_reserved_label_and_filing_heading() {
        let dir = tempfile::tempdir().unwrap();
        let opening = "---\nname: standards-check-the-facts\ndescription: Read when a claim needs evidence.\n---\n\n# Check the facts\n";
        for found in crate::findings::reserved().chain(["# Filing"]) {
            for line in [
                format!("  {found}"),
                format!("  {found} The source bears this out."),
                format!("State the claim you could not examine in {found}, plainly."),
            ] {
                write(
                    dir.path(),
                    "skills/standards/check-the-facts/SKILL.md",
                    &format!("{opening}\n{line}\n"),
                );
                assert_eq!(
                    accept_skills(dir.path(), "standards", &FILING).unwrap_err(),
                    [Problem::Rule {
                        rule: Rule::NoFilingForm,
                        text: format!(
                            "skills/standards/check-the-facts/SKILL.md states {found:?}; the works states the form of a filing, a skill states the judgment"
                        ),
                    }],
                );
            }
        }
        write(
            dir.path(),
            "skills/standards/check-the-facts/SKILL.md",
            &format!("{opening}\nAsk whether the claim is supported, and check every source.\n"),
        );
        assert_eq!(
            accept_skills(dir.path(), "standards", &FILING)
                .unwrap()
                .len(),
            1,
        );
    }

    #[test]
    fn memo_accepts_the_rendered_skill_skeleton_filled_in() {
        let dir = tempfile::tempdir().unwrap();
        let section = FILING.section();
        let rendered = section
            .split("## skills/<role>/<name>/SKILL.md\n")
            .nth(1)
            .unwrap()
            .split("```\n")
            .nth(1)
            .unwrap()
            .split("\n```")
            .next()
            .unwrap();
        let filled = rendered
            .replace(
                "<role>-<name>, or <role> for the shift skill",
                "standards-check-the-facts",
            )
            .replace("<Title>", "Check the facts")
            .replace("<one sentence saying when the role reaches for this skill>", "Read when a claim needs evidence.")
            .replace("<The judgment and the technique, with an example from real journalism or plainly hypothetical.>", "In a hypothetical release story, check the advertised speed against a measured run.");
        assert!(!filled.contains('<'), "{filled}");
        write(
            dir.path(),
            "skills/standards/check-the-facts/SKILL.md",
            &filled,
        );
        assert_eq!(
            accept_skills(dir.path(), "standards", &FILING)
                .unwrap()
                .keys()
                .collect::<Vec<_>>(),
            [&(Role::Standards, "check-the-facts".to_string())],
        );
        let (name, description, body) = doctrine::skill_frontmatter(&filled).unwrap();
        assert_eq!(name, "standards-check-the-facts");
        assert_eq!(description, "Read when a claim needs evidence.");
        assert!(body.contains("# Check the facts"));
    }

    #[test]
    fn memo_accepts_the_rendered_notice_and_passage_skeletons_filled_in() {
        let dir = tempfile::tempdir().unwrap();
        let store = memo_store(dir.path());
        let output = dir.path().join("output");
        let section = FILING.section();
        let rendered = |file| {
            section
                .split(&format!("## {file}\n"))
                .nth(1)
                .unwrap()
                .split("```\n")
                .nth(1)
                .unwrap()
                .split("\n```")
                .next()
                .unwrap()
                .to_string()
        };
        let notice = rendered("corrections/<story-id>.md")
            .replace("<date>", "October 15")
            .replace("<what it said>", "the client was free")
            .replace("<What is right>", "The client costs ten dollars");
        let passage = rendered("singled-out/<story-id>.md").replace(
            "<The memo's sentences about this story, word for word.>",
            "The lead earned its place.",
        );
        write(&output, "memo.md", "The lead earned its place.");
        write(
            &output,
            "reader.md",
            "The reader follows software as a user.",
        );
        write(&output, "corrections/2026-10-15-client-arrives.md", &notice);
        write(
            &output,
            "singled-out/2026-10-15-client-arrives.md",
            &passage,
        );
        let filed = accept(&store, &output, &FILING).unwrap();
        assert_eq!(filed.reader, Some(output.join("reader.md")));
        assert_eq!(
            filed.corrections,
            [("2026-10-15-client-arrives".parse().unwrap(), "A Gazette story on October 15 said the client was free. The client costs ten dollars. Gazette has corrected the story.\n".into())],
        );
        assert_eq!(
            filed.singled_out,
            BTreeMap::from([(
                "2026-10-15-client-arrives".parse().unwrap(),
                "The lead earned its place.".into()
            )]),
        );
    }

    #[test]
    fn every_memo_problem_is_a_rule_the_filing_states() {
        let dir = tempfile::tempdir().unwrap();
        let store = memo_store(dir.path());
        let mut reported = Vec::new();
        let fixtures = [
            ("memo.md", "", Rule::Prose),
            ("reader.md", "", Rule::Prose),
            ("skills/boss/x/SKILL.md", "A skill.", Rule::RoleDirectory),
            ("skills/desk/Bad Name/SKILL.md", "A skill.", Rule::SkillName),
            ("skills/desk/newsrack/SKILL.md", "", Rule::Prose),
            (
                "skills/desk/newsrack/SKILL.md",
                "# Newsrack",
                Rule::SkillFrontmatter,
            ),
            ("corrections/bad name.md", "A notice.", Rule::StoryId),
            (
                "corrections/2026-10-15-client-arrives.txt",
                "A notice.",
                Rule::StoryId,
            ),
            (
                "corrections/2026-10-15-unknown.md",
                "A notice.",
                Rule::CorrectsDelivered,
            ),
            ("corrections/2026-10-15-client-arrives.md", "", Rule::Prose),
            (
                "singled-out/bad name.md",
                "A passage.",
                Rule::SinglesOutPublished,
            ),
            (
                "singled-out/2026-10-15-unknown.md",
                "A passage.",
                Rule::SinglesOutPublished,
            ),
            (
                "singled-out/2026-10-15-client-arrives.txt",
                "A passage.",
                Rule::SinglesOutPublished,
            ),
            ("singled-out/2026-10-15-client-arrives.md", "", Rule::Prose),
            (
                "singled-out/2026-10-15-client-arrives.md",
                "A paraphrase.",
                Rule::QuotedFromMemo,
            ),
            (
                "skills/desk/newsrack/SKILL.md",
                "---\nname: desk-newsrack\ndescription: Read when choosing the front page.\n---\n\n# Newsrack\n\n# Filing\n",
                Rule::NoFilingForm,
            ),
            (
                "skills/desk/newsrack/SKILL.md",
                "---\nname: newsrack\ndescription: Read when choosing the front page.\n---\n\n# Newsrack\n",
                Rule::PluginName,
            ),
        ];
        for (index, (name, text, expected)) in fixtures.into_iter().enumerate() {
            let output = dir.path().join(format!("output-{index}"));
            write(&output, "memo.md", "The lead earned its place.");
            write(&output, name, text);
            let problems = accept(&store, &output, &FILING).err().unwrap();
            assert_eq!(problems.len(), 1, "{name}: {problems:?}");
            let Problem::Rule { rule, .. } = &problems[0] else {
                panic!("{name}: {problems:?}");
            };
            assert_eq!(*rule, expected, "{name}");
            assert!(FILING.states(*rule));
            assert!(FILING.section().contains(&rule.statement()));
            assert!(
                problems[0]
                    .restated()
                    .ends_with(&format!("Rule: {}", rule.statement()))
            );
            reported.push(*rule);
        }
        for shape in FILING.shapes {
            for rule in shape.rules {
                assert!(reported.contains(rule), "{rule:?}");
            }
        }
    }

    #[test]
    fn directory_and_coverage_failures_remain_operational_problems() {
        let dir = tempfile::tempdir().unwrap();
        let store = memo_store(dir.path());
        for directory in ["skills", "skills/desk", "corrections", "singled-out"] {
            let output = dir.path().join(directory.replace('/', "-"));
            write(&output, "memo.md", "The lead earned its place.");
            write(&output, directory, "A file where a directory belongs.");
            let problems = accept(&store, &output, &FILING).err().unwrap();
            assert_eq!(problems.len(), 1, "{directory}: {problems:?}");
            assert!(matches!(&problems[0], Problem::Other(_)), "{problems:?}");
        }
        let output = dir.path().join("bad-coverage");
        write(&output, "memo.md", "The lead earned its place.");
        fs::write(store.root().join("coverage.json"), "broken").unwrap();
        let problems = accept(&store, &output, &FILING).err().unwrap();
        assert_eq!(problems.len(), 1);
        assert!(matches!(&problems[0], Problem::Other(_)), "{problems:?}");
    }

    #[test]
    fn a_wrapped_passage_matches_its_memo_and_a_paraphrase_does_not() {
        let memo = "The lead told the reader what happened\nin its first sentence.\n\nThe briefs ran long.\n";
        assert!(passage_in(
            memo,
            "The lead told the reader what happened in its\n first sentence."
        ));
        assert!(passage_in(
            memo,
            "in its first sentence.\n\nThe briefs ran long."
        ));
        assert!(!passage_in(memo, "The lead told readers what happened."));
        assert_eq!(normalized("  a\n b  \n\n\n c "), "a b\n\nc");
        assert_eq!(normalized(" a\r\n b\r\n \t\r\n c\t d\n"), "a b\n\nc d");
        assert!(!passage_in(memo, "first sentence. The briefs"));
        assert!(!passage_in(memo, " \n\t"));
        assert!(!passage_in(memo, "the lead told the reader"));
    }

    #[test]
    fn a_passage_starts_and_ends_at_word_boundaries() {
        let memo = "The rebuild told the reader (twice) what happened.\n";
        assert!(passage_in(memo, "The rebuild told the reader"));
        assert!(passage_in(memo, "(twice) what happened."));
        assert!(passage_in(memo, "twice"));
        assert!(!passage_in(memo, "build told the reader"));
        assert!(!passage_in(memo, "The rebuild told the read"));
        assert!(!passage_in(memo, "happen"));
        assert!(passage_in("A rebuild, then a build.", "build."));
        assert!(passage_in("Élan, élan.", "élan."));
    }

    fn memo_store(root: &Path) -> Store {
        use crate::coverage::{Version, VersionKind};

        fs::create_dir(root.join("newsroom")).unwrap();
        let store = Store::new(root.join("newsroom"));
        let mut coverage = Coverage::default();
        for (id, page) in [
            (
                "2026-10-15-client-arrives",
                "stories/2026-10-15-client-arrives/index.html",
            ),
            (
                "2026-10-14-earlier-story",
                "stories/2026-10-14-earlier-story/index.html",
            ),
            ("2026-10-14-earlier-brief", "editions/2026-10-14/index.html"),
        ] {
            coverage.record(
                &id.parse().unwrap(),
                Version {
                    kind: VersionKind::Article,
                    article: Ref::new(format!("articles/{id}.json")).unwrap(),
                    sources: Vec::new(),
                    receipt: Ref::new(format!("publications/{id}/receipt.json")).unwrap(),
                    release: id.into(),
                    page: page.into(),
                },
            );
        }
        coverage.save(&store).unwrap();
        store
    }

    #[test]
    fn singled_out_passages_accept_published_stories_and_earlier_stories_and_briefs() {
        let dir = tempfile::tempdir().unwrap();
        let store = memo_store(dir.path());
        let output = dir.path().join("output");
        write(
            &output,
            "memo.md",
            "The lead earned its place.\n\nThe earlier coverage helped.\n",
        );
        assert!(
            accept(&store, &output, &FILING)
                .unwrap()
                .singled_out
                .is_empty()
        );
        fs::create_dir(output.join("singled-out")).unwrap();
        assert!(
            accept(&store, &output, &FILING)
                .unwrap()
                .singled_out
                .is_empty()
        );
        for id in [
            "2026-10-15-client-arrives",
            "2026-10-14-earlier-story",
            "2026-10-14-earlier-brief",
        ] {
            write(
                &output,
                &format!("singled-out/{id}.md"),
                "  The lead earned\n its place.\n\n\nThe earlier coverage helped.\n",
            );
        }
        let filed = accept(&store, &output, &FILING).unwrap();
        assert_eq!(
            filed.singled_out,
            BTreeMap::from([
                (
                    "2026-10-15-client-arrives".parse().unwrap(),
                    "The lead earned its place.\n\nThe earlier coverage helped.".into()
                ),
                (
                    "2026-10-14-earlier-story".parse().unwrap(),
                    "The lead earned its place.\n\nThe earlier coverage helped.".into()
                ),
                (
                    "2026-10-14-earlier-brief".parse().unwrap(),
                    "The lead earned its place.\n\nThe earlier coverage helped.".into()
                ),
            ])
        );
    }

    #[test]
    fn singled_out_passages_refuse_paraphrases_unpublished_names_and_empty_files() {
        let dir = tempfile::tempdir().unwrap();
        let store = memo_store(dir.path());
        for (index, (name, passage, problem)) in [
            (
                "2026-10-15-client-arrives.md",
                "The lead deserved its place.",
                "singled-out/2026-10-15-client-arrives.md does not appear in memo.md word for word",
            ),
            (
                "2026-10-15-unpublished.md",
                "The lead earned its place.",
                "singled-out/2026-10-15-unpublished.md names no published story or brief",
            ),
            (
                "bad name.md",
                "The lead earned its place.",
                "singled-out/bad name.md names no published story or brief",
            ),
            (
                "2026-10-15-client-arrives.txt",
                "The lead earned its place.",
                "singled-out/2026-10-15-client-arrives.txt names no published story or brief",
            ),
            (
                "2026-10-15-client-arrives.md",
                " \n\t\n",
                "singled-out/2026-10-15-client-arrives.md is empty",
            ),
        ]
        .into_iter()
        .enumerate()
        {
            let output = dir.path().join(format!("output-{index}"));
            write(&output, "memo.md", "The lead earned its place.\n");
            write(&output, &format!("singled-out/{name}"), passage);
            assert_eq!(
                accept(&store, &output, &FILING)
                    .err()
                    .unwrap()
                    .iter()
                    .map(Problem::text)
                    .collect::<Vec<_>>(),
                [problem]
            );
        }
    }

    #[test]
    fn the_readers_editor_may_revise_the_copy_desks_skills_and_a_stray_directory_hears_the_seven_roles()
     {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir(dir.path().join("newsroom")).unwrap();
        let store = Store::new(dir.path().join("newsroom"));
        store
            .replace_json(
                &Ref::new("coverage.json").unwrap(),
                &serde_json::json!({"stories": []}),
            )
            .unwrap();
        let output = dir.path().join("output");
        write(&output, "memo.md", "The links helped.\n");
        write(
            &output,
            "skills/copy-desk/link/SKILL.md",
            "---\nname: copy-desk-link\ndescription: Read before linking a name.\n---\n\n# Link\n\nLink the thing's own page.\n",
        );
        let filed = accept(&store, &output, &FILING).unwrap();
        assert_eq!(
            filed.skills.keys().collect::<Vec<_>>(),
            [&(Role::CopyDesk, "link".to_string())]
        );
        let stray = dir.path().join("stray");
        write(&stray, "memo.md", "A memo.\n");
        write(&stray, "skills/copy/x/SKILL.md", "# X\n\nY.\n");
        let refused = accept(&store, &stray, &FILING).err().unwrap();
        assert_eq!(
            refused.iter().map(Problem::text).collect::<Vec<_>>(),
            [
                "skills/copy/ names no role; the roles are observer, desk, reporter, writer, standards, readers-editor and copy-desk"
            ]
        );
    }

    #[test]
    fn a_memo_files_skills_by_role_and_name_and_notices_for_delivered_stories() {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir(dir.path().join("newsroom")).unwrap();
        let store = Store::new(dir.path().join("newsroom"));
        store
            .replace_json(
                &Ref::new("coverage.json").unwrap(),
                &serde_json::json!({"stories": []}),
            )
            .unwrap();
        let output = dir.path().join("output");
        fs::create_dir(&output).unwrap();
        assert_eq!(
            accept(&store, &output, &FILING).err().unwrap()[0].text(),
            "memo.md is missing"
        );
        write(&output, "memo.md", "The lead earned its place.\n");
        write(
            &output,
            "skills/observer/walk-the-beat/SKILL.md",
            "---\nname: observer-walk-the-beat\ndescription: Read before walking the beat.\n---\n\n# Walk\n\nRead the release first.\n",
        );
        write(&output, "reader.md", "# The reader\n\nA stranger.\n");
        let filed = accept(&store, &output, &FILING).unwrap();
        assert_eq!(filed.reader, Some(output.join("reader.md")));
        assert_eq!(
            filed.skills.keys().collect::<Vec<_>>(),
            [&(Role::Observer, "walk-the-beat".to_string())]
        );
        for (index, (name, text, problem)) in [
            (
                "skills/boss/x/SKILL.md",
                "# X\n\nY.\n",
                "skills/boss/ names no role",
            ),
            (
                "skills/desk/Bad Name/SKILL.md",
                "# X\n\nY.\n",
                "skills/desk/Bad Name/ must be named",
            ),
            (
                "skills/desk/newsrack/SKILL.md",
                "# Newsrack\n",
                "skills/desk/newsrack/SKILL.md needs frontmatter with name and description",
            ),
            (
                "corrections/2026-10-15-client-arrives.md",
                "Wrong.\n",
                "corrects 2026-10-15-client-arrives, which has not been delivered",
            ),
        ]
        .into_iter()
        .enumerate()
        {
            let attempt = dir.path().join(format!("attempt-{index}"));
            fs::create_dir(&attempt).unwrap();
            write(&attempt, "memo.md", "A memo.\n");
            write(&attempt, name, text);
            let refused = accept(&store, &attempt, &FILING).err().unwrap();
            assert_eq!(refused.len(), 1, "{name}: {refused:?}");
            assert!(refused[0].text().contains(problem), "{name}: {refused:?}");
        }
        // Every problem is named at once.
        let attempt = dir.path().join("attempt-all");
        fs::create_dir(&attempt).unwrap();
        write(&attempt, "skills/boss/x/SKILL.md", "# X\n\nY.\n");
        write(&attempt, "skills/desk/newsrack/SKILL.md", "# Newsrack\n");
        write(
            &attempt,
            "corrections/2026-10-15-client-arrives.md",
            "Wrong.\n",
        );
        let refused = accept(&store, &attempt, &FILING).err().unwrap();
        assert_eq!(refused.len(), 4, "{refused:?}");
        assert_eq!(refused[0].text(), "memo.md is missing");
    }

    /// A day pressed on November 28, 2026, by a delivery whose intent holds
    /// `printed`, as the reader's editor's shift finds it.
    fn pressed_day(
        printed: Option<crate::copy_desk::Printed>,
    ) -> (tempfile::TempDir, Store, ActiveDay) {
        use crate::record::{FinishOutcome, Sealed};

        let dir = tempfile::tempdir().unwrap();
        let store = Store::new(dir.path());
        let r = |value: &str| Ref::new(value).unwrap();
        let receipt = crate::publish::testing::delivered(&store, printed);
        let mut active = ActiveDay::new("2026-11-28".parse().unwrap(), None, None);
        for (work, done) in [
            (
                "collect",
                Done::Collect {
                    baseline: r("baselines/b.json"),
                    changes: r("days/2026-11-28/changes.json"),
                    site: None,
                    statistics: None,
                },
            ),
            (
                "observe",
                Done::Observe {
                    output: r("days/2026-11-28/tasks/observe/attempt-1/output"),
                    sources: vec![],
                },
            ),
            (
                "conference",
                Done::Conference {
                    output: r("days/2026-11-28/tasks/conference/attempt-1/output"),
                    assignments: vec![],
                    long_view: None,
                    budget_stories: vec![],
                    briefs: vec![],
                },
            ),
            (
                "finish-1",
                Done::Finish {
                    note: r("days/2026-11-28/tasks/finish-1/attempt-1/output/finish.md"),
                    decision: FinishOutcome::Makeup {
                        makeup: r("days/2026-11-28/tasks/finish-1/attempt-1/output/makeup.json"),
                        candidate: Sealed {
                            reference: r("publications/candidates/edition-2026-11-28/edition.json"),
                            sha256: String::new(),
                        },
                        held: vec![],
                        revised: vec![],
                    },
                },
            ),
            (
                "press",
                Done::Press {
                    receipt,
                    unprinted: None,
                },
            ),
        ] {
            active.done.insert(work.into(), done);
        }
        (dir, store, active)
    }

    fn gathered(store: &Store, active: &ActiveDay) -> Gathered {
        gather(
            store,
            active,
            "https://gazette.example",
            Path::new("/craft"),
        )
        .unwrap()
    }

    const REPORT: &str = "# The copy desk report for the edition of November 28, 2026\n\n## The copy desk's note\n\nThe copy desk wrote no note.\n";

    fn with_report() -> crate::copy_desk::Printed {
        crate::copy_desk::Printed {
            report: Some(REPORT.into()),
            ..Default::default()
        }
    }

    #[test]
    fn the_readers_editor_receives_the_report_the_deliverys_intent_holds() {
        let (_dir, store, active) = pressed_day(Some(with_report()));
        let gathered = gathered(&store, &active);
        let reference = Ref::new("days/2026-11-28/copy-desk-report.md").unwrap();
        assert_eq!(
            gathered.inputs.get("copy desk report"),
            Some(store.path(&reference).display().to_string().as_str())
        );
        assert_eq!(
            gathered.copies,
            [(reference.clone(), REPORT.as_bytes().to_vec())]
        );
        assert_eq!(
            crate::day::introductions::introduce("copy desk report"),
            None
        );
        // The same intent gathers the same inputs on a rerun.
        assert_eq!(super::tests::gathered(&store, &active), gathered);
        prepare(&store, &gathered.copies).unwrap();
        assert_eq!(store.read(&reference).unwrap(), REPORT.as_bytes());
    }

    #[test]
    fn a_delivery_that_began_without_a_report_gives_the_readers_editor_none_though_one_could_now_be_compiled()
     {
        let (_dir, store, active) = pressed_day(Some(crate::copy_desk::Printed::default()));
        // The saved results a report is compiled from stand in the day now.
        store
            .write_json_once(
                &crate::copy_desk::settled_ref(active.date).unwrap(),
                &crate::copy_desk::Settled::default(),
            )
            .unwrap();
        store
            .write_json_once(
                &crate::copy_desk::opening_ref(active.date).unwrap(),
                &crate::opening::Opening::FromCapture,
            )
            .unwrap();
        let gathered = gathered(&store, &active);
        assert_eq!(gathered.inputs.get("copy desk report"), None);
        assert!(gathered.copies.is_empty());

        // An intent written before the copy desk holds nothing it printed.
        let (_dir, store, active) = pressed_day(None);
        let gathered = super::tests::gathered(&store, &active);
        assert_eq!(gathered.inputs.get("copy desk report"), None);
        assert!(gathered.copies.is_empty());
    }

    #[test]
    fn a_report_file_that_differs_from_the_intents_is_replaced_before_the_attempt() {
        let (_dir, store, active) = pressed_day(Some(with_report()));
        let reference = Ref::new("days/2026-11-28/copy-desk-report.md").unwrap();
        store
            .write_once(&reference, b"A report an earlier run left.\n")
            .unwrap();
        prepare(&store, &gathered(&store, &active).copies).unwrap();
        assert_eq!(store.read(&reference).unwrap(), REPORT.as_bytes());
    }

    #[test]
    fn the_report_file_is_written_again_before_a_second_attempt() {
        let (_dir, store, active) = pressed_day(Some(with_report()));
        let reference = Ref::new("days/2026-11-28/copy-desk-report.md").unwrap();
        let copies = gathered(&store, &active).copies;
        prepare(&store, &copies).unwrap();
        // A first attempt changes the copy, and then removes it.
        store
            .replace(&reference, b"Edited by the shift.\n")
            .unwrap();
        prepare(&store, &copies).unwrap();
        assert_eq!(store.read(&reference).unwrap(), REPORT.as_bytes());
        fs::remove_file(store.path(&reference)).unwrap();
        prepare(&store, &copies).unwrap();
        assert_eq!(store.read(&reference).unwrap(), REPORT.as_bytes());
    }
}

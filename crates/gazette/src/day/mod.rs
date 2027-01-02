//! The newspaper day. The clock names the next shift from the outcomes the
//! record holds; the shift's processor gathers its inputs from those
//! outcomes, performs the shift, records its outcome and returns. The loop
//! repeats until the memo is written or a shift fails, and resumes from the
//! record after any interruption.

mod abandon;
pub mod clock;
mod closing;
mod collecting;
pub(crate) mod conference;
pub mod copy_desk;
mod corrections;
pub(crate) mod finishing;
pub(crate) mod introductions;
pub(crate) mod launched;
mod memo;
mod observing;
mod press;
pub(crate) mod reporting;
mod standards;
pub mod work;
mod writing;

use crate::bindings::Bindings;
use crate::config::Config;
use crate::craft::{Craft, DayStart, prepare_day};
use crate::error::{Context, Error, Result};
use crate::ids::{EditionDate, Slug, StoryId};
use crate::newsroom::Newsroom;
use crate::paper::records::Launched;
use crate::preflight;
use crate::record::{ActiveDay, DayResult, Done, FinishOutcome, Outcome};
use crate::roles::{Role, Round};
use crate::store::{Ref, Store};
use crate::tasks::{Day, Edges};
use agent_launch::Interrupt;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

pub use abandon::abandon;
pub use work::Work;

/// How a processor returned.
pub enum Step {
    /// The work completed, or its hand-over failed after its repair; either
    /// is recorded, and the clock reads it next.
    Completed,
    /// The work is waiting on something outside the command, for this reason.
    Waiting(String),
}

/// Runs or resumes the newspaper day for `date`, from the live seed or from a
/// retained capture.
pub fn run_day(config: Config, date: EditionDate, capture: Option<PathBuf>) -> Result<u8> {
    if capture.is_some() && !config.trial {
        return Err(Error::new(
            "a day from a capture runs only in a trial; set publication.trial = true",
        ));
    }
    let capture = capture
        .map(|path| {
            std::path::absolute(&path)
                .map_err(|error| Error::new(format!("cannot resolve {}: {error}", path.display())))
        })
        .transpose()?;
    let bindings = Bindings::compiled()?;
    // A closed day reports its outcome before anything a new run needs is
    // checked.
    let mut newsroom = if crate::newsroom::vacant(&config.newsroom)? {
        None
    } else {
        Some(Newsroom::open(&config.newsroom)?)
    };
    if let Some(newsroom) = newsroom.as_mut()
        && let Some(outcome) = settle_completed(newsroom, &date)?
    {
        return Ok(exit_code(outcome));
    }
    preflight::check(&config, &bindings)?;
    let edges = Edges::production(&config)?;
    let mut newsroom = match newsroom {
        Some(newsroom) => newsroom,
        None => Newsroom::open_or_found(&config)?,
    };
    // A new day starts from the checkout healed, fetched and moved forward;
    // a resumed day keeps the revision it recorded.
    let craft = Craft::open(&config)?;
    claim(&mut newsroom, &date, capture, || {
        prepare_day(&craft, &config)
    })?;
    let interrupt = Interrupt::register()
        .map_err(|error| Error::new(format!("cannot watch for SIGTERM and SIGINT: {error}")))?;
    let mut day = Day {
        date,
        newsroom,
        config,
        bindings,
        edges,
        interrupt,
    };
    run(&mut day)
}

/// The exit code of a day whose outcome is failed, distinct from waiting (1)
/// and from a failure of the command itself (2).
pub const FAILED_DAY: u8 = 3;

/// The exit code that reports a day's outcome whenever it is asked.
fn exit_code(outcome: Outcome) -> u8 {
    match outcome {
        Outcome::Failed => FAILED_DAY,
        Outcome::Published | Outcome::Abandoned => 0,
    }
}

/// Runs shifts until the day closes (0, or `FAILED_DAY` when a shift failed)
/// or a shift is waiting (1). A signalled loop dispatches nothing.
pub fn run(day: &mut Day) -> Result<u8> {
    let mut last: Option<(Work, ActiveDay)> = None;
    loop {
        let Some(active) = day.newsroom.record().day.clone() else {
            return Ok(0);
        };
        let pending = pending_notices(day.newsroom.store(), &active.date)?;
        let Some(work) = clock::next(&active, &pending) else {
            return Ok(exit_code(conclude(day)?));
        };
        if let Some((before, state)) = &last
            && *state == active
        {
            return Err(Error::new(format!(
                "{before} completed and changed nothing"
            )));
        }
        if let Some(signal) = day.interrupt.received() {
            return Err(Error::new(format!(
                "received signal {signal}; run the day again to resume it"
            )));
        }
        match dispatch(day, &work)? {
            Step::Completed => last = Some((work, active)),
            Step::Waiting(reason) => {
                eprintln!("gazette: {reason}");
                return Ok(1);
            }
        }
    }
}

/// The correction notices queued on earlier days and not yet resolved,
/// oldest first.
fn pending_notices(store: &Store, date: &EditionDate) -> Result<Vec<String>> {
    Ok(crate::corrections::pending(store)?
        .into_iter()
        .filter(|(_, pending)| pending.date < *date)
        .map(|(id, _)| id)
        .collect())
}

/// Calls the processor of one piece of work. Work that already has an
/// outcome is refused.
fn dispatch(day: &mut Day, work: &Work) -> Result<Step> {
    if day.newsroom.active()?.done.contains_key(&work.name()) {
        return Err(Error::new(format!("{work} already has an outcome")));
    }
    match work {
        Work::Correct(notice) => corrections::run(day, notice),
        Work::Collect => collecting::run(day),
        Work::Observe => observing::run(day),
        Work::Conference => conference::run(day),
        Work::Report { story, round } => reporting::run(day, story, *round),
        Work::Write { story, round } => writing::run(day, story, *round),
        Work::WriteBriefs(round) => writing::run_briefs(day, *round),
        Work::Check(round) => standards::run(day, *round),
        Work::Finish(round) => finishing::run(day, *round),
        Work::ClosingCheck => closing::run(day),
        Work::MakeUp => finishing::run_make_up(day),
        Work::CopyDesk => copy_desk::run(day),
        Work::Press => press::run(day),
        Work::Memo => memo::run(day),
    }
}

/// Records a completed piece of work's outcome in one replacement of the record.
pub(crate) fn complete(day: &mut Day, work: &Work, done: Done) -> Result<Step> {
    day.newsroom.update(|record| {
        if let Some(active) = record.day.as_mut() {
            active.done.insert(work.name(), done);
        }
    })?;
    Ok(Step::Completed)
}

/// An input a processor gathers from recorded outcomes.
pub(crate) fn need<T>(input: Option<T>, work: &Work, what: &str) -> Result<T> {
    input.ok_or_else(|| Error::new(format!("{work} needs {what}, which has no outcome")))
}

/// Resumes the day claimed for `date`, or claims a new one on the craft
/// `start` prepares.
fn claim(
    newsroom: &mut Newsroom,
    date: &EditionDate,
    capture: Option<PathBuf>,
    start: impl FnOnce() -> Result<DayStart>,
) -> Result<()> {
    match &newsroom.record().day {
        Some(active) if active.date == *date => {
            if let Some(recorded) = &active.works
                && recorded != crate::works_revision()
            {
                return Err(Error::new(format!(
                    "day {date} was claimed by works {recorded}; this is works {}; finish the day with the works that claimed it, or abandon it",
                    crate::works_revision()
                )));
            }
            if active.capture != capture {
                let source = |capture: &Option<PathBuf>| match capture {
                    Some(path) => format!("the capture {}", path.display()),
                    None => "the live seed".to_string(),
                };
                return Err(Error::new(format!(
                    "day {date} started from {}; run it again from that source or abandon it",
                    source(&active.capture)
                )));
            }
            Ok(())
        }
        Some(active) => Err(Error::new(format!(
            "day {} is unfinished; finish or abandon it first",
            active.date
        ))),
        None => {
            if let Some(delivery) = newsroom.record().unresolved_delivery() {
                return Err(Error::new(format!(
                    "delivery {} is {}; resolve it before a new day",
                    delivery.action, delivery.status
                )));
            }
            if let Some(latest) = latest_day(newsroom)?
                && *date <= latest
            {
                return Err(Error::new(format!(
                    "day {date} comes at or before day {latest}, the latest the newsroom has closed or published; run a later day"
                )));
            }
            let start = start()?;
            newsroom.update(|record| {
                let mut day = ActiveDay::new(*date, capture, Some(start.revision));
                day.craft_note = start.note;
                record.day = Some(day);
            })
        }
    }
}

/// The latest day the newsroom has closed, or whose edition it published.
/// The newest edition is the site's front page, so a new day comes after it.
fn latest_day(newsroom: &Newsroom) -> Result<Option<EditionDate>> {
    let mut latest = match &newsroom.record().last_receipt {
        Some(receipt) => crate::publish::edition_date(newsroom.store(), receipt)?,
        None => None,
    };
    for date in day_dates(newsroom.root())? {
        if latest.is_none_or(|known| date > known)
            && newsroom.store().exists(&result_ref(&date)?)?
        {
            latest = Some(date);
        }
    }
    Ok(latest)
}

/// The dates of the day folders under `days/`.
fn day_dates(root: &Path) -> Result<Vec<EditionDate>> {
    let days = root.join("days");
    let mut dates = Vec::new();
    match fs::read_dir(&days) {
        Ok(entries) => {
            for entry in entries {
                let entry =
                    entry.map_err(|error| Error::new(format!("cannot list days: {error}")))?;
                if let Some(date) = entry
                    .file_name()
                    .to_str()
                    .and_then(|name| name.parse::<EditionDate>().ok())
                {
                    dates.push(date);
                }
            }
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => return Err(Error::new(format!("cannot list days: {error}"))),
    }
    dates.sort();
    Ok(dates)
}

/// `days/<date>`.
pub(crate) fn day_dir(date: &EditionDate) -> Result<Ref> {
    Ref::new(format!("days/{date}"))
}

fn result_ref(date: &EditionDate) -> Result<Ref> {
    day_dir(date)?.join("result.json")
}

/// Clears a day whose result already exists, and says how it ended.
fn settle_completed(newsroom: &mut Newsroom, date: &EditionDate) -> Result<Option<Outcome>> {
    let reference = result_ref(date)?;
    if !newsroom.store().exists(&reference)? {
        return Ok(None);
    }
    let result: DayResult = newsroom.store().read_json(&reference)?;
    announce(&result);
    if newsroom
        .record()
        .day
        .as_ref()
        .is_some_and(|active| active.date == *date)
    {
        newsroom.update(|record| record.day = None)?;
    }
    Ok(Some(result.outcome))
}

/// Writes the day's result and clears the active day. The day's folder stays.
pub(crate) fn close(newsroom: &mut Newsroom, result: &DayResult) -> Result<()> {
    newsroom
        .store()
        .write_json_once(&result_ref(&result.date)?, result)?;
    newsroom.update(|record| record.day = None)
}

/// Closes a day the clock has finished: failed when a shift failed, published
/// once the memo is done. Returns the outcome it recorded.
fn conclude(day: &mut Day) -> Result<Outcome> {
    let active = day.newsroom.active()?.clone();
    let failure = active.failure().map(String::from);
    let memo = active.memo();
    if failure.is_none() && memo.is_none() {
        return Err(Error::new(format!(
            "day {} has no next shift and no memo",
            active.date
        )));
    }
    let outcome = if failure.is_some() {
        Outcome::Failed
    } else {
        Outcome::Published
    };
    let result = result(&active, outcome);
    close(&mut day.newsroom, &result)?;
    announce(&result);
    Ok(outcome)
}

/// The result of a day the clock has finished with `outcome`.
pub(crate) fn result(active: &ActiveDay, outcome: Outcome) -> DayResult {
    DayResult {
        date: active.date,
        outcome,
        baseline: active.collected().map(|collected| collected.baseline),
        receipt: active.pressed().cloned(),
        memo: active.memo().flatten().is_some(),
        failure: active.failure().map(String::from),
        memo_failure: active.memo_failure().map(String::from),
        correction_failures: active.correction_failures(),
        reason: None,
        craft_note: active.craft_note.clone(),
        craft: active.craft_push().cloned(),
        copy_desk: active.copy_desk_undone(),
        unknown_codex_features: active.unknown_codex_features.iter().cloned().collect(),
    }
}

/// Says on standard error what a closed day left undone without failing:
/// what it could not do to the craft checkout, what the copy desk did not
/// do, and each correction that failed, whose notice waits for the next day.
fn announce(result: &DayResult) {
    if let Some(note) = &result.craft_note {
        eprintln!("gazette: {note}");
    }
    if let Some(copy_desk) = &result.copy_desk {
        eprintln!("gazette: the copy desk: {copy_desk}");
    }
    if !result.unknown_codex_features.is_empty() {
        eprintln!(
            "gazette: Codex has features on that the works does not know: {}",
            result.unknown_codex_features.join(", ")
        );
    }
    for (notice, problem) in &result.correction_failures {
        eprintln!(
            "gazette: correction {notice} failed after its repair: {problem}; the notice stays pending for the next day"
        );
    }
}

/// The command a role runs to interview a subject. The works writes the
/// checkout's interview brief to the day folder, which the role's
/// confinement can read, and the command hands it in.
pub fn interview_command(day: &Day, role: Role) -> Result<String> {
    let craft = Craft::open(&day.config)?;
    let brief = day_dir(&day.date)?.join("interview-brief.md")?;
    let revision = day.newsroom.active()?.craft.clone();
    day.newsroom.store().replace(
        &brief,
        craft.at(revision.as_deref()).interview_brief()?.as_bytes(),
    )?;
    Ok(format!(
        "{} interview --newsroom {} --asked-by {} --brief {}",
        quote(&day.edges.gazette.display().to_string()),
        quote(&day.root().display().to_string()),
        role.name(),
        quote(&day.at(&brief).display().to_string()),
    ))
}

/// A word as a POSIX shell reads it back.
pub(crate) fn quote(word: &str) -> String {
    let plain = !word.is_empty()
        && word
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "/._-+:=@,".contains(c));
    if plain {
        word.to_string()
    } else {
        format!("'{}'", word.replace('\'', "'\\''"))
    }
}

/// The JSON array of absolute descriptor paths given as `held source descriptors`.
pub(crate) fn held_sources(day: &Day, sources: &[Ref]) -> String {
    let paths: Vec<String> = sources
        .iter()
        .map(|source| day.at(source).display().to_string())
        .collect();
    serde_json::to_string(&paths).expect("paths serialize")
}

/// The output directory of an accepted file's task.
pub(crate) fn output_of(day: &Day, file: &Ref) -> PathBuf {
    let path = day.at(file);
    path.parent().map(Path::to_path_buf).unwrap_or(path)
}

/// The newsroom's notebook, kept between days.
pub(crate) fn notebook(day: &Day) -> PathBuf {
    day.root().join("notebook.md")
}

/// The local page of the last published edition, when there is one.
pub(crate) fn last_edition(day: &Day) -> Result<Option<PathBuf>> {
    match &day.newsroom.record().last_receipt {
        Some(receipt) => crate::publish::edition_page(day.newsroom.store(), receipt),
        None => Ok(None),
    }
}

/// The stories still held for the budget: the held folder of the latest
/// earlier day that held any, unless a day published since then without
/// holding them again. A day that failed or was abandoned passes them on.
pub(crate) fn held_stories(day: &Day) -> Result<Option<PathBuf>> {
    let days = day.root().join("days");
    let mut earlier: Vec<EditionDate> = day_dates(&day.root())?
        .into_iter()
        .filter(|date| *date < day.date)
        .collect();
    earlier.reverse();
    for date in earlier {
        let held = days.join(date.to_string()).join("held");
        if held.is_dir() {
            return Ok(Some(held));
        }
        let result = result_ref(&date)?;
        if day.newsroom.store().exists(&result)? {
            let result: DayResult = day.newsroom.store().read_json(&result)?;
            if result.outcome == Outcome::Published {
                return Ok(None);
            }
        }
    }
    Ok(None)
}

/// The held source descriptors of each story held for today's budget, from
/// the `sources.json` beside it.
pub(crate) fn held_story_sources(day: &Day) -> Result<BTreeMap<String, Vec<Ref>>> {
    let mut found = BTreeMap::new();
    let Some(held) = held_stories(day)? else {
        return Ok(found);
    };
    let entries = fs::read_dir(&held).context(|| format!("cannot list {}", held.display()))?;
    for entry in entries {
        let entry = entry.context(|| format!("cannot list {}", held.display()))?;
        let file = entry.path().join("sources.json");
        if !file.is_file() {
            continue;
        }
        let bytes = fs::read(&file).context(|| format!("cannot read {}", file.display()))?;
        let sources: Vec<Ref> =
            crate::json::parse(&bytes, &file.display().to_string()).map_err(Error::new)?;
        found.insert(entry.file_name().to_string_lossy().into_owned(), sources);
    }
    Ok(found)
}

/// The reporting and writing shifts carried with each story in the held budget.
pub(crate) fn held_story_roles(day: &Day) -> Result<BTreeMap<String, BTreeMap<Role, Launched>>> {
    let mut found = BTreeMap::new();
    let Some(held) = held_stories(day)? else {
        return Ok(found);
    };
    let entries = fs::read_dir(&held).context(|| format!("cannot list {}", held.display()))?;
    for entry in entries {
        let entry = entry.context(|| format!("cannot list {}", held.display()))?;
        let file = entry.path().join("roles.json");
        let reference = day.reference(&file)?;
        let Some(bytes) = day.newsroom.store().read_if_present(&reference)? else {
            continue;
        };
        let roles = crate::json::parse(&bytes, reference.as_str()).map_err(Error::new)?;
        found.insert(entry.file_name().to_string_lossy().into_owned(), roles);
    }
    Ok(found)
}

/// The statistics record, read-only, and its page of counts when collection
/// wrote one, for the roles that count: the observer, the reporters and
/// standards.
pub(crate) fn statistics_inputs(
    day: &Day,
    inputs: crate::tasks::Inputs,
) -> Result<crate::tasks::Inputs> {
    let mut inputs = inputs.path(
        "statistics record",
        &day.root().join(crate::statistics::DIR),
    );
    let counts = day_dir(&day.date)?.join(crate::statistics::counts::PAGE)?;
    if day.newsroom.store().exists(&counts)? {
        inputs = inputs.path("statistics counts", &day.at(&counts));
    }
    Ok(inputs)
}

/// A long view's commission's kind, which is also the label its reporter
/// and writer receive it under.
pub(crate) const LONG_VIEW_COMMISSION: &str = "long view commission";

/// The file a story or brief was commissioned with, and its kind
/// (`assignment`, `long view commission`, `budget story` or `brief`), from
/// the conference or from the first finish that added it.
pub(crate) fn commission(
    day: &Day,
    active: &ActiveDay,
    slug: &Slug,
) -> Option<(&'static str, PathBuf)> {
    let conference = active.conference()?;
    let find = |output: PathBuf,
                assignments: &[Slug],
                long_view: &[Slug],
                stories: &[Slug],
                briefs: &[Slug]| {
        [
            ("assignment", "assignments", assignments),
            (LONG_VIEW_COMMISSION, "long-view", long_view),
            ("budget story", "budget-stories", stories),
            ("brief", "briefs", briefs),
        ]
        .into_iter()
        .find(|(_, _, slugs)| slugs.contains(slug))
        .map(|(kind, directory, _)| (kind, output.join(directory).join(format!("{slug}.md"))))
    };
    find(
        day.at(&conference.output),
        &conference.assignments,
        conference.long_view.as_slice(),
        &conference.budget_stories,
        &conference.briefs,
    )
    .or_else(|| match active.finish(Round::First)? {
        (
            note,
            FinishOutcome::Returns {
                assignments,
                budget_stories,
                briefs,
                ..
            },
        ) => find(
            output_of(day, note),
            assignments,
            &[],
            budget_stories,
            briefs,
        ),
        _ => None,
    })
}

/// The current version of a story: the latest of the writer's articles and
/// the first finish's revision, with its rendered page.
pub(crate) fn current_story(
    day: &Day,
    active: &ActiveDay,
    slug: &Slug,
) -> Option<(PathBuf, PathBuf)> {
    if let Some(written) = active.written(slug, Round::Second) {
        return Some((day.at(&written.article), day.at(&written.page)));
    }
    if let Some((note, _)) = active.finish(Round::First) {
        let revised = output_of(day, note).join("articles").join(slug.as_str());
        if revised.join("article.json").is_file() {
            let story = StoryId::of(&active.date, slug);
            return Some((
                revised.join("article.json"),
                revised
                    .join("preview")
                    .join(crate::render::page_path(&story)),
            ));
        }
    }
    active
        .written(slug, Round::First)
        .map(|written| (day.at(&written.article), day.at(&written.page)))
}

/// Whether the first finish filed a revision of this story or brief.
pub(crate) fn first_finish_revised(day: &Day, active: &ActiveDay, slug: &Slug) -> bool {
    active.finish(Round::First).is_some_and(|(note, _)| {
        output_of(day, note)
            .join("articles")
            .join(slug.as_str())
            .join("article.json")
            .is_file()
    })
}

/// The current article of a brief: the latest of the writer's briefs and the
/// first finish's revision.
pub(crate) fn current_brief(day: &Day, active: &ActiveDay, slug: &Slug) -> Option<PathBuf> {
    if let Some(article) = active
        .briefs_written(Round::Second)
        .and_then(|articles| articles.get(slug))
    {
        return Some(day.at(article));
    }
    if let Some((note, _)) = active.finish(Round::First) {
        let revised = output_of(day, note)
            .join("articles")
            .join(slug.as_str())
            .join("article.json");
        if revised.is_file() {
            return Some(revised);
        }
    }
    active
        .briefs_written(Round::First)
        .and_then(|articles| articles.get(slug))
        .map(|article| day.at(article))
}

#[cfg(test)]
mod tests {
    use super::quote;

    #[test]
    fn words_are_quoted_only_when_a_shell_needs_it() {
        assert_eq!(quote("/srv/gazette/newsroom"), "/srv/gazette/newsroom");
        assert_eq!(quote("/srv/news room"), "'/srv/news room'");
        assert_eq!(quote("it's"), "'it'\\''s'");
        assert_eq!(quote(""), "''");
    }
}

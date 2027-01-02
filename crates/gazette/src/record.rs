//! The newsroom record. An active day stores what each completed shift
//! produced, under the work's name; the clock derives the next shift from
//! those outcomes.

use crate::budget::Material;
use crate::collect::Statistics;
use crate::craft::CraftPush;
use crate::handover::Return;
use crate::ids::{EditionDate, Slug};
use crate::roles::Round;
use crate::store::Ref;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::path::PathBuf;

/// The task name of the reader's editor's shift, whose failure leaves the
/// day published.
pub const MEMO_TASK: &str = "readers-editor";

/// The task name of the copy desk's shift, whose failure leaves the day
/// running: the step settles with the marks that pass and the press follows.
pub const COPY_DESK_TASK: &str = "copy-desk";

/// The task name of the desk's correction of a notice. A failed correction
/// leaves the day running and the notice pending for the next day.
pub fn correction_task(notice: &str) -> String {
    format!("correction-{notice}")
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Record {
    pub day: Option<ActiveDay>,
    /// The unresolved or last delivery action.
    pub publication: Option<Delivery>,
    /// The unresolved or last memo delivery action.
    pub memo_publication: Option<Delivery>,
    /// The receipt of the latest verified edition delivery.
    pub last_receipt: Option<Ref>,
}

impl Record {
    pub fn unresolved_delivery(&self) -> Option<&Delivery> {
        self.publication
            .iter()
            .chain(self.memo_publication.iter())
            .find(|delivery| delivery.status != DeliveryStatus::Delivered)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ActiveDay {
    pub date: EditionDate,
    /// The revision of the works that claimed the day. `gazette day`
    /// resumes the day only under that works; a day that names none
    /// resumes under any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub works: Option<String>,
    /// The retained capture the day collects from instead of the live seed.
    pub capture: Option<PathBuf>,
    /// The commit of the craft checkout every craft read of the day uses.
    /// A record that names none still reads, and its day reads the
    /// checkout's `main`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub craft: Option<String>,
    /// What the day could not do to the craft checkout, at its start or in
    /// the memo shift, carried to the day's result.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub craft_note: Option<String>,
    /// The Codex features shown on before a launch of the day that the works
    /// does not know, carried to the day's result.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub unknown_codex_features: BTreeSet<String>,
    pub invocation: Option<Invocation>,
    /// When the copy desk's step first launched its shift; its time limit
    /// counts from here.
    #[serde(
        default,
        with = "time::serde::rfc3339::option",
        skip_serializing_if = "Option::is_none"
    )]
    pub copy_desk_started: Option<time::OffsetDateTime>,
    /// Each settled task's accepted output or failure.
    pub tasks: BTreeMap<String, TaskResult>,
    /// What each completed piece of work produced, keyed by the work's name.
    pub done: BTreeMap<String, Done>,
}

impl ActiveDay {
    pub fn new(date: EditionDate, capture: Option<PathBuf>, craft: Option<String>) -> Self {
        Self {
            date,
            works: Some(crate::works_revision().into()),
            capture,
            craft,
            craft_note: None,
            unknown_codex_features: BTreeSet::new(),
            invocation: None,
            copy_desk_started: None,
            tasks: BTreeMap::new(),
            done: BTreeMap::new(),
        }
    }

    /// Where the day's material comes from: the retained capture or the live forge.
    pub fn material(&self) -> Material {
        if self.capture.is_some() {
            Material::Captured
        } else {
            Material::Live
        }
    }

    fn get(&self, name: &str) -> Option<&Done> {
        self.done.get(name)
    }

    fn rounds(round: Round) -> String {
        round.number().to_string()
    }

    /// The correction of a notice, once the desk has corrected the page.
    pub fn corrected(&self, notice: &str) -> Option<&Done> {
        self.get(&format!("correct-{notice}"))
    }

    /// Every correction made today: the notice and what the desk returned.
    pub fn corrections(&self) -> Vec<(&str, &Ref, &[Ref], &str)> {
        self.done
            .iter()
            .filter_map(|(name, done)| match done {
                Done::Correct {
                    article,
                    sources,
                    notice,
                } => Some((
                    name.strip_prefix("correct-")?,
                    article,
                    sources.as_slice(),
                    notice.as_str(),
                )),
                _ => None,
            })
            .collect()
    }

    pub fn collected(&self) -> Option<Collected> {
        match self.get("collect")? {
            Done::Collect {
                baseline,
                changes,
                site,
                statistics,
            } => Some(Collected {
                baseline: baseline.clone(),
                changes: changes.clone(),
                site: site.clone(),
                statistics: statistics.clone(),
            }),
            _ => None,
        }
    }

    pub fn observed(&self) -> Option<Observed> {
        match self.get("observe")? {
            Done::Observe { output, sources } => Some(Observed {
                output: output.clone(),
                sources: sources.clone(),
            }),
            _ => None,
        }
    }

    pub fn conference(&self) -> Option<Conference> {
        match self.get("conference")? {
            Done::Conference {
                output,
                assignments,
                long_view,
                budget_stories,
                briefs,
            } => Some(Conference {
                output: output.clone(),
                assignments: assignments.clone(),
                long_view: long_view.clone(),
                budget_stories: budget_stories.clone(),
                briefs: briefs.clone(),
            }),
            _ => None,
        }
    }

    /// The new assignments, budget stories and briefs the first finish added.
    fn additions(&self) -> (Vec<Slug>, Vec<Slug>, Vec<Slug>) {
        match self.finish(Round::First) {
            Some((
                _,
                FinishOutcome::Returns {
                    assignments,
                    budget_stories,
                    briefs,
                    ..
                },
            )) => (assignments.clone(), budget_stories.clone(), briefs.clone()),
            _ => (Vec::new(), Vec::new(), Vec::new()),
        }
    }

    /// The day's full stories: the conference's assignments, then its long
    /// view, then its budget stories, then the first finish's additions.
    pub fn stories(&self) -> Vec<Slug> {
        let (assignments, budget_stories, _) = self.additions();
        let mut stories = Vec::new();
        if let Some(conference) = self.conference() {
            stories.extend(conference.reported());
            stories.extend(conference.budget_stories);
        }
        stories.extend(assignments);
        stories.extend(budget_stories);
        stories
    }

    /// The stories commissioned for reporting: the conference's assignments,
    /// then its long view, then the first finish's.
    pub fn assignments(&self) -> Vec<Slug> {
        let mut assignments = self
            .conference()
            .map(|conference| conference.reported())
            .unwrap_or_default();
        assignments.extend(self.additions().0);
        assignments
    }

    /// The stories written from the budget, the first finish's last.
    pub fn budget_stories(&self) -> Vec<Slug> {
        let mut stories = self
            .conference()
            .map(|conference| conference.budget_stories)
            .unwrap_or_default();
        stories.extend(self.additions().1);
        stories
    }

    /// The day's briefs: the conference's, then the first finish's additions.
    pub fn briefs(&self) -> Vec<Slug> {
        let mut briefs = self
            .conference()
            .map(|conference| conference.briefs)
            .unwrap_or_default();
        briefs.extend(self.additions().2);
        briefs
    }

    pub fn reporting(&self, slug: &Slug, round: Round) -> Option<Reporting> {
        match self.get(&format!("report-{slug}-{}", Self::rounds(round)))? {
            Done::Report { reporting, sources } => Some(Reporting {
                reporting: reporting.clone(),
                sources: sources.clone(),
            }),
            _ => None,
        }
    }

    pub fn latest_reporting(&self, slug: &Slug) -> Option<Reporting> {
        self.reporting(slug, Round::Second)
            .or_else(|| self.reporting(slug, Round::First))
    }

    pub fn written(&self, slug: &Slug, round: Round) -> Option<Written> {
        match self.get(&format!("write-{slug}-{}", Self::rounds(round)))? {
            Done::Write { article, page } => Some(Written {
                article: article.clone(),
                page: page.clone(),
            }),
            _ => None,
        }
    }

    pub fn latest_written(&self, slug: &Slug) -> Option<Written> {
        self.written(slug, Round::Second)
            .or_else(|| self.written(slug, Round::First))
    }

    pub fn briefs_written(&self, round: Round) -> Option<&BTreeMap<Slug, Ref>> {
        match self.get(&format!("write-briefs-{}", Self::rounds(round)))? {
            Done::WriteBriefs { articles } => Some(articles),
            _ => None,
        }
    }

    pub fn latest_briefs(&self) -> Option<&BTreeMap<Slug, Ref>> {
        self.briefs_written(Round::Second)
            .or_else(|| self.briefs_written(Round::First))
    }

    pub fn findings(&self, round: Round) -> Option<&Ref> {
        match self.get(&format!("check-{}", Self::rounds(round)))? {
            Done::Check { findings } => Some(findings),
            _ => None,
        }
    }

    /// A round's finishing note and what the finish decided.
    pub fn finish(&self, round: Round) -> Option<(&Ref, &FinishOutcome)> {
        match self.get(&format!("finish-{}", Self::rounds(round)))? {
            Done::Finish { note, decision } => Some((note, decision)),
            _ => None,
        }
    }

    /// The work the first finish returned.
    pub fn returned(&self) -> Option<&[Return]> {
        match self.finish(Round::First)? {
            (_, FinishOutcome::Returns { returns, .. }) => Some(returns),
            _ => None,
        }
    }

    /// The round's finish that made up the edition: its work name, its note
    /// and its decision.
    fn round_made_up(&self) -> Option<(&'static str, &Ref, &FinishOutcome)> {
        [("finish-1", Round::First), ("finish-2", Round::Second)]
            .into_iter()
            .find_map(|(name, round)| match self.finish(round)? {
                (note, decision @ FinishOutcome::Makeup { .. }) => Some((name, note, decision)),
                _ => None,
            })
    }

    /// The round's finish that made up the edition: its note and decision.
    pub fn round_makeup(&self) -> Option<(&Ref, &FinishOutcome)> {
        self.round_made_up()
            .map(|(_, note, decision)| (note, decision))
    }

    /// The stories and briefs the round's finish that made up the edition
    /// revised and placed.
    pub fn revised(&self) -> Option<&[Slug]> {
        match self.round_makeup()? {
            (_, FinishOutcome::Makeup { revised, .. }) => Some(revised),
            _ => None,
        }
    }

    /// The closing check's `findings/` directory and the stories and briefs
    /// it held.
    pub fn closing(&self) -> Option<(&Ref, &[Slug])> {
        match self.get("closing-check")? {
            Done::ClosingCheck { findings, held } => Some((findings, held)),
            _ => None,
        }
    }

    /// The make-up that followed a closing hold: its note and decision.
    pub fn make_up(&self) -> Option<(&Ref, &FinishOutcome)> {
        match self.get("make-up")? {
            Done::Finish { note, decision } => Some((note, decision)),
            _ => None,
        }
    }

    /// The finish whose edition is published: the make-up when there is
    /// one, otherwise the round's finish that made up the edition.
    fn sealing(&self) -> Option<(&'static str, &Ref, &FinishOutcome)> {
        match self.make_up() {
            Some((note, decision @ FinishOutcome::Makeup { .. })) => {
                Some(("make-up", note, decision))
            }
            _ => self.round_made_up(),
        }
    }

    /// The work name of the finish whose sealed edition is published:
    /// `finish-1`, `finish-2` or `make-up`.
    pub fn sealed_by(&self) -> Option<&'static str> {
        self.sealing().map(|(name, _, _)| name)
    }

    /// The edition sealed by the finish whose edition is published.
    pub fn edition(&self) -> Option<&Sealed> {
        match self.sealing()? {
            (_, _, FinishOutcome::Makeup { candidate, .. }) => Some(candidate),
            _ => None,
        }
    }

    /// The finish whose edition is published: its note and makeup.
    pub fn made_up(&self) -> Option<(&Ref, &Ref)> {
        match self.sealing()? {
            (_, note, FinishOutcome::Makeup { makeup, .. }) => Some((note, makeup)),
            _ => None,
        }
    }

    /// The copy desk's step, once it is recorded: the sealed marks, absent
    /// when none could be sealed, and what the step did not do.
    pub fn copy_desk(&self) -> Option<(Option<&Sealed>, Option<&str>)> {
        match self.get("copy-desk")? {
            Done::CopyDesk { marks, undone } => Some((marks.as_ref(), undone.as_deref())),
            _ => None,
        }
    }

    /// The receipt of the published edition.
    pub fn pressed(&self) -> Option<&Ref> {
        match self.get("press")? {
            Done::Press { receipt, .. } => Some(receipt),
            _ => None,
        }
    }

    /// What the copy desk's step, the opening check and the press's reading
    /// of the marks did not do and why, absent when all ran whole.
    pub fn copy_desk_undone(&self) -> Option<String> {
        let step = self.copy_desk().and_then(|(_, undone)| undone);
        let press = match self.get("press") {
            Some(Done::Press { unprinted, .. }) => unprinted.as_deref(),
            _ => None,
        };
        let parts: Vec<&str> = step.into_iter().chain(press).collect();
        (!parts.is_empty()).then(|| parts.join("; "))
    }

    /// The reader's editor's accepted memo, once the shift has settled.
    pub fn memo(&self) -> Option<Option<&Ref>> {
        match self.get("memo")? {
            Done::Memo { memo, .. } => Some(memo.as_ref()),
            _ => None,
        }
    }

    /// Where the memo shift left the craft checkout's `main`, and what of it
    /// reached the network.
    pub fn craft_push(&self) -> Option<&CraftPush> {
        match self.get("memo")? {
            Done::Memo { craft, .. } => craft.as_ref(),
            _ => None,
        }
    }

    /// The problem of the hand-over that failed after its repair, when one
    /// other than the reader's editor's or a correction's did.
    pub fn failure(&self) -> Option<&str> {
        self.tasks.iter().find_map(|(task, result)| match result {
            TaskResult::Failed { problem, .. }
                if task != MEMO_TASK
                    && task != COPY_DESK_TASK
                    && !task.starts_with(&correction_task("")) =>
            {
                Some(problem.as_str())
            }
            _ => None,
        })
    }

    /// Each notice whose correction failed today, with the problem.
    pub fn correction_failures(&self) -> BTreeMap<String, String> {
        self.tasks
            .iter()
            .filter_map(|(task, result)| match result {
                TaskResult::Failed { problem, .. } => Some((
                    task.strip_prefix(&correction_task(""))?.to_string(),
                    problem.clone(),
                )),
                TaskResult::Accepted { .. } => None,
            })
            .collect()
    }

    /// The reader's editor's failed hand-over, when it failed.
    pub fn memo_failure(&self) -> Option<&str> {
        match self.tasks.get(MEMO_TASK)? {
            TaskResult::Failed { problem, .. } => Some(problem),
            TaskResult::Accepted { .. } => None,
        }
    }
}

/// What a completed piece of work produced. It is recorded once the work's
/// hand-over was accepted and its effects were applied.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "work", rename_all = "snake_case", deny_unknown_fields)]
pub enum Done {
    /// `correct-<notice>`: the corrected article, the sources it cites and
    /// the public notice.
    Correct {
        article: Ref,
        sources: Vec<Ref>,
        notice: String,
    },
    /// `collect`: the seed's baseline, the day's changes, the site and the
    /// published statistics.
    Collect {
        baseline: Ref,
        changes: Ref,
        site: Option<Ref>,
        statistics: Option<Statistics>,
    },
    /// `observe`: the observer's output and the sources it retained.
    Observe { output: Ref, sources: Vec<Ref> },
    /// `conference`: the desk's output and the slugs it commissioned, sorted,
    /// with the long view's when it commissioned one.
    Conference {
        output: Ref,
        assignments: Vec<Slug>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        long_view: Option<Slug>,
        budget_stories: Vec<Slug>,
        briefs: Vec<Slug>,
    },
    /// `report-<slug>-<n>`: the reporting and every source held for the story.
    Report { reporting: Ref, sources: Vec<Ref> },
    /// `write-<slug>-<n>`: the article and its rendered page.
    Write { article: Ref, page: Ref },
    /// `write-briefs-<n>`: each brief's article.
    WriteBriefs { articles: BTreeMap<Slug, Ref> },
    /// `check-<n>`: the output's `findings/` directory, one file per checked page.
    Check { findings: Ref },
    /// `finish-<n>` and `make-up`: the finishing note and what the finish
    /// decided.
    Finish { note: Ref, decision: FinishOutcome },
    /// `closing-check`: the output's `findings/` directory, one file per
    /// revised story or brief read again, and the ones it held.
    ClosingCheck { findings: Ref, held: Vec<Slug> },
    /// `copy-desk`: the sealed marks file, absent when none could be sealed,
    /// and what the copy desk's step and the opening check did not do and
    /// why, absent when both ran whole.
    CopyDesk {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        marks: Option<Sealed>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        undone: Option<String>,
    },
    /// `press`: the receipt of the published edition, and what the press
    /// could not take from the copy desk, absent when it took it whole.
    Press {
        receipt: Ref,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        unprinted: Option<String>,
    },
    /// `memo`: the reader's editor's memo, absent when the hand-over failed,
    /// and where the memo shift left the craft checkout's `main` with its
    /// revision.
    Memo {
        memo: Option<Ref>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        craft: Option<CraftPush>,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "decision", rename_all = "snake_case", deny_unknown_fields)]
pub enum FinishOutcome {
    /// The makeup, the sealed edition, the stories held for tomorrow and the
    /// placed stories and briefs the finish revised under `articles/`.
    Makeup {
        makeup: Ref,
        candidate: Sealed,
        held: Vec<Slug>,
        #[serde(default)]
        revised: Vec<Slug>,
    },
    /// The returned work and the new assignments, budget stories and briefs
    /// the finish added.
    Returns {
        returns: Vec<Return>,
        assignments: Vec<Slug>,
        budget_stories: Vec<Slug>,
        briefs: Vec<Slug>,
    },
}

/// A sealed candidate and the SHA-256 of its stored bytes, so the bytes a
/// makeup covers stay tied to it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Sealed {
    #[serde(rename = "ref")]
    pub reference: Ref,
    pub sha256: String,
}

/// The launched attempt of a task, saved before its launch.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Invocation {
    pub task: String,
    pub attempt: u32,
    pub dir: Ref,
    /// The problems this attempt repairs, when it is the one repair.
    pub repair: Option<Vec<String>>,
    /// Whether an earlier attempt's harness never finished, so this attempt
    /// is the one relaunch.
    #[serde(default)]
    pub relaunched: bool,
    /// When the attempt was launched, for a task whose attempts have a time
    /// limit.
    #[serde(
        default,
        with = "time::serde::rfc3339::option",
        skip_serializing_if = "Option::is_none"
    )]
    pub started: Option<time::OffsetDateTime>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "result", rename_all = "snake_case", deny_unknown_fields)]
pub enum TaskResult {
    Accepted { output: Ref },
    Failed { attempt: u32, problem: String },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Collected {
    pub baseline: Ref,
    pub changes: Ref,
    pub site: Option<Ref>,
    pub statistics: Option<Statistics>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Observed {
    pub output: Ref,
    pub sources: Vec<Ref>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Conference {
    pub output: Ref,
    pub assignments: Vec<Slug>,
    pub long_view: Option<Slug>,
    pub budget_stories: Vec<Slug>,
    pub briefs: Vec<Slug>,
}

impl Conference {
    /// The stories the conference commissioned for reporting: its
    /// assignments, then its long view.
    pub fn reported(&self) -> Vec<Slug> {
        self.assignments
            .iter()
            .chain(&self.long_view)
            .cloned()
            .collect()
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Reporting {
    pub reporting: Ref,
    pub sources: Vec<Ref>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Written {
    pub article: Ref,
    pub page: Ref,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    Published,
    Failed,
    Abandoned,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Delivery {
    pub action: String,
    /// The candidate being delivered.
    pub selection: Ref,
    pub status: DeliveryStatus,
    pub intent: Ref,
    pub receipt: Option<Ref>,
    pub reason: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DeliveryStatus {
    /// A commit or a push is still to be made, or the site does not yet
    /// serve the pushed release.
    Pending,
    /// The site serves the release but readback could not be completed.
    Uncertain,
    /// The record moved outside the works, a commit does not verify, or the
    /// site serves another release or different bytes.
    Blocked,
    Delivered,
}

impl fmt::Display for DeliveryStatus {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            DeliveryStatus::Pending => "pending",
            DeliveryStatus::Uncertain => "uncertain",
            DeliveryStatus::Blocked => "blocked",
            DeliveryStatus::Delivered => "delivered",
        })
    }
}

/// A finished day, stored at `days/<date>/result.json`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DayResult {
    pub date: EditionDate,
    pub outcome: Outcome,
    pub baseline: Option<Ref>,
    pub receipt: Option<Ref>,
    /// Whether the reader's editor's memo was accepted.
    pub memo: bool,
    /// The task failure that ended the day.
    pub failure: Option<String>,
    pub memo_failure: Option<String>,
    /// Each notice whose correction failed, with the problem. The day went
    /// on without it, and the notice stays pending for the next day.
    #[serde(default)]
    pub correction_failures: BTreeMap<String, String>,
    /// Why the day was abandoned.
    pub reason: Option<String>,
    /// What the day could not do to the craft checkout: at its start the
    /// day ran on its `main` as it stood; in the memo shift the revision
    /// waits on `main` for the next memo shift.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub craft_note: Option<String>,
    /// Where the memo shift left the craft checkout's `main`, and what of it
    /// reached the network.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub craft: Option<CraftPush>,
    /// What the copy desk's step, the opening check and the press's reading
    /// of the marks did not do and why; absent when all ran whole. The day
    /// published either way.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub copy_desk: Option<String>,
    /// The Codex features on for the day's shifts that the works does not
    /// know, each of which may offer a shift something new.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unknown_codex_features: Vec<String>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::handover::Shift;

    fn r(value: &str) -> Ref {
        Ref::new(value).unwrap()
    }

    fn slug(value: &str) -> Slug {
        Slug::new(value).unwrap()
    }

    #[test]
    fn an_active_day_without_works_keeps_the_field_absent() {
        let day: ActiveDay = serde_json::from_str(
            r#"{"date":"2026-10-15","capture":null,"invocation":null,"tasks":{},"done":{}}"#,
        )
        .unwrap();
        assert_eq!(day.works, None);

        let serialized = serde_json::to_value(day).unwrap();
        assert!(serialized.get("works").is_none());
    }

    #[test]
    fn a_record_without_craft_fields_reads_and_writes_none_back() {
        let earlier =
            r#"{"date":"2026-10-15","capture":null,"invocation":null,"tasks":{},"done":{}}"#;
        let day: ActiveDay = serde_json::from_str(earlier).unwrap();
        assert_eq!(
            (day.craft.as_deref(), day.craft_note.as_deref()),
            (None, None)
        );
        assert_eq!(serde_json::to_string(&day).unwrap(), earlier);

        let mut day = ActiveDay::new("2026-10-15".parse().unwrap(), None, Some("4f3b702".into()));
        day.craft_note = Some("the fetch failed".into());
        let value = serde_json::to_value(&day).unwrap();
        assert_eq!(value["craft"], "4f3b702");
        assert_eq!(value["craft_note"], "the fetch failed");

        let earlier = r#"{"date":"2026-10-15","outcome":"published","baseline":null,"receipt":null,"memo":true,"failure":null,"memo_failure":null,"correction_failures":{},"reason":null}"#;
        let result: DayResult = serde_json::from_str(earlier).unwrap();
        assert_eq!(result.craft_note, None);
        assert_eq!(serde_json::to_string(&result).unwrap(), earlier);
    }

    #[test]
    fn a_conference_recorded_without_a_long_view_parses() {
        let earlier = r#"{"work":"conference","output":"days/2026-10-15/tasks/desk-conference-1/attempt-1/output","assignments":["client-arrives"],"budget_stories":["registration-delay"],"briefs":["cache-rules"]}"#;
        let done: Done = serde_json::from_str(earlier).unwrap();
        assert!(matches!(
            &done,
            Done::Conference {
                long_view: None,
                ..
            }
        ));
        assert_eq!(serde_json::to_string(&done).unwrap(), earlier);
        let mut day = ActiveDay::new("2026-10-15".parse().unwrap(), None, None);
        day.done.insert("conference".into(), done);
        assert_eq!(
            day.stories(),
            ["client-arrives", "registration-delay"].map(|s| Slug::new(s).unwrap())
        );
        let Some(Done::Conference { long_view, .. }) = day.done.get_mut("conference") else {
            unreachable!()
        };
        *long_view = Some(Slug::new("client-pattern").unwrap());
        assert_eq!(
            day.stories(),
            ["client-arrives", "client-pattern", "registration-delay"]
                .map(|s| Slug::new(s).unwrap())
        );
        assert_eq!(
            day.assignments(),
            ["client-arrives", "client-pattern"].map(|s| Slug::new(s).unwrap())
        );
        let value = serde_json::to_value(&day.done["conference"]).unwrap();
        assert_eq!(value["long_view"], "client-pattern");
    }

    #[test]
    fn an_outcome_round_trips_under_its_works_name() {
        let done = BTreeMap::from([
            (
                "conference".to_string(),
                Done::Conference {
                    output: r("days/2026-10-15/tasks/desk-conference-1/attempt-1/output"),
                    assignments: vec![slug("client-arrives")],
                    long_view: None,
                    budget_stories: vec![],
                    briefs: vec![slug("cache-rules")],
                },
            ),
            (
                "finish-1".to_string(),
                Done::Finish {
                    note: r("days/2026-10-15/tasks/desk-finish-1/attempt-1/output/finish.md"),
                    decision: FinishOutcome::Makeup {
                        makeup: r(
                            "days/2026-10-15/tasks/desk-finish-1/attempt-1/output/makeup.json",
                        ),
                        candidate: Sealed {
                            reference: r("publications/candidates/edition-2026-10-15/edition.json"),
                            sha256: "ab".repeat(32),
                        },
                        held: vec![],
                        revised: vec![slug("client-arrives")],
                    },
                },
            ),
        ]);
        let bytes = crate::json::to_bytes(&done);
        let text = String::from_utf8_lossy(&bytes);
        assert!(text.contains("\"work\": \"finish\""), "{text}");
        assert!(text.contains("\"decision\": \"makeup\""), "{text}");
        assert!(
            text.contains("\"ref\": \"publications/candidates/"),
            "{text}"
        );
        assert_eq!(
            serde_json::from_slice::<BTreeMap<String, Done>>(&bytes).unwrap(),
            done
        );
        let earlier: FinishOutcome = serde_json::from_str(
            r#"{"decision":"makeup","makeup":"m.json","candidate":{"ref":"c.json","sha256":"00"},"held":[]}"#,
        )
        .unwrap();
        assert!(matches!(earlier, FinishOutcome::Makeup { revised, .. } if revised.is_empty()));
        assert!(serde_json::from_str::<Done>(r#"{"work":"check"}"#).is_err());
        assert!(
            serde_json::from_str::<Done>(r#"{"work":"press","receipt":"r.json","x":1}"#).is_err()
        );
    }

    #[test]
    fn the_first_finish_adds_its_new_stories_and_briefs_after_the_conferences() {
        let mut day = ActiveDay::new("2026-10-15".parse().unwrap(), None, None);
        day.done.insert(
            "conference".into(),
            Done::Conference {
                output: r("o"),
                assignments: vec![slug("client-arrives")],
                long_view: None,
                budget_stories: vec![slug("registration-delay")],
                briefs: vec![slug("cache-rules")],
            },
        );
        day.done.insert(
            "finish-1".into(),
            Done::Finish {
                note: r("o/finish.md"),
                decision: FinishOutcome::Returns {
                    returns: vec![Return {
                        shift: Shift::Report,
                        story: "late-release".into(),
                    }],
                    assignments: vec![slug("late-release")],
                    budget_stories: vec![slug("quiet-note")],
                    briefs: vec![slug("late-note")],
                },
            },
        );
        assert_eq!(
            day.stories(),
            [
                "client-arrives",
                "registration-delay",
                "late-release",
                "quiet-note"
            ]
            .map(slug)
        );
        assert_eq!(
            day.assignments(),
            ["client-arrives", "late-release"].map(slug)
        );
        assert_eq!(
            day.budget_stories(),
            ["registration-delay", "quiet-note"].map(slug)
        );
        assert_eq!(day.briefs(), ["cache-rules", "late-note"].map(slug));
        assert_eq!(day.edition(), None);
    }

    #[test]
    fn a_failed_copy_desk_task_does_not_fail_the_day() {
        let mut day = ActiveDay::new("2026-10-15".parse().unwrap(), None, None);
        day.tasks.insert(
            COPY_DESK_TASK.into(),
            TaskResult::Failed {
                attempt: 2,
                problem: "note.md is missing".into(),
            },
        );
        assert_eq!(day.failure(), None);
        day.done.insert(
            "copy-desk".into(),
            Done::CopyDesk {
                marks: None,
                undone: Some("the harness failed twice".into()),
            },
        );
        assert_eq!(
            day.copy_desk(),
            Some((None, Some("the harness failed twice")))
        );
    }

    #[test]
    fn a_press_outcome_without_the_field_reads_as_before() {
        let before = r#"{"work":"press","receipt":"publications/a/receipt.json"}"#;
        let done: Done = serde_json::from_str(before).unwrap();
        assert_eq!(
            done,
            Done::Press {
                receipt: r("publications/a/receipt.json"),
                unprinted: None,
            }
        );
        assert_eq!(serde_json::to_string(&done).unwrap(), before);
        let mut day = ActiveDay::new("2026-11-28".parse().unwrap(), None, None);
        day.done.insert("press".into(), done);
        assert_eq!(day.pressed(), Some(&r("publications/a/receipt.json")));
        assert_eq!(day.copy_desk_undone(), None);
    }

    #[test]
    fn the_results_text_joins_what_the_step_and_the_press_could_not_do() {
        let mut day = ActiveDay::new("2026-11-28".parse().unwrap(), None, None);
        let step = |undone: Option<&str>| Done::CopyDesk {
            marks: None,
            undone: undone.map(String::from),
        };
        let press = |unprinted: Option<&str>| Done::Press {
            receipt: r("publications/a/receipt.json"),
            unprinted: unprinted.map(String::from),
        };
        day.done.insert("copy-desk".into(), step(None));
        assert_eq!(day.copy_desk_undone(), None);
        day.done.insert(
            "copy-desk".into(),
            step(Some("the copy desk crashed twice")),
        );
        assert_eq!(
            day.copy_desk_undone().as_deref(),
            Some("the copy desk crashed twice")
        );
        day.done.insert(
            "press".into(),
            press(Some(
                "the sealed marks cannot be read, so no link is printed",
            )),
        );
        assert_eq!(
            day.copy_desk_undone().as_deref(),
            Some(
                "the copy desk crashed twice; the sealed marks cannot be read, so no link is printed"
            )
        );
        day.done.insert("copy-desk".into(), step(None));
        assert_eq!(
            day.copy_desk_undone().as_deref(),
            Some("the sealed marks cannot be read, so no link is printed")
        );
        day.done.insert("press".into(), press(None));
        assert_eq!(day.copy_desk_undone(), None);
    }

    #[test]
    fn a_result_without_the_copy_desks_field_reads_and_writes_none_back() {
        let earlier = r#"{"date":"2026-10-15","outcome":"published","baseline":null,"receipt":null,"memo":true,"failure":null,"memo_failure":null,"correction_failures":{},"reason":null}"#;
        let result: DayResult = serde_json::from_str(earlier).unwrap();
        assert_eq!(result.copy_desk, None);
        assert_eq!(serde_json::to_string(&result).unwrap(), earlier);
        let done: Done = serde_json::from_str(r#"{"work":"copy_desk"}"#).unwrap();
        assert_eq!(
            done,
            Done::CopyDesk {
                marks: None,
                undone: None
            }
        );
        assert_eq!(
            serde_json::to_string(&done).unwrap(),
            r#"{"work":"copy_desk"}"#
        );
    }

    #[test]
    fn only_a_failure_outside_the_memo_and_the_corrections_fails_the_day() {
        let mut day = ActiveDay::new("2026-10-15".parse().unwrap(), None, None);
        let failed = TaskResult::Failed {
            attempt: 2,
            problem: "memo.md is missing".into(),
        };
        day.tasks.insert(MEMO_TASK.into(), failed.clone());
        assert_eq!(day.failure(), None);
        assert_eq!(day.memo_failure(), Some("memo.md is missing"));
        day.tasks.insert(
            correction_task("0a1b"),
            TaskResult::Failed {
                attempt: 2,
                problem: "article.json is not valid".into(),
            },
        );
        assert_eq!(day.failure(), None);
        assert_eq!(
            day.correction_failures(),
            BTreeMap::from([("0a1b".to_string(), "article.json is not valid".to_string())])
        );
        day.tasks.insert("observer-1".into(), failed);
        assert_eq!(day.failure(), Some("memo.md is missing"));
    }
}

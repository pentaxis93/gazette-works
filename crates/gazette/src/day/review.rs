use super::{Step, close};
use crate::corrections;
use crate::coverage::Coverage;
use crate::craft;
use crate::error::{Error, Result};
use crate::handover::{self, Learning};
use crate::ids::CycleId;
use crate::record::{CycleResult, Outcome};
use crate::roles::TaskKind;
use crate::store::{Ref, Store};
use crate::tasks::{Day, Handed, Inputs, run_task};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::fs;
use std::path::Path;
use time::OffsetDateTime;

/// Written before the reader's editor is launched, so a restart reviews the
/// same outcome and queues the same corrections.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ReviewOutcome {
    cycle: CycleId,
    outcome: Outcome,
    #[serde(with = "time::serde::rfc3339")]
    started_at: OffsetDateTime,
}

/// Hands the day's outcome to the reader's editor, applies what the review
/// returns and closes the cycle. A failed hand-over is carried into the
/// cycle's result.
pub fn run(day: &mut Day, outcome: Outcome) -> Result<Step> {
    let store = day.newsroom.store().clone();
    let cycle = day.newsroom.active()?.clone();
    let observed = cycle.observed();
    let failure = cycle.failure().map(String::from);
    let id = cycle.id;
    let root = day.root();
    let outcome_ref = Ref::new(format!("work/{id}/review-outcome.json"))?;
    let saved = if store.exists(&outcome_ref)? {
        let saved: ReviewOutcome = store.read_json(&outcome_ref)?;
        if saved.cycle != id || saved.outcome != outcome {
            return Err(Error::new(
                "the saved review outcome no longer matches the cycle",
            ));
        }
        saved
    } else {
        let fresh = ReviewOutcome {
            cycle: id.clone(),
            outcome,
            started_at: OffsetDateTime::now_utc(),
        };
        store.replace_json(&outcome_ref, &fresh)?;
        fresh
    };
    let mut inputs = Inputs::default()
        .path("completed cycle", &root.join("work").join(id.as_str()))
        .path("cycle outcome", &store.path(&outcome_ref))
        .path("delivered coverage", &root.join("coverage.json"))
        .path("published releases", &root.join("publications"))
        .path("newsroom craft repository", &root.join("craft"))
        .path("beat notes", &root.join("beats"));
    if let Some(observed) = &observed {
        inputs = inputs
            .path("observation", &day.at(&observed.baseline))
            .path("observation comparison", &day.at(&observed.comparison));
    }
    let handed = run_task(
        day,
        TaskKind::ReadersEditor,
        "readers-editor",
        &inputs,
        |output| accept(&store, output),
    )?;
    let receipt = if outcome == Outcome::Approved {
        day.newsroom.record().last_receipt.clone()
    } else {
        None
    };
    let mut result = CycleResult {
        cycle: id.clone(),
        outcome,
        baseline: observed.map(|observed| observed.baseline),
        receipt,
        reviewed: true,
        failure,
        review_failure: None,
        reason: None,
    };
    match handed {
        Handed::Failed(problem) => {
            let diagnostic =
                format!("The reader's editor's hand-over failed after its repair: {problem}\n");
            store.write_once(
                &Ref::new(format!("cycles/{id}-review-failure.txt"))?,
                diagnostic.as_bytes(),
            )?;
            result.reviewed = false;
            result.review_failure = Some(problem);
        }
        Handed::Accepted {
            output,
            value: learning,
        } => {
            let proposals = craft::Proposals {
                roles: learning
                    .craft
                    .iter()
                    .map(|(role, path)| (*role, output.join(path)))
                    .collect(),
                skills: learning
                    .skills
                    .iter()
                    .map(|(name, path)| (name.clone(), output.join(path)))
                    .collect(),
            };
            craft::apply(&root, &proposals)?;
            for (position, request) in learning.corrections.iter().enumerate() {
                let notice =
                    handover::prose(&output.join(&request.notice), "the correction notice")
                        .map_err(Error::new)?;
                corrections::queue(
                    &store,
                    &id,
                    &request.story_id,
                    &notice,
                    saved.started_at,
                    position,
                )?;
            }
        }
    }
    close(&mut day.newsroom, &result)?;
    Ok(Step::Completed)
}

/// `critique.md` is prose; `learning.json` names role and skill replacements,
/// and corrections of delivered stories with prose notices.
fn accept(store: &Store, output: &Path) -> std::result::Result<Learning, String> {
    handover::prose(&output.join("critique.md"), "critique.md")?;
    let bytes = fs::read(output.join("learning.json"))
        .map_err(|_| "learning.json is missing".to_string())?;
    let learning = Learning::parse(&bytes)?;
    for (role, path) in &learning.craft {
        handover::prose(
            &output.join(path),
            &format!("the {} craft replacement {path}", role.name()),
        )?;
    }
    for (name, path) in &learning.skills {
        let reference = Ref::new(path.as_str()).map_err(|error| error.to_string())?;
        Store::new(output)
            .exists(&reference)
            .map_err(|error| error.to_string())?;
        let text = handover::prose(
            &output.join(path),
            &format!("the {name} skill replacement {path}"),
        )?;
        if crate::doctrine::skill_description(&text).is_empty() {
            return Err(format!(
                "the {name} skill replacement {path} has no description line"
            ));
        }
    }
    let coverage = Coverage::load(store).map_err(|error| error.to_string())?;
    let mut corrections = BTreeSet::new();
    for request in &learning.corrections {
        if coverage.current(&request.story_id).is_none() {
            return Err(format!(
                "learning.json asks to correct {}, which has not been delivered",
                request.story_id
            ));
        }
        let notice = handover::prose(
            &output.join(&request.notice),
            &format!("the correction notice {}", request.notice),
        )?;
        if !corrections.insert((request.story_id.clone(), notice)) {
            return Err(format!(
                "learning.json repeats a correction for {} with the same notice",
                request.story_id
            ));
        }
    }
    Ok(learning)
}

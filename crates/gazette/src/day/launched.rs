//! The shifts whose accepted work enters a story's notebook.

use super::{held_story_roles, standards::entering_findings};
use crate::bindings::Harness;
use crate::error::{Error, Result};
use crate::ids::Slug;
use crate::paper::records::Launched;
use crate::record::{ActiveDay, Done};
use crate::roles::Role;
use crate::store::{Ref, Store};
use crate::tasks::Day;
use serde::Deserialize;
use std::collections::BTreeMap;

/// Reads the launch facts beside an accepted output directory.
pub(crate) fn launched(store: &Store, output: &Ref) -> Result<Launched> {
    #[derive(Deserialize)]
    struct Launch {
        facts: Facts,
    }
    #[derive(Deserialize)]
    struct Facts {
        harness: Harness,
        model: String,
    }

    let missing = || Error::new(format!("the shift behind {output} left no launch.json"));
    let path = store.path(output);
    let parent = path.parent().ok_or_else(missing)?;
    let reference = store.reference(&parent.join("launch.json"))?;
    let bytes = store.read_if_present(&reference)?.ok_or_else(missing)?;
    let launch: Launch = crate::json::parse(&bytes, reference.as_str()).map_err(Error::new)?;
    Ok(Launched {
        harness: launch.facts.harness,
        model: launch.facts.model,
    })
}

/// Reads a shift's launch for a file anywhere inside its output directory.
fn launched_file(store: &Store, file: &Ref) -> Result<Launched> {
    let path = std::path::Path::new(file.as_str());
    // A per-story folder can itself have the slug `output`.
    let output = path
        .ancestors()
        .skip(1)
        .filter(|parent| parent.file_name().is_some_and(|name| name == "output"))
        .last()
        .ok_or_else(|| Error::new(format!("{file} is outside a shift's output")))?;
    launched(
        store,
        &Ref::new(output.to_str().expect("references are UTF-8"))?,
    )
}

/// Names each role's last accepted contribution, carrying earlier reporting
/// and writing from the held story when today's record has neither.
pub(crate) fn story_roles(
    day: &Day,
    active: &ActiveDay,
    slug: &Slug,
    brief: bool,
) -> Result<BTreeMap<Role, Launched>> {
    let mut held = held_story_roles(day)?;
    let findings = entering_findings(day, active, slug.as_str())
        .map(|file| day.reference(&file))
        .transpose()?;
    accepted_roles(
        day.newsroom.store(),
        active,
        slug,
        brief,
        held.remove(slug.as_str()).unwrap_or_default(),
        findings,
    )
}

fn accepted_roles(
    store: &Store,
    active: &ActiveDay,
    slug: &Slug,
    brief: bool,
    mut roles: BTreeMap<Role, Launched>,
    findings: Option<Ref>,
) -> Result<BTreeMap<Role, Launched>> {
    roles.retain(|role, _| matches!(role, Role::Reporter | Role::Writer));
    if let Some(observed) = active.observed() {
        roles.insert(Role::Observer, launched(store, &observed.output)?);
    }
    if let Some(Done::Finish { note, .. }) =
        active.sealed_by().and_then(|work| active.done.get(work))
    {
        roles.insert(Role::Desk, launched_file(store, note)?);
    }
    if brief {
        roles.remove(&Role::Reporter);
    } else if let Some(reporting) = active.latest_reporting(slug) {
        roles.insert(Role::Reporter, launched_file(store, &reporting.reporting)?);
    }
    let article = match active.latest_written(slug) {
        Some(written) => Some(written.article),
        None if brief => active
            .latest_briefs()
            .and_then(|briefs| briefs.get(slug))
            .cloned(),
        None => None,
    };
    if let Some(article) = article {
        roles.insert(Role::Writer, launched_file(store, &article)?);
    }
    if let Some(findings) = findings {
        roles.insert(Role::Standards, launched_file(store, &findings)?);
    }
    Ok(roles)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bindings::Harness;
    use serde_json::json;

    fn r(path: &str) -> Ref {
        Ref::new(path).unwrap()
    }

    fn shift(store: &Store, task: &str) -> Ref {
        let attempt = r(&format!("tasks/{task}/attempt-1"));
        store
            .write_json_once(
                &attempt.join("launch.json").unwrap(),
                &json!({"argv":[], "cwd":"/", "facts":{"harness":"codex", "model":task}}),
            )
            .unwrap();
        attempt.join("output").unwrap()
    }

    fn held_roles() -> BTreeMap<Role, Launched> {
        serde_json::from_value(json!({
            "reporter": {"harness":"claude", "model":"claude-opus-5-5"},
            "writer": {"harness":"codex", "model":"gpt-6-astra"}
        }))
        .unwrap()
    }

    #[test]
    fn the_last_reporting_writing_and_sealing_finish_enter_the_story() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::new(dir.path());
        let mut active = ActiveDay::new("2026-10-25".parse().unwrap(), None, None);
        let slug = Slug::new("a-story").unwrap();
        active.done.insert(
            "observe".into(),
            Done::Observe {
                output: shift(&store, "observer"),
                sources: vec![],
            },
        );
        for round in [1, 2] {
            active.done.insert(
                format!("report-a-story-{round}"),
                Done::Report {
                    reporting: shift(&store, &format!("reporter-{round}"))
                        .join("reporting.md")
                        .unwrap(),
                    sources: vec![],
                },
            );
            active.done.insert(
                format!("write-a-story-{round}"),
                Done::Write {
                    article: shift(&store, &format!("writer-{round}"))
                        .join("article.json")
                        .unwrap(),
                    page: r("preview/index.html"),
                },
            );
        }
        for work in ["finish-1", "make-up"] {
            let output = shift(&store, work);
            active.done.insert(
                work.into(),
                Done::Finish {
                    note: output.join("finish.md").unwrap(),
                    decision: crate::record::FinishOutcome::Makeup {
                        makeup: output.join("makeup.json").unwrap(),
                        candidate: crate::record::Sealed {
                            reference: r("candidate.json"),
                            sha256: "a".repeat(64),
                        },
                        held: vec![],
                        revised: vec![],
                    },
                },
            );
        }
        let findings = shift(&store, "closing-check")
            .join("findings/a-story.md")
            .unwrap();
        let roles =
            accepted_roles(&store, &active, &slug, false, held_roles(), Some(findings)).unwrap();
        assert_eq!(
            serde_json::to_value(roles).unwrap(),
            json!({
                "observer": {"harness":"codex", "model":"observer"},
                "desk": {"harness":"codex", "model":"make-up"},
                "reporter": {"harness":"codex", "model":"reporter-2"},
                "writer": {"harness":"codex", "model":"writer-2"},
                "standards": {"harness":"codex", "model":"closing-check"}
            })
        );
    }

    #[test]
    fn held_reporting_and_writing_stay_until_replaced() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::new(dir.path());
        let mut active = ActiveDay::new("2026-10-25".parse().unwrap(), None, None);
        let slug = Slug::new("a-story").unwrap();
        let roles = accepted_roles(&store, &active, &slug, false, held_roles(), None).unwrap();
        assert_eq!(roles, held_roles());
        active.done.insert(
            "write-a-story-1".into(),
            Done::Write {
                article: shift(&store, "writer-today").join("article.json").unwrap(),
                page: r("preview/index.html"),
            },
        );
        let roles = accepted_roles(&store, &active, &slug, false, held_roles(), None).unwrap();
        assert_eq!(
            serde_json::to_value(roles).unwrap(),
            json!({
                "reporter": {"harness":"claude", "model":"claude-opus-5-5"},
                "writer": {"harness":"codex", "model":"writer-today"}
            })
        );
    }

    #[test]
    fn a_brief_named_output_names_its_latest_batch_writer_and_has_no_reporter() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::new(dir.path());
        let mut active = ActiveDay::new("2026-10-25".parse().unwrap(), None, None);
        let slug = Slug::new("output").unwrap();
        for round in [1, 2] {
            let article = shift(&store, &format!("briefs-{round}"))
                .join("briefs/output/article.json")
                .unwrap();
            active.done.insert(
                format!("write-briefs-{round}"),
                Done::WriteBriefs {
                    articles: BTreeMap::from([(slug.clone(), article)]),
                },
            );
        }
        let roles = accepted_roles(&store, &active, &slug, true, held_roles(), None).unwrap();
        assert_eq!(
            serde_json::to_value(roles).unwrap(),
            json!({
                "writer": {"harness":"codex", "model":"briefs-2"}
            })
        );
    }

    #[test]
    fn a_story_placed_as_a_brief_keeps_its_story_writer() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::new(dir.path());
        let mut active = ActiveDay::new("2026-10-25".parse().unwrap(), None, None);
        let slug = Slug::new("a-story").unwrap();
        active.done.insert(
            "write-a-story-1".into(),
            Done::Write {
                article: shift(&store, "story-writer").join("article.json").unwrap(),
                page: r("preview/index.html"),
            },
        );
        let roles = accepted_roles(&store, &active, &slug, true, BTreeMap::new(), None).unwrap();
        assert_eq!(
            serde_json::to_value(roles).unwrap(),
            json!({
                "writer": {"harness":"codex", "model":"story-writer"}
            })
        );
    }

    #[test]
    fn a_shift_names_the_harness_and_model_from_its_launch() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::new(dir.path());
        let output = Ref::new("days/2026-10-25/tasks/reporter-a-1/attempt-1/output").unwrap();
        store.write_json_once(
            &Ref::new("days/2026-10-25/tasks/reporter-a-1/attempt-1/launch.json").unwrap(),
            &json!({"argv":[],"cwd":"/","facts":{"role":"reporter","task":"reporter-a-1","harness":"codex","model":"gpt-6-astra","effort":"high"}}),
        ).unwrap();
        assert_eq!(
            launched(&store, &output).unwrap(),
            Launched {
                harness: Harness::Codex,
                model: "gpt-6-astra".into(),
            }
        );
    }

    #[test]
    fn a_missing_launch_names_the_shift_output() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::new(dir.path());
        let output = Ref::new("days/2026-10-25/tasks/reporter-a-1/attempt-1/output").unwrap();
        assert_eq!(
            launched(&store, &output).unwrap_err().to_string(),
            "the shift behind days/2026-10-25/tasks/reporter-a-1/attempt-1/output left no launch.json"
        );
    }
}

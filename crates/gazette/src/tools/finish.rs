//! The desk's finish: making up the edition or returning work, with the two
//! filings superseding each other.

use super::{Problems, ToolContext, write_output};
use crate::day::finishing::{Commissioned, commissions_beside_makeup, judge_returns};
use crate::handover::{Makeup, Returns};
use crate::ids::Slug;
use crate::json;
use std::fs;

/// Makes up the edition, withdrawing any returns filed earlier in the shift.
pub fn make_up(context: &ToolContext, makeup: Makeup) -> std::result::Result<String, Problems> {
    let articles: Vec<Slug> = context
        .stories
        .iter()
        .chain(&context.briefs)
        .cloned()
        .collect();
    let mut problems = makeup.check(&articles);
    problems.extend(makeup.empty_place(context.long_view.as_ref()));
    problems.extend(commissions_beside_makeup(
        &context.output,
        context.tools.iter().any(|tool| tool == "return_work"),
    ));
    if !problems.is_empty() {
        return Err(problems
            .into_iter()
            .map(|problem| problem.text().to_string())
            .collect());
    }
    write_output(context, "makeup.json", &json::to_bytes(&makeup))?;
    let mut text = "filed makeup.json".to_string();
    if withdraw(context, "returns.json")? {
        text.push_str("; withdrew returns.json");
    }
    Ok(text)
}

/// Returns work for a second round, withdrawing any makeup filed earlier in
/// the shift. A return may name a commission the desk has already filed in
/// this shift, and the commissions filed so far are judged as the acceptance
/// judges them. The returns new commissions imply are added when the shift
/// is accepted, so the list may be empty.
pub fn return_work(
    context: &ToolContext,
    returns: Returns,
) -> std::result::Result<String, Problems> {
    let (_, problems) = judge_returns(
        &context.output,
        &returns,
        &Commissioned {
            stories: &context.stories,
            briefs: &context.briefs,
            assignments: &context.assignments,
        },
    );
    if !problems.is_empty() {
        return Err(problems
            .into_iter()
            .map(|problem| problem.text().to_string())
            .collect());
    }
    write_output(context, "returns.json", &json::to_bytes(&returns))?;
    let mut text = "filed returns.json".to_string();
    if withdraw(context, "makeup.json")? {
        text.push_str("; withdrew makeup.json");
    }
    text.push_str("; new commissions filed beside this get their returns without being named");
    Ok(text)
}

/// Removes the other filing when it exists, saying whether it did.
fn withdraw(context: &ToolContext, name: &str) -> std::result::Result<bool, Problems> {
    let path = context.output.join(name);
    match fs::remove_file(&path) {
        Ok(()) => Ok(true),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(vec![format!("cannot withdraw {name}: {error}")]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::handover::{Return, Shift};
    use crate::tools::ShiftKind;
    use crate::tools::test_support::context;

    fn slug(name: &str) -> Slug {
        Slug::new(name).unwrap()
    }

    fn finish() -> (tempfile::TempDir, ToolContext) {
        let (dir, mut context) = context(ShiftKind::Finish);
        context.stories = vec![slug("client-arrives"), slug("registration-delay")];
        context.briefs = vec![slug("cache-rules")];
        context.assignments = vec![slug("client-arrives")];
        (dir, context)
    }

    fn makeup() -> Makeup {
        Makeup {
            lead: slug("client-arrives"),
            talker: None,
            long_view: Some(slug("registration-delay")),
            stories: vec![],
            briefs: vec![slug("cache-rules")],
            held: vec![],
            folded: vec![],
        }
    }

    #[test]
    fn a_makeup_lists_every_misplaced_and_unplaced_slug() {
        let (dir, context) = finish();
        let mut bad = makeup();
        bad.lead = slug("unknown");
        bad.briefs.clear();
        let problems = make_up(&context, bad).unwrap_err();
        assert_eq!(problems.len(), 3, "{problems:?}");
        assert!(problems[0].contains("\"unknown\""), "{problems:?}");
        assert!(
            problems
                .iter()
                .any(|p| p.contains("\"client-arrives\" unplaced")),
            "{problems:?}"
        );
        assert!(
            problems
                .iter()
                .any(|p| p.contains("\"cache-rules\" unplaced")),
            "{problems:?}"
        );
        assert!(!context.output.join("makeup.json").exists());
        drop(dir);
    }

    #[test]
    fn make_up_refuses_a_talker_and_files_no_talker() {
        let (dir, context) = finish();
        let mut talker = makeup();
        talker.talker = talker.long_view.take();
        assert_eq!(
            make_up(&context, talker).unwrap_err(),
            [
                "makeup.json places \"registration-delay\" as the talker; the front page has no talker's place, so place it as the long view, among the stories or in brief"
            ]
        );
        assert!(!context.output.join("makeup.json").exists());
        make_up(&context, makeup()).unwrap();
        let filed = fs::read(context.output.join("makeup.json")).unwrap();
        let value: serde_json::Value = serde_json::from_slice(&filed).unwrap();
        assert!(value.get("talker").is_none(), "{value}");
        assert_eq!(
            Makeup::parse(
                &filed,
                &[
                    slug("client-arrives"),
                    slug("registration-delay"),
                    slug("cache-rules")
                ]
            )
            .unwrap(),
            makeup()
        );
        drop(dir);
    }

    #[test]
    fn make_up_holds_the_long_views_place_for_its_story() {
        let (dir, mut context) = finish();
        context.long_view = Some(slug("registration-delay"));
        let mut in_brief = makeup();
        in_brief.long_view = None;
        in_brief.briefs.push(slug("registration-delay"));
        assert_eq!(
            make_up(&context, in_brief.clone()).unwrap_err(),
            [
                "makeup.json leaves the long view's place empty while \"registration-delay\" is neither held nor the lead; place a long view or hold it"
            ]
        );
        assert!(!context.output.join("makeup.json").exists());
        let mut held = in_brief.clone();
        held.briefs.pop();
        held.held.push(slug("registration-delay"));
        make_up(&context, held).unwrap();
        context.long_view = None;
        make_up(&context, in_brief).unwrap();
        drop(dir);
    }

    #[test]
    fn a_finish_commissions_no_long_view() {
        let (dir, context) = finish();
        std::fs::create_dir_all(context.output.join("long-view")).unwrap();
        std::fs::write(
            context.output.join("long-view/client-pattern.md"),
            "Show the client's pattern.\n",
        )
        .unwrap();
        let refused = "long-view/client-pattern.md would commission a long view, which only the news conference commissions; remove it, and place any of the day's full stories as the long view";
        assert_eq!(make_up(&context, makeup()).unwrap_err(), [refused]);
        assert_eq!(
            return_work(
                &context,
                Returns {
                    returns: vec![Return {
                        shift: Shift::Report,
                        story: "client-arrives".into(),
                    }],
                },
            )
            .unwrap_err(),
            [refused]
        );
        assert!(!context.output.join("makeup.json").exists());
        assert!(!context.output.join("returns.json").exists());
        drop(dir);
    }

    #[test]
    fn make_up_and_return_work_supersede_each_other() {
        let (dir, context) = finish();
        let returns = Returns {
            returns: vec![Return {
                shift: Shift::Report,
                story: "client-arrives".into(),
            }],
        };
        let text = return_work(&context, returns.clone()).unwrap();
        assert_eq!(
            text,
            "filed returns.json; new commissions filed beside this get their returns without being named"
        );
        let text = make_up(&context, makeup()).unwrap();
        assert_eq!(text, "filed makeup.json; withdrew returns.json");
        assert!(!context.output.join("returns.json").exists());
        assert!(context.output.join("makeup.json").is_file());
        let text = return_work(&context, returns).unwrap();
        assert_eq!(
            text,
            "filed returns.json; withdrew makeup.json; new commissions filed beside this get their returns without being named"
        );
        assert!(!context.output.join("makeup.json").exists());
        drop(dir);
    }

    #[test]
    fn return_work_accepts_an_empty_list() {
        let (dir, context) = finish();
        return_work(&context, Returns { returns: vec![] }).unwrap();
        assert!(context.output.join("returns.json").is_file());
        drop(dir);
    }

    #[test]
    fn return_work_accepts_a_return_of_a_commission_filed_in_the_shift() {
        let (dir, context) = finish();
        std::fs::create_dir_all(context.output.join("assignments")).unwrap();
        std::fs::write(
            context.output.join("assignments/late-release.md"),
            "Establish what the late release changes.\n",
        )
        .unwrap();
        std::fs::create_dir_all(context.output.join("briefs")).unwrap();
        std::fs::write(context.output.join("briefs/late-note.md"), "Note it.\n").unwrap();
        return_work(
            &context,
            Returns {
                returns: vec![
                    Return {
                        shift: Shift::Report,
                        story: "late-release".into(),
                    },
                    Return {
                        shift: Shift::Write,
                        story: "briefs".into(),
                    },
                ],
            },
        )
        .unwrap();
        let problems = return_work(
            &context,
            Returns {
                returns: vec![Return {
                    shift: Shift::Report,
                    story: "never-filed".into(),
                }],
            },
        )
        .unwrap_err();
        assert_eq!(problems.len(), 1, "{problems:?}");
        drop(dir);
    }

    #[test]
    fn return_work_refuses_every_commission_acceptance_would_refuse() {
        let (dir, context) = finish();
        let write = |name: &str| {
            let path = context.output.join(name);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, "Establish it.\n").unwrap();
        };
        write("assignments/registration-delay.md");
        write("assignments/late-release.md");
        write("briefs/late-release.md");
        let problems = return_work(&context, Returns { returns: vec![] }).unwrap_err();
        assert_eq!(problems.len(), 2, "{problems:?}");
        assert!(
            problems
                .iter()
                .any(|p| p.contains("\"registration-delay\" is already commissioned today")),
            "{problems:?}"
        );
        assert!(
            problems.iter().any(|p| p.contains("commissioned in both")),
            "{problems:?}"
        );
        write("budget-stories/Bad Slug.md");
        let problems = return_work(&context, Returns { returns: vec![] }).unwrap_err();
        assert_eq!(problems.len(), 3, "{problems:?}");
        assert!(!context.output.join("returns.json").exists());
        drop(dir);
    }

    #[test]
    fn make_up_refuses_beside_commission_files() {
        let (dir, context) = finish();
        std::fs::create_dir_all(context.output.join("briefs")).unwrap();
        std::fs::write(context.output.join("briefs/late-note.md"), "Note it.\n").unwrap();
        let problems = make_up(&context, makeup()).unwrap_err();
        assert_eq!(problems.len(), 1, "{problems:?}");
        assert!(problems[0].contains("briefs/late-note.md"), "{problems:?}");
        assert!(!context.output.join("makeup.json").exists());
        drop(dir);
    }

    #[test]
    fn return_work_lists_every_bad_return() {
        let (dir, context) = finish();
        let problems = return_work(
            &context,
            Returns {
                returns: vec![
                    Return {
                        shift: Shift::Write,
                        story: "cache-rules".into(),
                    },
                    Return {
                        shift: Shift::Report,
                        story: "registration-delay".into(),
                    },
                ],
            },
        )
        .unwrap_err();
        assert_eq!(problems.len(), 2, "{problems:?}");
        drop(dir);
    }
}

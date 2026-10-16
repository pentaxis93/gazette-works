//! The desk's finish: making up the edition or returning work, with the two
//! filings superseding each other.

use super::{Problems, ToolContext, write_output};
use crate::handover::{Makeup, Returnable, Returns};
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
    let problems = makeup.check(&articles);
    if !problems.is_empty() {
        return Err(problems);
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
/// this shift. The returns new commissions imply are added when the shift is
/// accepted, so the list may be empty.
pub fn return_work(
    context: &ToolContext,
    returns: Returns,
) -> std::result::Result<String, Problems> {
    let filed = |directory: &str| {
        crate::day::conference::commissions(&context.output, directory).unwrap_or_default()
    };
    let assignments: Vec<Slug> = context
        .assignments
        .iter()
        .cloned()
        .chain(filed("assignments"))
        .collect();
    let stories: Vec<Slug> = context
        .stories
        .iter()
        .cloned()
        .chain(filed("budget-stories"))
        .collect();
    let briefs: Vec<Slug> = context
        .briefs
        .iter()
        .cloned()
        .chain(filed("briefs"))
        .collect();
    let problems = returns.check(&Returnable {
        assignments: &assignments,
        stories: &stories,
        briefs: &briefs,
    });
    if !problems.is_empty() {
        return Err(problems);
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
    use crate::roles::Round;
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
        context.round = Some(Round::First);
        (dir, context)
    }

    fn makeup() -> Makeup {
        Makeup {
            lead: slug("client-arrives"),
            talker: Some(slug("registration-delay")),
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

//! The copy desk's tool: one article's links, checked as they are filed and
//! saved under the article's key.

use super::args::FileMarks;
use super::{Problems, ToolContext, store, write_output};
use crate::copy_desk::{self, DayArticle};
use crate::json;
use crate::marks::{self, ArticleMarks};
use crate::publish::candidate;

/// The output directory's folder of filings, one `<key>.json` for each
/// article.
pub const MARKS: &str = "marks";

/// Checks one article's links against its running text and its allowed set,
/// and saves them under its key, replacing an earlier filing; or names every
/// problem and saves nothing.
pub fn file_marks(context: &ToolContext, args: FileMarks) -> std::result::Result<String, Problems> {
    let store = store(context);
    let sealed = context
        .edition
        .as_ref()
        .ok_or_else(|| vec!["this shift has no sealed edition to link".to_string()])?;
    let fail = |error: crate::error::Error| vec![error.to_string()];
    let edition = candidate::verify_edition(&store, sealed).map_err(fail)?;
    let articles = copy_desk::articles(&store, &edition).map_err(fail)?;
    let Some(article) = articles
        .iter()
        .find(|article| article.key.as_str() == args.article)
    else {
        let keys: Vec<&str> = articles
            .iter()
            .map(|article| article.key.as_str())
            .collect();
        return Err(vec![format!(
            "no article of the edition has the key {:?}; the keys are {}",
            args.article,
            keys.join(", ")
        )]);
    };
    let own_pages = copy_desk::own_pages(&store, &edition, &context.published).map_err(fail)?;
    let allowed = copy_desk::allowed(article, &own_pages);
    let filing = ArticleMarks { links: args.links };
    let checked = marks::check(&article.article, &filing, &allowed);
    if !checked.problems.is_empty() {
        return Err(checked
            .problems
            .into_iter()
            .map(|problem| problem.sentence)
            .collect());
    }
    write_output(
        context,
        &format!("{MARKS}/{}.json", article.key),
        &json::to_bytes(&filing),
    )?;
    let mut answer = if filing.links.is_empty() {
        format!("filed {} as read, with nothing linked", article.key)
    } else {
        let mut answer = format!("filed the links of {}:", article.key);
        for link in &filing.links {
            let name = allowed
                .get(&link.address)
                .map(marks::Target::name)
                .unwrap_or_default();
            answer.push_str(&format!(
                "\n- {:?} leads to {name}, {}",
                link.words, link.address
            ));
        }
        answer
    };
    let unfiled = unfiled(context, &articles);
    if unfiled.is_empty() {
        answer.push_str("\nevery article of the edition is filed");
    } else {
        answer.push_str(&format!("\nstill to file: {}", unfiled.join(", ")));
    }
    Ok(answer)
}

/// The keys of the articles with no filing in the output directory yet.
fn unfiled<'a>(context: &ToolContext, articles: &'a [DayArticle]) -> Vec<&'a str> {
    articles
        .iter()
        .filter(|article| {
            !context
                .output
                .join(MARKS)
                .join(format!("{}.json", article.key))
                .is_file()
        })
        .map(|article| article.key.as_str())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::coverage::Coverage;
    use crate::ids::{EditionDate, Slug, StoryId};
    use crate::marks::Link;
    use crate::publish::candidate::{Edition, Placed};
    use crate::tools::ShiftKind;
    use crate::tools::test_support::{context, hold_source};
    use std::collections::BTreeMap;
    use std::fs;

    /// A copy desk's context over a sealed edition of a lead and a brief,
    /// the lead citing one held source at https://source.invalid/item.
    fn copy_desk() -> (tempfile::TempDir, ToolContext) {
        let (dir, mut context) = context(ShiftKind::CopyDesk);
        let store = store(&context);
        let citation = hold_source(&context.newsroom);
        Coverage::default().save(&store).unwrap();
        let date: EditionDate = "2026-10-16".parse().unwrap();
        let placed = |slug: &str| {
            let slug = Slug::new(slug).unwrap();
            Placed {
                story: StoryId::of(&date, &slug),
                slug,
                article: crate::store::Ref::new("unused.json").unwrap(),
                article_sha256: String::new(),
                sources: vec![],
            }
        };
        let lead = serde_json::json!({
            "title": "Escape Wheel ships seven faces",
            "standfirst": "Each runs as code.",
            "body": [
                {"type": "paragraph", "text": "Escape Wheel ships Cupel. It names today\u{2019}s lead.", "citations": [citation]},
                {"type": "paragraph", "text": "Cupel ticks."}
            ]
        });
        let brief = serde_json::json!({
            "title": "A brief",
            "standfirst": "Briefly.",
            "body": [{"type": "paragraph", "text": "Escape Wheel ships faces."}]
        });
        let edition = Edition {
            date,
            lead: placed("escape-wheel"),
            talker: None,
            long_view: None,
            stories: vec![],
            briefs: vec![placed("a-brief")],
            snapshot: None,
            corrections: vec![],
        };
        let articles = BTreeMap::from([
            (
                Slug::new("escape-wheel").unwrap(),
                serde_json::to_vec(&lead).unwrap(),
            ),
            (
                Slug::new("a-brief").unwrap(),
                serde_json::to_vec(&brief).unwrap(),
            ),
        ]);
        let selection =
            candidate::record_edition(&store, &edition, &articles, &BTreeMap::new()).unwrap();
        context.edition = Some(candidate::sealed_edition(&store, &selection).unwrap());
        (dir, context)
    }

    fn link(words: &str, address: &str) -> Link {
        Link {
            words: words.into(),
            address: address.into(),
            occurrence: None,
        }
    }

    fn file(context: &ToolContext, article: &str, links: Vec<Link>) -> Result<String, Problems> {
        file_marks(
            context,
            FileMarks {
                article: article.into(),
                links,
            },
        )
    }

    fn saved(context: &ToolContext, key: &str) -> Option<ArticleMarks> {
        let path = context.output.join(MARKS).join(format!("{key}.json"));
        fs::read(path)
            .ok()
            .map(|bytes| serde_json::from_slice(&bytes).unwrap())
    }

    #[test]
    fn a_filing_is_saved_under_the_articles_key_and_answered_as_a_reader_would_name_it() {
        let (_dir, context) = copy_desk();
        let links = vec![link("Escape Wheel", "https://source.invalid/item")];
        let answer = file(&context, "2026-10-16-escape-wheel", links.clone()).unwrap();
        assert_eq!(
            answer,
            "filed the links of 2026-10-16-escape-wheel:\n- \"Escape Wheel\" leads to retained public source, https://source.invalid/item\nstill to file: 2026-10-16-a-brief"
        );
        assert_eq!(
            saved(&context, "2026-10-16-escape-wheel"),
            Some(ArticleMarks { links })
        );
        let answer = file(
            &context,
            "2026-10-16-a-brief",
            vec![link("Escape Wheel", "/stories/2026-10-16-escape-wheel/")],
        )
        .unwrap();
        assert_eq!(
            answer,
            "filed the links of 2026-10-16-a-brief:\n- \"Escape Wheel\" leads to Escape Wheel ships seven faces, /stories/2026-10-16-escape-wheel/\nevery article of the edition is filed"
        );
    }

    #[test]
    fn a_later_filing_replaces_the_earlier_one() {
        let (_dir, context) = copy_desk();
        file(
            &context,
            "2026-10-16-escape-wheel",
            vec![link("Escape Wheel", "https://source.invalid/item")],
        )
        .unwrap();
        let later = vec![link("Cupel", "https://source.invalid/item")];
        file(&context, "2026-10-16-escape-wheel", later.clone()).unwrap();
        assert_eq!(
            saved(&context, "2026-10-16-escape-wheel"),
            Some(ArticleMarks { links: later })
        );
    }

    #[test]
    fn an_empty_filing_is_accepted() {
        let (_dir, context) = copy_desk();
        let answer = file(&context, "2026-10-16-a-brief", vec![]).unwrap();
        assert_eq!(
            answer,
            "filed 2026-10-16-a-brief as read, with nothing linked\nstill to file: 2026-10-16-escape-wheel"
        );
        assert_eq!(
            saved(&context, "2026-10-16-a-brief"),
            Some(ArticleMarks::default())
        );
    }

    #[test]
    fn every_problem_is_answered_and_nothing_is_saved() {
        let (_dir, context) = copy_desk();
        let problems = file(
            &context,
            "2026-10-16-escape-wheel",
            vec![
                link("Escape Wheel", "https://elsewhere.invalid/"),
                link("Cupel. It names", "https://source.invalid/item"),
            ],
        )
        .unwrap_err();
        assert_eq!(problems.len(), 2, "{problems:?}");
        assert!(
            problems[0].contains("https://elsewhere.invalid/"),
            "{problems:?}"
        );
        assert!(problems[1].contains("end of a sentence"), "{problems:?}");
        assert_eq!(saved(&context, "2026-10-16-escape-wheel"), None);
        assert!(!context.output.join(MARKS).exists());
    }

    #[test]
    fn a_key_that_names_no_article_is_refused_with_the_keys_that_do() {
        let (_dir, context) = copy_desk();
        let problems = file(&context, "2026-10-16-elsewhere", vec![]).unwrap_err();
        assert_eq!(
            problems,
            [
                "no article of the edition has the key \"2026-10-16-elsewhere\"; the keys are 2026-10-16-escape-wheel, 2026-10-16-a-brief"
            ]
        );
    }

    #[test]
    fn the_answer_names_the_articles_still_unfiled() {
        let (_dir, context) = copy_desk();
        let answer = file(&context, "2026-10-16-escape-wheel", vec![]).unwrap();
        assert!(
            answer.ends_with("\nstill to file: 2026-10-16-a-brief"),
            "{answer}"
        );
        let answer = file(&context, "2026-10-16-a-brief", vec![]).unwrap();
        assert!(
            answer.ends_with("\nevery article of the edition is filed"),
            "{answer}"
        );
    }
}

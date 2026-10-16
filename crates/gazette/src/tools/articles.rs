//! Filing an article, a brief or a revision: the runtime parses, renders and
//! answers with the preview or with every problem.

use super::args::{FileArticle, FileBrief, ReviseArticle};
use super::{Problems, ToolContext, store, write_output};
use crate::article::Article;
use crate::ids::{Slug, StoryId};
use crate::json;
use crate::render;

/// Files the writer's or the correction's article and renders its preview.
pub fn file_article(
    context: &ToolContext,
    args: FileArticle,
) -> std::result::Result<String, Problems> {
    let Some(story) = context.story.clone() else {
        return Err(vec!["this shift files no story article".into()]);
    };
    check(context, &args.article, &story)?;
    write_output(context, "article.json", &json::to_bytes(&args.article))?;
    let preview = context.output.join("preview");
    render::render_to_directory(
        &store(context),
        &context.output.join("article.json"),
        &story,
        &preview,
        &context.base_url,
        None,
    )
    .map_err(|problem| vec![problem])?;
    Ok(format!(
        "filed article.json; preview at {}",
        preview.join(render::page_path(&story)).display()
    ))
}

/// Files one brief of the day and names the briefs still to file.
pub fn file_brief(context: &ToolContext, args: FileBrief) -> std::result::Result<String, Problems> {
    if !context.briefs.contains(&args.slug) {
        return Err(vec![format!("{} is not a brief of the day", args.slug)]);
    }
    let story = StoryId::of(&context.date, &args.slug);
    check(context, &args.article, &story)?;
    let relative = format!("briefs/{}/article.json", args.slug);
    write_output(context, &relative, &json::to_bytes(&args.article))?;
    let owed: Vec<String> = context
        .briefs
        .iter()
        .filter(|slug| {
            !context
                .output
                .join(format!("briefs/{slug}/article.json"))
                .is_file()
        })
        .map(Slug::to_string)
        .collect();
    let mut text = format!("filed {relative}");
    if !owed.is_empty() {
        text.push_str(&format!("\nbriefs still to file: {}", owed.join(", ")));
    }
    Ok(text)
}

/// Files the desk's revision of a story or brief of the day.
pub fn revise_article(
    context: &ToolContext,
    args: ReviseArticle,
) -> std::result::Result<String, Problems> {
    let story = StoryId::of(&context.date, &args.slug);
    let is_story = context.stories.contains(&args.slug);
    if !is_story && !context.briefs.contains(&args.slug) {
        return Err(vec![format!(
            "{} names neither a story nor a brief of the day",
            args.slug
        )]);
    }
    check(context, &args.article, &story)?;
    let relative = format!("articles/{}/article.json", args.slug);
    write_output(context, &relative, &json::to_bytes(&args.article))?;
    if is_story {
        let directory = context.output.join("articles").join(args.slug.as_str());
        render::render_to_directory(
            &store(context),
            &directory.join("article.json"),
            &story,
            &directory.join("preview"),
            &context.base_url,
            None,
        )
        .map_err(|problem| vec![problem])?;
    }
    Ok(format!("filed {relative}"))
}

/// Every problem with an article: what its own rules refuse, then what the
/// held evidence cannot answer for.
fn check(
    context: &ToolContext,
    article: &Article,
    story: &StoryId,
) -> std::result::Result<(), Problems> {
    let mut problems = Vec::new();
    if let Err(problem) = Article::parse(&json::to_bytes(article)) {
        problems.push(problem);
    }
    if let Err(problem) = render::render(
        &store(context),
        article,
        story,
        &context.base_url,
        None,
        None,
    ) {
        problems.push(problem);
    }
    if problems.is_empty() {
        Ok(())
    } else {
        Err(problems)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::article::Element;
    use crate::tools::ShiftKind;
    use crate::tools::test_support::{context, hold_source};
    use std::fs;

    fn article(title: &str, citation: &str) -> Article {
        Article {
            title: title.into(),
            standfirst: "A standfirst.".into(),
            body: vec![Element::Paragraph {
                text: "A paragraph.".into(),
                citations: vec![citation.into()],
            }],
            disclosure: "Gazette reports on the forge of which it is a part.".into(),
        }
    }

    #[test]
    fn an_article_is_filed_and_previewed() {
        let (dir, mut context) = context(ShiftKind::Write);
        context.story = Some("2026-10-16-client-arrives".parse().unwrap());
        let held = hold_source(&context.newsroom);
        let text = file_article(
            &context,
            FileArticle {
                article: article("The code moves house", &held),
            },
        )
        .unwrap();
        let preview = context
            .output
            .join("preview/stories/2026-10-16-client-arrives/index.html");
        assert_eq!(
            text,
            format!("filed article.json; preview at {}", preview.display())
        );
        assert!(preview.is_file());
        Article::parse(&fs::read(context.output.join("article.json")).unwrap()).unwrap();
        drop(dir);
    }

    #[test]
    fn an_article_with_two_problems_is_refused_with_both() {
        let (dir, mut context) = context(ShiftKind::Write);
        context.story = Some("2026-10-16-client-arrives".parse().unwrap());
        let problems = file_article(
            &context,
            FileArticle {
                article: article("  ", "evidence/sources/missing.json"),
            },
        )
        .unwrap_err();
        assert_eq!(problems.len(), 2, "{problems:?}");
        assert!(problems[0].contains("title"), "{problems:?}");
        assert!(problems[1].contains("missing.json"), "{problems:?}");
        assert!(!context.output.join("article.json").exists());
        drop(dir);
    }

    #[test]
    fn a_brief_answer_names_the_briefs_still_owed() {
        let (dir, mut context) = context(ShiftKind::WriteBriefs);
        context.briefs = vec![Slug::new("a").unwrap(), Slug::new("b").unwrap()];
        let held = hold_source(&context.newsroom);
        let text = file_brief(
            &context,
            FileBrief {
                slug: Slug::new("a").unwrap(),
                article: article("Brief a", &held),
            },
        )
        .unwrap();
        assert_eq!(text, "filed briefs/a/article.json\nbriefs still to file: b");
        let text = file_brief(
            &context,
            FileBrief {
                slug: Slug::new("b").unwrap(),
                article: article("Brief b", &held),
            },
        )
        .unwrap();
        assert_eq!(text, "filed briefs/b/article.json");
        let problems = file_brief(
            &context,
            FileBrief {
                slug: Slug::new("c").unwrap(),
                article: article("Brief c", &held),
            },
        )
        .unwrap_err();
        assert_eq!(problems, ["c is not a brief of the day"]);
        drop(dir);
    }

    #[test]
    fn revising_a_name_that_is_neither_story_nor_brief_is_refused() {
        let (dir, mut context) = context(ShiftKind::Finish);
        context.stories = vec![Slug::new("lead").unwrap()];
        context.briefs = vec![Slug::new("note").unwrap()];
        let held = hold_source(&context.newsroom);
        let problems = revise_article(
            &context,
            ReviseArticle {
                slug: Slug::new("other").unwrap(),
                article: article("Other", &held),
            },
        )
        .unwrap_err();
        assert_eq!(
            problems,
            ["other names neither a story nor a brief of the day"]
        );
        let text = revise_article(
            &context,
            ReviseArticle {
                slug: Slug::new("lead").unwrap(),
                article: article("Lead", &held),
            },
        )
        .unwrap();
        assert_eq!(text, "filed articles/lead/article.json");
        assert!(
            context
                .output
                .join("articles/lead/preview/stories/2026-10-16-lead/index.html")
                .is_file()
        );
        let text = revise_article(
            &context,
            ReviseArticle {
                slug: Slug::new("note").unwrap(),
                article: article("Note", &held),
            },
        )
        .unwrap();
        assert_eq!(text, "filed articles/note/article.json");
        assert!(!context.output.join("articles/note/preview").exists());
        drop(dir);
    }
}

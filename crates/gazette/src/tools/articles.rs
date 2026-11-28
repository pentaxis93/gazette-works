//! Filing an article, a brief or a revision: the runtime parses, renders and
//! answers with the preview or with every problem.

use super::args::{FileArticle, FileBrief, ReviseArticle};
use super::sources::real_directories;
use super::{Problems, ShiftKind, ToolContext, store, write_output};
use crate::article::Article;
use crate::ids::{Slug, StoryId};
use crate::json;
use crate::render;
use std::fs;
use std::path::{Path, PathBuf};

/// Files the writer's or the correction's article and renders its preview.
pub fn file_article(
    context: &ToolContext,
    args: FileArticle,
) -> std::result::Result<String, Problems> {
    let Some(story) = context.story.clone() else {
        return Err(vec!["this shift files no story article".into()]);
    };
    check(context, &args.article, &story)?;
    let bytes = json::to_bytes(&args.article);
    // A correction previews with the notice already filed beside it.
    let notice = (context.shift == ShiftKind::Correct)
        .then(|| fs::read_to_string(context.output.join("notice.md")).ok())
        .flatten()
        .filter(|notice| !notice.trim().is_empty());
    let preview = preview(context, Path::new(""), &bytes, &story, notice.as_deref())?;
    write_output(context, "article.json", &bytes)?;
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
    let bytes = json::to_bytes(&args.article);
    let directory = Path::new("articles").join(args.slug.as_str());
    if is_story {
        preview(context, &directory, &bytes, &story, None)?;
    }
    let relative = format!("articles/{}/article.json", args.slug);
    write_output(context, &relative, &bytes)?;
    Ok(format!("filed {relative}"))
}

/// Renders the article's preview in `preview/` under `directory` of the
/// output, before the article itself is written, and returns its path.
fn preview(
    context: &ToolContext,
    directory: &Path,
    bytes: &[u8],
    story: &StoryId,
    notice: Option<&str>,
) -> std::result::Result<PathBuf, Problems> {
    let directory = real_directories(&context.output, directory).map_err(|error| {
        vec![format!(
            "cannot write the preview under {}: {error}",
            directory.display()
        )]
    })?;
    let preview = directory.join("preview");
    render::render_bytes_to_directory(
        &store(context),
        bytes,
        story,
        &preview,
        &context.base_url,
        notice,
    )
    .map_err(|problem| vec![problem])?;
    Ok(preview)
}

/// Every problem with an article: what its own rules refuse, then what the
/// held evidence cannot answer for.
fn check(
    context: &ToolContext,
    article: &Article,
    story: &StoryId,
) -> std::result::Result<(), Problems> {
    let mut problems = article.problems();
    problems.extend(render::evidence_problems(&store(context), article));
    if problems.is_empty() {
        // Whatever else the page itself refuses.
        render::render(
            &store(context),
            article,
            story,
            &context.base_url,
            None,
            None,
            render::Footer::Preview,
            render::Links::default(),
        )
        .map_err(|problem| vec![problem])?;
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
            disclosure: Some("Gazette reports on the forge of which it is a part.".into()),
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
    fn a_corrected_article_is_previewed_with_the_notice_filed_beside_it() {
        let (dir, mut context) = context(ShiftKind::Correct);
        context.story = Some("2026-10-15-client-arrives".parse().unwrap());
        let held = hold_source(&context.newsroom);
        let file = |context: &ToolContext| {
            file_article(
                context,
                FileArticle {
                    article: article("The code moves house", &held),
                },
            )
            .unwrap();
            fs::read_to_string(
                context
                    .output
                    .join("preview/stories/2026-10-15-client-arrives/index.html"),
            )
            .unwrap()
        };
        assert!(!file(&context).contains(r#"class="correction""#));
        fs::write(
            context.output.join("notice.md"),
            "A Gazette story on October 15 named the wrong release.\n",
        )
        .unwrap();
        let page = file(&context);
        assert!(page.contains(r#"class="correction""#), "{page}");
        assert!(
            page.contains("A Gazette story on October 15 named the wrong release."),
            "{page}"
        );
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
    fn every_problem_of_an_article_is_refused_at_once() {
        let (dir, mut context) = context(ShiftKind::Write);
        context.story = Some("2026-10-16-client-arrives".parse().unwrap());
        let mut filed = article("  ", "evidence/sources/missing.json");
        filed.standfirst = " ".into();
        filed.body.push(Element::Figure {
            asset: "evidence/assets/missing.png".into(),
            alt: "Alt".into(),
            caption: "Caption".into(),
            citations: vec!["evidence/sources/other.json".into()],
        });
        let problems = file_article(&context, FileArticle { article: filed }).unwrap_err();
        assert_eq!(problems.len(), 5, "{problems:#?}");
        assert!(
            problems.iter().any(|p| p.contains("standfirst")),
            "{problems:?}"
        );
        assert!(
            problems.iter().any(|p| p.contains("other.json")),
            "{problems:?}"
        );
        assert!(
            problems.iter().any(|p| p.contains("missing.png")),
            "{problems:?}"
        );
        drop(dir);
    }

    #[test]
    fn a_filing_whose_preview_cannot_be_written_leaves_no_article() {
        let (dir, mut context) = context(ShiftKind::Write);
        context.story = Some("2026-10-16-client-arrives".parse().unwrap());
        let held = hold_source(&context.newsroom);
        fs::create_dir_all(context.output.join("preview")).unwrap();
        fs::write(context.output.join("preview/notes.md"), b"the role's own").unwrap();
        let problems = file_article(
            &context,
            FileArticle {
                article: article("The code moves house", &held),
            },
        )
        .unwrap_err();
        assert_eq!(problems.len(), 1, "{problems:?}");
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

//! The published stories and briefs, with their current headlines and correction notices.

use crate::article::Article;
use crate::corrections::{self, Resolution};
use crate::coverage::{Coverage, Version, VersionKind};
use crate::error::{Context, Error, Result};
use crate::ids::{EditionDate, StoryId};
use crate::render::long_date;
use crate::store::{Ref, Store};

pub const PAGE: &str = "published.md";

pub fn render(store: &Store, coverage: &Coverage) -> Result<String> {
    let mut page = String::from("# What Gazette has published\n\n");
    if coverage.stories.is_empty() {
        page.push_str("Gazette has published nothing yet.\n");
        return Ok(page);
    }
    for story in &coverage.stories {
        let version = story.versions.get(story.current).ok_or_else(|| {
            Error::new(format!(
                "{} has no current published version",
                story.story_id
            ))
        })?;
        let (article, _) = Article::parse_retained(&store.read(&version.article)?)
            .context(|| format!("cannot read published article {}", version.article))?;
        page.push_str(&format!("## {}\n\n", story.story_id));
        if let Some(date) = story.story_id.date() {
            let kind = if version.page.starts_with("editions/") {
                "A brief"
            } else {
                "A story"
            };
            page.push_str(&format!("{kind} published on {}: ", long_date(date.date())));
        }
        page.push_str(&format!("“{}”. {}\n\n", article.title, article.standfirst));
        if version.kind == VersionKind::Correction {
            let notice = correction_notice(store, &story.story_id, version)?;
            page.push_str(&format!("Corrected: {}\n\n", notice.trim()));
        }
    }
    Ok(page)
}

pub fn ids(coverage: &Coverage) -> Vec<StoryId> {
    coverage
        .stories
        .iter()
        .map(|story| story.story_id.clone())
        .collect()
}

pub fn write_day_page(store: &Store, date: &EditionDate) -> Result<Ref> {
    let page = render(store, &Coverage::load(store)?)?;
    let reference = Ref::new(format!("days/{date}/{PAGE}"))?;
    store.replace(&reference, page.as_bytes())?;
    Ok(reference)
}

fn correction_notice(store: &Store, story: &StoryId, version: &Version) -> Result<String> {
    let directory = Ref::new("corrections/resolved")?;
    for name in store.list(&directory)? {
        let Some(id) = name.strip_suffix(".json") else {
            continue;
        };
        let resolution: Resolution = store.read_json(&directory.join(&name)?)?;
        if resolution.receipt != version.receipt {
            continue;
        }
        let queued = corrections::queued(store, id)?;
        if queued.story_id == *story {
            return String::from_utf8(store.read(&queued.notice)?)
                .context(|| format!("cannot read correction notice {}", queued.notice));
        }
    }
    Err(Error::new(format!(
        "{story} has no resolved correction notice for {}",
        version.receipt
    )))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::corrections;
    use crate::coverage::{Coverage, Story, Version, VersionKind};
    use crate::publish::Receipted;
    use crate::store::{Ref, Store};
    use time::OffsetDateTime;

    fn fixture() -> (tempfile::TempDir, Store, Coverage) {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::new(dir.path());
        for (name, headline, standfirst) in [
            (
                "original",
                "A hypothetical client arrives",
                "The trial opens to readers.",
            ),
            (
                "corrected",
                "A hypothetical client reaches ten readers",
                "The trial has ten readers, not twenty.",
            ),
        ] {
            store.write_json_once(&Ref::new(format!("articles/{name}.json")).unwrap(), &serde_json::json!({
                "title": headline,
                "standfirst": standfirst,
                "body": [{"type": "paragraph", "text": "A hypothetical reporting example."}],
                "disclosure": "This is a hypothetical article.",
                "uncertainty": "The trial's next step is unknown."
            })).unwrap();
        }
        let version = Version {
            kind: VersionKind::Article,
            article: Ref::new("articles/original.json").unwrap(),
            sources: Vec::new(),
            receipt: Ref::new("publications/original/receipt.json").unwrap(),
            release: "original".into(),
            page: "stories/2026-10-15-client-arrives/index.html".into(),
        };
        let corrected = Version {
            kind: VersionKind::Correction,
            article: Ref::new("articles/corrected.json").unwrap(),
            receipt: Ref::new("publications/a/receipt.json").unwrap(),
            release: "a".into(),
            page: "stories/2026-10-15-client-count/index.html".into(),
            ..version.clone()
        };
        let coverage = Coverage {
            stories: vec![
                Story {
                    story_id: "2026-10-15-client-arrives".parse().unwrap(),
                    current: 0,
                    versions: vec![version.clone()],
                },
                Story {
                    story_id: "2026-10-15-trial-brief".parse().unwrap(),
                    current: 0,
                    versions: vec![Version {
                        page: "editions/2026-10-15/index.html".into(),
                        ..version.clone()
                    }],
                },
                Story {
                    story_id: "2026-10-15-client-count".parse().unwrap(),
                    current: 1,
                    versions: vec![version, corrected.clone()],
                },
            ],
        };
        let id = corrections::queue(
            &store,
            &"2026-10-15".parse().unwrap(),
            &coverage.stories[2].story_id,
            "Wrong.\n",
            OffsetDateTime::UNIX_EPOCH,
            0,
        )
        .unwrap();
        corrections::resolve(
            &store,
            &id,
            &Receipted {
                receipt: corrected.receipt,
                release: corrected.release,
                page: corrected.page,
            },
        )
        .unwrap();
        (dir, store, coverage)
    }

    #[test]
    fn nothing_published_is_one_sentence() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::new(dir.path());
        assert_eq!(
            render(&store, &Coverage::default()).unwrap(),
            "# What Gazette has published\n\nGazette has published nothing yet.\n"
        );
        assert!(ids(&Coverage::default()).is_empty());
    }

    #[test]
    fn each_story_and_brief_prints_its_id_date_headline_and_standfirst() {
        let (_dir, store, coverage) = fixture();
        assert_eq!(
            render(&store, &coverage).unwrap(),
            concat!(
                "# What Gazette has published\n\n",
                "## 2026-10-15-client-arrives\n\nA story published on October 15, 2026: “A hypothetical client arrives”. The trial opens to readers.\n\n",
                "## 2026-10-15-trial-brief\n\nA brief published on October 15, 2026: “A hypothetical client arrives”. The trial opens to readers.\n\n",
                "## 2026-10-15-client-count\n\nA story published on October 15, 2026: “A hypothetical client reaches ten readers”. The trial has ten readers, not twenty.\n\n",
                "Corrected: Wrong.\n\n"
            )
        );
        assert_eq!(
            ids(&coverage)
                .iter()
                .map(|id| id.as_str())
                .collect::<Vec<_>>(),
            vec![
                "2026-10-15-client-arrives",
                "2026-10-15-trial-brief",
                "2026-10-15-client-count"
            ]
        );
    }

    #[test]
    fn a_corrected_story_carries_its_notice() {
        let (_dir, store, coverage) = fixture();
        let id = corrections::queue(
            &store,
            &"2026-10-16".parse().unwrap(),
            &coverage.stories[0].story_id,
            "Another story.\n",
            OffsetDateTime::UNIX_EPOCH,
            0,
        )
        .unwrap();
        corrections::resolve(
            &store,
            &id,
            &Receipted {
                receipt: Ref::new("publications/a/receipt.json").unwrap(),
                release: "a".into(),
                page: coverage.stories[0].versions[0].page.clone(),
            },
        )
        .unwrap();
        let id = corrections::queue(
            &store,
            &"2026-10-16".parse().unwrap(),
            &coverage.stories[2].story_id,
            "Another receipt.\n",
            OffsetDateTime::UNIX_EPOCH,
            1,
        )
        .unwrap();
        corrections::resolve(
            &store,
            &id,
            &Receipted {
                receipt: Ref::new("publications/b/receipt.json").unwrap(),
                release: "b".into(),
                page: coverage.stories[2].versions[1].page.clone(),
            },
        )
        .unwrap();
        let page = render(&store, &coverage).unwrap();
        assert!(page.contains("Corrected: Wrong.\n\n"));
        assert!(!page.contains("Another story."));
        assert!(!page.contains("Another receipt."));
        assert_eq!(page.matches("Corrected:").count(), 1);
    }

    #[test]
    fn an_id_without_a_date_prints_the_headline_and_standfirst() {
        let (_dir, store, mut coverage) = fixture();
        coverage.stories.truncate(1);
        coverage.stories[0].story_id = "legacy-story".parse().unwrap();
        assert_eq!(
            render(&store, &coverage).unwrap(),
            "# What Gazette has published\n\n## legacy-story\n\n“A hypothetical client arrives”. The trial opens to readers.\n\n"
        );
    }

    #[test]
    fn the_day_page_is_written_under_the_day() {
        let (_dir, store, coverage) = fixture();
        coverage.save(&store).unwrap();
        let date = "2026-10-16".parse().unwrap();
        let reference = write_day_page(&store, &date).unwrap();
        assert_eq!(reference.as_str(), "days/2026-10-16/published.md");
        assert_eq!(
            String::from_utf8(store.read(&reference).unwrap()).unwrap(),
            render(&store, &coverage).unwrap()
        );
        Coverage::default().save(&store).unwrap();
        assert_eq!(write_day_page(&store, &date).unwrap(), reference);
        assert_eq!(
            store.read(&reference).unwrap(),
            b"# What Gazette has published\n\nGazette has published nothing yet.\n"
        );
    }
}

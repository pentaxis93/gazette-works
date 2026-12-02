//! The published stories and briefs, with the place each ran in, their
//! current headlines and correction notices.

use crate::article::Article;
use crate::corrections::{self, Resolution};
use crate::coverage::{Coverage, Story, Version, VersionKind};
use crate::error::{Context, Error, Result};
use crate::ids::{EditionDate, StoryId};
use crate::publish::candidate::Edition;
use crate::publish::release::Feed;
use crate::publish::{Intent, Receipt};
use crate::render::long_date;
use crate::store::{Ref, Store};
use std::collections::BTreeMap;

pub const PAGE: &str = "published.md";

/// The place a story ran in on the front page of its edition.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    Lead,
    LongView,
    Talker,
    AlsoToday,
    Brief,
}

pub fn render(store: &Store, coverage: &Coverage) -> Result<String> {
    let mut page = String::from("# What Gazette has published\n\n");
    if coverage.stories.is_empty() {
        page.push_str("Gazette has published nothing yet.\n");
        return Ok(page);
    }
    let mut editions = BTreeMap::new();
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
            let date = long_date(date.date());
            let brief = version.page.starts_with("editions/");
            let opening = match first_place(store, story, &mut editions) {
                Some(Place::Lead) => format!("The lead of {date}"),
                Some(Place::LongView) => format!("The long view of {date}"),
                Some(Place::Talker) => format!("The talker of {date}"),
                Some(Place::AlsoToday) => format!("A story under “Also today” on {date}"),
                Some(Place::Brief) => format!("A brief published on {date}"),
                None if brief => format!("A brief published on {date}"),
                None => format!("A story published on {date}"),
            };
            page.push_str(&format!("{opening}: "));
        }
        page.push_str(&format!("“{}”. {}\n\n", article.title, article.standfirst));
        if version.kind == VersionKind::Correction {
            let notice = correction_notice(store, &story.story_id, version)?;
            page.push_str(&format!("Corrected: {}\n\n", notice.trim()));
        }
    }
    Ok(page)
}

/// Where a story first ran: its place in the sealed edition its first
/// version was delivered with, found through that delivery's receipt and
/// intent, or, when the newsroom holds no such edition, the place the
/// delivery's own release gave it in its feed. A correction keeps the place,
/// since it reprints the story where it ran. `None` when neither says.
pub(crate) fn first_place(
    store: &Store,
    story: &Story,
    editions: &mut BTreeMap<Ref, Option<Edition>>,
) -> Option<Place> {
    sealed_place(store, story, editions).or_else(|| released_place(store, story))
}

/// The place the release of a story's first delivery gave it in its feed.
/// A brief has no feed entry; its page is the dated edition's.
fn released_place(store: &Store, story: &Story) -> Option<Place> {
    let first = story.versions.first()?;
    if first.page.starts_with("editions/") {
        return Some(Place::Brief);
    }
    let (delivery, _) = first.receipt.as_str().rsplit_once('/')?;
    let feed: Feed = store
        .read_json(&Ref::new(format!("{delivery}/release/feed.json")).ok()?)
        .ok()?;
    let address = format!("/stories/{}/", story.story_id);
    let entry = feed
        .stories
        .iter()
        .find(|entry| entry.url.ends_with(&address))?;
    match entry.place.as_deref()? {
        "lead" => Some(Place::Lead),
        "long-view" => Some(Place::LongView),
        "talker" => Some(Place::Talker),
        "story" => Some(Place::AlsoToday),
        _ => None,
    }
}

/// The place a story held in the sealed edition its first delivery's
/// receipt and intent name.
fn sealed_place(
    store: &Store,
    story: &Story,
    editions: &mut BTreeMap<Ref, Option<Edition>>,
) -> Option<Place> {
    let first = story.versions.first()?;
    let receipt: Receipt = store.read_json(&first.receipt).ok()?;
    let intent: Intent = store.read_json(&receipt.intent).ok()?;
    let edition = editions
        .entry(intent.selection.reference.clone())
        .or_insert_with(|| store.read_json(&intent.selection.reference).ok())
        .as_ref()?;
    let id = &story.story_id;
    let is = |placed: &Option<crate::publish::candidate::Placed>| {
        placed.as_ref().is_some_and(|placed| &placed.story == id)
    };
    if &edition.lead.story == id {
        Some(Place::Lead)
    } else if is(&edition.long_view) {
        Some(Place::LongView)
    } else if is(&edition.talker) {
        Some(Place::Talker)
    } else if edition.stories.iter().any(|placed| &placed.story == id) {
        Some(Place::AlsoToday)
    } else if edition.briefs.iter().any(|placed| &placed.story == id) {
        Some(Place::Brief)
    } else {
        None
    }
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
                printed: Default::default(),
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
                printed: Default::default(),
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
                printed: Default::default(),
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

    /// Records a delivery of `edition` as the publisher leaves it: the sealed
    /// edition, the intent naming it and the receipt naming the intent.
    fn deliver(store: &Store, action: &str, edition: &Edition) -> Ref {
        use crate::publish::{Kind, Pair, Public, Steps, Target};
        let selection = Ref::new(format!("publications/candidates/{action}/edition.json")).unwrap();
        store.write_json_once(&selection, edition).unwrap();
        let kind = Kind::Edition { date: edition.date };
        let intent = Ref::new(format!("publications/{action}/intent.json")).unwrap();
        store
            .write_json_once(
                &intent,
                &Intent {
                    action: action.into(),
                    kind: kind.clone(),
                    selection: Pair {
                        reference: selection,
                        sha256: String::new(),
                    },
                    corrections: vec![],
                    parent: None,
                    pages_parent: None,
                    target: Target {
                        public_base_url: "https://gazette.example".into(),
                        remote: "rad://hypothetical".into(),
                    },
                    steps: Steps::default(),
                    printed: None,
                },
            )
            .unwrap();
        let receipt = Ref::new(format!("publications/{action}/receipt.json")).unwrap();
        store
            .write_json_once(
                &receipt,
                &Receipt {
                    action: action.into(),
                    kind,
                    release_id: None,
                    manifest_sha256: None,
                    verified_at: OffsetDateTime::UNIX_EPOCH,
                    intent,
                    main_commit: String::new(),
                    pages_commit: None,
                    public: Public {
                        article_url: String::new(),
                        edition_url: None,
                        manifest_url: String::new(),
                        source_urls: vec![],
                    },
                },
            )
            .unwrap();
        receipt
    }

    fn placed(id: &str) -> crate::publish::candidate::Placed {
        let story: StoryId = id.parse().unwrap();
        crate::publish::candidate::Placed {
            slug: story.slug().unwrap(),
            story,
            article: Ref::new("articles/original.json").unwrap(),
            article_sha256: String::new(),
            sources: vec![],
        }
    }

    /// One delivered story of `id` on `page`, first published with `receipt`.
    fn delivered(id: &str, page: &str, receipt: &Ref) -> Story {
        Story {
            story_id: id.parse().unwrap(),
            current: 0,
            versions: vec![Version {
                kind: VersionKind::Article,
                article: Ref::new("articles/original.json").unwrap(),
                sources: vec![],
                receipt: receipt.clone(),
                release: "release".into(),
                page: page.into(),
            }],
        }
    }

    #[test]
    fn each_published_story_names_the_place_it_ran_in() {
        let (_dir, store, _) = fixture();
        let date: EditionDate = "2026-11-12".parse().unwrap();
        let mut earlier = Edition {
            date: "2026-11-11".parse().unwrap(),
            lead: placed("2026-11-11-quiet-start"),
            talker: Some(placed("2026-11-11-talked-about")),
            long_view: None,
            stories: vec![],
            briefs: vec![],
            snapshot: None,
            corrections: vec![],
        };
        let first = deliver(&store, "edition-2026-11-11", &earlier);
        let edition = Edition {
            date,
            lead: placed("2026-11-12-client-arrives"),
            talker: None,
            long_view: Some(placed("2026-11-12-client-month")),
            stories: vec![placed("2026-11-12-registration-delay")],
            briefs: vec![placed("2026-11-12-cache-rules")],
            snapshot: None,
            corrections: vec![],
        };
        let second = deliver(&store, "edition-2026-11-12", &edition);
        let story =
            |id: &str, receipt: &Ref| delivered(id, &format!("stories/{id}/index.html"), receipt);
        let coverage = Coverage {
            stories: vec![
                story("2026-11-11-quiet-start", &first),
                story("2026-11-11-talked-about", &first),
                story("2026-11-12-client-arrives", &second),
                story("2026-11-12-client-month", &second),
                story("2026-11-12-registration-delay", &second),
                delivered(
                    "2026-11-12-cache-rules",
                    "editions/2026-11-12/index.html",
                    &second,
                ),
            ],
        };
        let page = render(&store, &coverage).unwrap();
        for line in [
            "## 2026-11-11-quiet-start\n\nThe lead of November 11, 2026: “A hypothetical client arrives”.",
            "## 2026-11-11-talked-about\n\nThe talker of November 11, 2026: “A hypothetical client arrives”.",
            "## 2026-11-12-client-arrives\n\nThe lead of November 12, 2026: “A hypothetical client arrives”.",
            "## 2026-11-12-client-month\n\nThe long view of November 12, 2026: “A hypothetical client arrives”. The trial opens to readers.\n\n",
            "## 2026-11-12-registration-delay\n\nA story under “Also today” on November 12, 2026: “A hypothetical client arrives”.",
            "## 2026-11-12-cache-rules\n\nA brief published on November 12, 2026: “A hypothetical client arrives”.",
        ] {
            assert!(page.contains(line), "{line}\n{page}");
        }
        // A story whose delivery the records do not trace keeps the plain
        // wording.
        earlier.lead = placed("2026-11-11-elsewhere");
        let untraced = deliver(&store, "edition-2026-11-11-other", &earlier);
        let page = render(
            &store,
            &Coverage {
                stories: vec![story("2026-11-11-quiet-start", &untraced)],
            },
        )
        .unwrap();
        assert!(
            page.contains("A story published on November 11, 2026:"),
            "{page}"
        );
    }

    #[test]
    fn a_corrected_story_keeps_its_first_place() {
        let (_dir, store, mut coverage) = fixture();
        let edition = Edition {
            date: "2026-10-15".parse().unwrap(),
            lead: placed("2026-10-15-client-arrives"),
            talker: None,
            long_view: Some(placed("2026-10-15-client-count")),
            stories: vec![],
            briefs: vec![placed("2026-10-15-trial-brief")],
            snapshot: None,
            corrections: vec![],
        };
        let first = deliver(&store, "edition-2026-10-15", &edition);
        let mut later = edition.clone();
        later.date = "2026-10-16".parse().unwrap();
        later.lead = placed("2026-10-16-next-lead");
        later.long_view = None;
        later.briefs.clear();
        deliver(&store, "edition-2026-10-16", &later);
        for story in &mut coverage.stories {
            story.versions[0].receipt = first.clone();
        }
        let page = render(&store, &coverage).unwrap();
        assert!(
            page.contains("## 2026-10-15-client-count\n\nThe long view of October 15, 2026: “A hypothetical client reaches ten readers”. The trial has ten readers, not twenty.\n\nCorrected: Wrong.\n\n"),
            "{page}"
        );
        assert!(page.contains("## 2026-10-15-client-arrives\n\nThe lead of October 15, 2026:"));
        assert!(
            page.contains("## 2026-10-15-trial-brief\n\nA brief published on October 15, 2026:")
        );
    }

    #[test]
    fn an_edition_without_its_sealed_candidate_gives_the_place_its_release_gave() {
        let (_dir, store, _) = fixture();
        let receipt = Ref::new("publications/edition-2026-10-14/import-receipt.json").unwrap();
        store
            .replace_json(
                &Ref::new("publications/edition-2026-10-14/release/feed.json").unwrap(),
                &serde_json::json!({
                    "stories": [
                        {"title": "T", "standfirst": "S", "url": "https://gazette.example/stories/2026-10-14-quiet-start/", "published": "2026-10-14", "edition": "2026-10-14", "place": "lead"},
                        {"title": "T", "standfirst": "S", "url": "https://gazette.example/stories/2026-10-14-month/", "published": "2026-10-14", "edition": "2026-10-14", "place": "long-view"},
                        {"title": "T", "standfirst": "S", "url": "https://gazette.example/stories/2026-10-14-older/", "published": "2026-10-14"}
                    ],
                    "editions": []
                }),
            )
            .unwrap();
        let story = |id: &str, page: &str| delivered(id, page, &receipt);
        let page = render(
            &store,
            &Coverage {
                stories: vec![
                    story(
                        "2026-10-14-quiet-start",
                        "stories/2026-10-14-quiet-start/index.html",
                    ),
                    story("2026-10-14-month", "stories/2026-10-14-month/index.html"),
                    story("2026-10-14-short", "editions/2026-10-14/index.html"),
                    story("2026-10-14-older", "stories/2026-10-14-older/index.html"),
                ],
            },
        )
        .unwrap();
        for line in [
            "## 2026-10-14-quiet-start\n\nThe lead of October 14, 2026:",
            "## 2026-10-14-month\n\nThe long view of October 14, 2026:",
            "## 2026-10-14-short\n\nA brief published on October 14, 2026:",
            "## 2026-10-14-older\n\nA story published on October 14, 2026:",
        ] {
            assert!(page.contains(line), "{line}\n{page}");
        }
    }
}

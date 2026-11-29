//! The desk repairs published stories before observation and carries notices in the edition.

mod support;

use gazette_fakes::harness::{LONG_VIEW, PUBLIC_NOTICE, value};
use serde_json::{Value, json};
use std::fs;
use std::path::PathBuf;
use support::{World, anchor, page, save_record, sealed_marks, stderr, succeeded};

const DATE: &str = "2026-10-15";
const NEXT: &str = "2026-10-16";
const STORY: &str = "2026-10-15-client-arrives";

fn pending(world: &World) -> Vec<PathBuf> {
    fs::read_dir(world.newsroom.join("corrections"))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| {
            path.extension()
                .is_some_and(|extension| extension == "json")
        })
        .collect()
}

#[test]
fn a_correction_citing_an_unresolved_pointer_is_repaired_and_stays_pending() {
    let world = World::new();
    world.plan(json!({"readers-editor": ["correct", "default"]}));
    succeeded(&world.day(DATE));
    let notices = pending(&world);
    let id = notices[0].file_stem().unwrap().to_str().unwrap();
    let earlier = world.delivered_article(STORY);
    let reference = earlier["body"][0]["citations"][0].as_str().unwrap();
    let descriptor_path = world.newsroom.join(reference);
    let mut descriptor: Value = serde_json::from_slice(&world.read(reference)).unwrap();
    let copy = String::from_utf8(world.read(descriptor["file"].as_str().unwrap())).unwrap();
    let mirror = world.mirror_repository("rad:zMirror", &[("README.md", &copy)]);
    let output = std::process::Command::new("git")
        .args(["-C", &mirror, "rev-parse", "HEAD"])
        .output()
        .unwrap();
    succeeded(&output);
    let commit = String::from_utf8(output.stdout).unwrap().trim().to_string();
    let short = &commit[..7];
    descriptor["description"] = json!("The guide");
    descriptor["pointer"] = json!({
        "kind": "file", "repository": "rad:zMirror", "commit": commit,
        "path": "docs/guide.md"
    });
    fs::write(&descriptor_path, serde_json::to_vec(&descriptor).unwrap()).unwrap();

    let next = world.day(NEXT);
    succeeded(&next);
    let prompts = world.prompts(&format!("correction-{id}"));
    assert_eq!(prompts.len(), 2);
    let problem = format!(
        "{STORY} cites The guide, whose commit {short} does not resolve: commit {short} in sources/rad:zMirror holds no docs/guide.md; cite a source that resolves"
    );
    assert!(prompts[1].contains(&problem), "{}", prompts[1]);
    assert_eq!(pending(&world), notices);
    let resolved = world
        .newsroom
        .join(format!("corrections/resolved/{id}.json"));
    assert!(!resolved.exists());
    assert_eq!(world.delivered_article(STORY), earlier);
    assert!(
        world.result(NEXT)["correction_failures"][id]
            .as_str()
            .unwrap()
            .contains(&problem)
    );

    // The pointer now names a file the mirror holds, the copy Gazette kept.
    descriptor["pointer"]["path"] = json!("README.md");
    fs::write(descriptor_path, serde_json::to_vec(&descriptor).unwrap()).unwrap();
    succeeded(&world.day("2026-10-17"));
    assert!(resolved.is_file());
    assert_eq!(world.result("2026-10-17")["correction_failures"], json!({}));
    assert_eq!(world.prompts(&format!("correction-{id}")).len(), 3);
}

#[test]
fn a_pending_correction_is_handed_to_the_desk_after_collection_and_published_with_the_edition() {
    let world = World::new();
    world.plan(json!({"readers-editor": ["correct", "default"], "correction": "wait"}));
    succeeded(&world.day(DATE));
    let notices = pending(&world);
    assert_eq!(notices.len(), 1);
    let id = notices[0].file_stem().unwrap().to_str().unwrap();
    let launched = world.tasks().len();
    let coordinator = world.spawn_day(NEXT);
    world.wait_for_state(&format!("correction-{id}.started"));
    let collected = world.record()["day"]["done"]["collect"].clone();
    let statistics = world.statistics_dates();
    world.release_agents();
    succeeded(&coordinator.wait_with_output().unwrap());
    assert!(collected["baseline"].is_string(), "{collected}");
    assert_eq!(statistics, [DATE, NEXT]);
    let tasks = world.tasks()[launched..].to_vec();
    assert_eq!(tasks[0], format!("correction-{id}"));
    assert_eq!(tasks[1], "observer-1");
    let prompt = world.prompt(&tasks[0]);
    assert!(
        prompt.contains(
            "Write in the output directory: notice.md. File through the tools: file_article.\n"
        ),
        "{prompt}"
    );
    assert!(value(&prompt, "earlier uncertainty").is_none());
    assert!(
        value(&prompt, "correction notice")
            .unwrap()
            .ends_with(&format!("/corrections/notices/{id}.md"))
    );
    assert!(
        value(&prompt, "published article")
            .unwrap()
            .ends_with("/articles/client-arrives.json")
    );
    let held: Vec<String> =
        serde_json::from_str(value(&prompt, "held source descriptors").unwrap()).unwrap();
    assert_eq!(held.len(), 1);
    assert!(std::path::Path::new(&held[0]).is_file());
    let (status, page) = world.public("stories/2026-10-15-client-arrives/index.html");
    assert_eq!(status, 200);
    let page = String::from_utf8(page).unwrap();
    assert!(
        page.contains(&format!(
            r#"<aside class="correction"><h2>Correction: <time datetime="2026-10-16">October 16, 2026</time></h2><p>{}</p></aside>"#,
            PUBLIC_NOTICE.trim()
        )),
        "{page}"
    );
    let (status, notebook) = world.public("stories/2026-10-15-client-arrives/notebook/index.html");
    assert_eq!(status, 200);
    let notebook = String::from_utf8(notebook).unwrap();
    assert!(notebook.contains("October 16, 2026."), "{notebook}");
    assert!(
        notebook.contains(">The page as first published</a>"),
        "{notebook}"
    );
    let (status, dated) = world.public("editions/2026-10-15/index.html");
    assert_eq!(status, 200);
    let dated = String::from_utf8(dated).unwrap();
    assert!(
        dated.contains(&format!(
            r#"<aside class="correction"><h2>Correction: <time datetime="2026-10-16">October 16, 2026</time></h2><p>{}</p></aside>"#,
            PUBLIC_NOTICE.trim()
        )),
        "{dated}"
    );
    let (status, edition) = world.public("editions/2026-10-16/index.html");
    assert_eq!(status, 200);
    let edition = String::from_utf8(edition).unwrap();
    let corrections = edition.split("<h2>Corrections</h2>").nth(1).unwrap();
    assert!(
        corrections.contains("/stories/2026-10-15-client-arrives/"),
        "{edition}"
    );
    assert!(corrections.contains(PUBLIC_NOTICE.trim()), "{edition}");
    let coverage: Value = serde_json::from_slice(&world.read("coverage.json")).unwrap();
    let story = coverage["stories"]
        .as_array()
        .unwrap()
        .iter()
        .find(|story| story["story_id"] == STORY)
        .unwrap();
    assert_eq!(story["versions"].as_array().unwrap().len(), 2);
    assert_eq!(story["current"], 1);
    assert_eq!(story["versions"][1]["kind"], "correction");
    assert_eq!(
        fs::read_dir(world.newsroom.join("corrections/resolved"))
            .unwrap()
            .count(),
        1
    );
    assert!(
        world
            .newsroom
            .join(format!("corrections/resolved/{id}.json"))
            .is_file()
    );
    assert_eq!(world.result(NEXT)["outcome"], "published");
}

#[test]
fn a_correction_to_an_earlier_five_field_story_receives_its_uncertainty_text() {
    let world = World::new();
    world.plan(json!({"readers-editor": ["correct", "default"]}));
    succeeded(&world.day(DATE));
    world.retain_article_with_uncertainty(STORY, "Only one export was tried.");
    succeeded(&world.day(NEXT));
    let prompt = world.correction_prompt();
    assert_eq!(
        value(&prompt, "earlier uncertainty").unwrap(),
        "Only one export was tried."
    );
    assert!(world.delivered_article(STORY).get("uncertainty").is_none());
    assert_eq!(world.result(NEXT)["outcome"], "published");
}

#[test]
fn a_failed_correction_stays_pending_while_the_day_publishes_and_is_retried_the_next_day() {
    let world = World::new();
    world.plan(json!({
        "readers-editor": ["correct", "default"],
        "correction": ["bad-type", "bad-type", "default"]
    }));
    succeeded(&world.day(DATE));
    let notices = pending(&world);
    assert_eq!(notices.len(), 1);
    let id = notices[0]
        .file_stem()
        .unwrap()
        .to_str()
        .unwrap()
        .to_string();
    let before = fs::read(&notices[0]).unwrap();
    let page = world.public("stories/2026-10-15-client-arrives/index.html");
    let launched = world.tasks().len();

    let next = world.day(NEXT);
    assert_eq!(next.status.code(), Some(0), "{}", stderr(&next));
    assert!(
        stderr(&next).contains(&format!("correction {id} failed after its repair")),
        "{}",
        stderr(&next)
    );
    assert!(stderr(&next).contains("stays pending"), "{}", stderr(&next));
    let tasks = world.tasks()[launched..].to_vec();
    assert_eq!(
        tasks[..3],
        [
            format!("correction-{id}"),
            format!("correction-{id}"),
            "observer-1".to_string()
        ]
    );
    let prompts = world.prompts(&format!("correction-{id}"));
    assert!(prompts[1].contains("invalid type"), "{}", prompts[1]);
    let result = world.result(NEXT);
    assert_eq!(result["outcome"], "published");
    assert!(result["failure"].is_null(), "{result}");
    assert!(
        result["correction_failures"][&id]
            .as_str()
            .unwrap()
            .contains("invalid type"),
        "{result}"
    );
    assert_eq!(pending(&world), notices);
    assert_eq!(fs::read(&notices[0]).unwrap(), before);
    assert!(
        !world
            .newsroom
            .join(format!("corrections/resolved/{id}.json"))
            .exists()
    );
    assert_eq!(
        world.public("stories/2026-10-15-client-arrives/index.html"),
        page
    );
    let (status, edition) = world.public("editions/2026-10-16/index.html");
    assert_eq!(status, 200);
    assert!(
        !String::from_utf8(edition)
            .unwrap()
            .contains("<h2>Corrections</h2>"),
        "the failed correction ran in the edition"
    );
    // The reader's editor reads what failed.
    let memo = world.prompt("readers-editor");
    let failed = value(&memo, "failed corrections").expect("the memo names the failure");
    let failed: Value = serde_json::from_slice(&fs::read(failed).unwrap()).unwrap();
    assert_eq!(failed[0]["notice"], id.as_str());
    assert_eq!(failed[0]["story"], STORY);
    assert!(
        failed[0]["problem"]
            .as_str()
            .unwrap()
            .contains("invalid type"),
        "{failed}"
    );
    assert!(
        std::path::Path::new(failed[0]["notice_file"].as_str().unwrap()).is_file(),
        "{failed}"
    );

    // The next day tries the notice again, and this time it is corrected.
    const LATER: &str = "2026-10-17";
    succeeded(&world.day(LATER));
    assert_eq!(world.prompts(&format!("correction-{id}")).len(), 3);
    let result = world.result(LATER);
    assert_eq!(result["outcome"], "published");
    assert_eq!(result["correction_failures"], json!({}));
    assert!(
        world
            .newsroom
            .join(format!("corrections/resolved/{id}.json"))
            .is_file()
    );
    let corrected = String::from_utf8(
        world
            .public("stories/2026-10-15-client-arrives/index.html")
            .1,
    )
    .unwrap();
    assert!(corrected.contains(PUBLIC_NOTICE.trim()), "{corrected}");
    assert_eq!(world.releases(), 6);
}

#[test]
fn a_corrected_article_with_uncertainty_receives_a_repair() {
    let world = World::new();
    world.plan(json!({"readers-editor": ["correct", "default"], "correction": ["uncertainty-field", "default"]}));
    succeeded(&world.day(DATE));
    succeeded(&world.day(NEXT));
    let task = world
        .tasks()
        .into_iter()
        .find(|task| task.starts_with("correction-"))
        .unwrap();
    let prompts = world.prompts(&task);
    assert_eq!(prompts.len(), 2);
    assert!(
        prompts[1].contains("Problem: article.json is not valid: unknown field `uncertainty`"),
        "{}",
        prompts[1]
    );
    assert!(world.delivered_article(STORY).get("uncertainty").is_none());
    assert_eq!(world.result(NEXT)["outcome"], "published");
    assert!(
        String::from_utf8(
            world
                .public("stories/2026-10-15-client-arrives/index.html")
                .1
        )
        .unwrap()
        .contains(PUBLIC_NOTICE.trim())
    );
}

#[test]
fn a_correction_repeated_by_a_restart_writes_the_same_notice_once() {
    let world = World::new();
    world.plan(json!({"readers-editor": "wait"}));
    let coordinator = world.spawn_day(DATE);
    world.wait_for_state("readers-editor.started");
    let output = world
        .newsroom
        .join("days/2026-10-15/tasks/readers-editor/attempt-1/output/corrections");
    fs::create_dir(&output).unwrap();
    fs::write(
        output.join("2026-10-15-client-arrives.md"),
        gazette_fakes::harness::CORRECTION_NOTICE,
    )
    .unwrap();
    let result_path = world.newsroom.join("days/2026-10-15/result.json");
    fs::create_dir(&result_path).unwrap();
    world.release_agents();
    let stopped = coordinator.wait_with_output().unwrap();
    assert_eq!(stopped.status.code(), Some(2), "{}", stderr(&stopped));
    assert!(
        stderr(&stopped).contains("result.json"),
        "{}",
        stderr(&stopped)
    );
    let notices = pending(&world);
    assert_eq!(notices.len(), 1);
    let queued = fs::read(&notices[0]).unwrap();
    let notice: Value = serde_json::from_slice(&queued).unwrap();
    let prose = world.read(notice["notice"].as_str().unwrap());
    let log = world.craft_log();
    assert_eq!(log, ["Founding craft"]);
    // Resume after queuing and before saving the memo's completion.
    save_record(&world, |record| {
        record["day"]["done"]
            .as_object_mut()
            .unwrap()
            .remove("memo");
    });
    fs::remove_dir(result_path).unwrap();
    succeeded(&world.day(DATE));
    assert_eq!(
        world.record_file("main", "editions/2026-10-15/memo.md"),
        gazette_fakes::harness::MEMO.as_bytes()
    );
    assert!(!world.craft.path.join("memos").exists());
    assert_eq!(pending(&world), notices);
    assert_eq!(fs::read(&notices[0]).unwrap(), queued);
    assert_eq!(world.read(notice["notice"].as_str().unwrap()), prose);
    assert_eq!(
        fs::read_dir(world.newsroom.join("corrections/notices"))
            .unwrap()
            .count(),
        1
    );
    assert_eq!(world.craft_log(), log);
    assert_eq!(world.prompts("readers-editor").len(), 1);
    assert_eq!(world.releases(), 2);
    assert_eq!(world.result(DATE)["memo"], true);
}

#[test]
fn a_correction_to_a_brief_reaches_the_dated_page_that_printed_it_and_its_brief_folder() {
    let world = World::new();
    world.plan(json!({"readers-editor": "wait"}));
    let coordinator = world.spawn_day(DATE);
    world.wait_for_state("readers-editor.started");
    let output = world
        .newsroom
        .join("days/2026-10-15/tasks/readers-editor/attempt-1/output/corrections");
    fs::create_dir_all(&output).unwrap();
    fs::write(
        output.join("2026-10-15-cache-rules.md"),
        gazette_fakes::harness::CORRECTION_NOTICE,
    )
    .unwrap();
    world.release_agents();
    succeeded(&coordinator.wait_with_output().unwrap());
    let notices = pending(&world);
    assert_eq!(notices.len(), 1);
    let id = notices[0]
        .file_stem()
        .unwrap()
        .to_str()
        .unwrap()
        .to_string();
    world.plan(json!({}));
    succeeded(&world.day(NEXT));
    assert_eq!(world.result(NEXT)["outcome"], "published");
    let (status, dated) = world.public("editions/2026-10-15/index.html");
    assert_eq!(status, 200);
    let dated = String::from_utf8(dated).unwrap();
    let start = dated
        .find(r#"<article class="brief" id="2026-10-15-cache-rules">"#)
        .unwrap_or_else(|| panic!("{dated}"));
    let block = dated[start..].split_once("</article>").unwrap().0;
    assert!(
        block.contains(&format!(
            r#"<aside class="correction"><h2>Correction: <time datetime="2026-10-16">October 16, 2026</time></h2><p>{}</p></aside>"#,
            PUBLIC_NOTICE.trim()
        )),
        "{block}"
    );
    assert_eq!(
        world.public("stories/2026-10-15-cache-rules/index.html").0,
        404
    );
    let edition = String::from_utf8(world.public("editions/2026-10-16/index.html").1).unwrap();
    assert!(
        edition.contains("/editions/2026-10-15/#2026-10-15-cache-rules"),
        "{edition}"
    );
    let (status, notebook) = world.public("editions/2026-10-15/notebook/index.html");
    assert_eq!(status, 200);
    let notebook = String::from_utf8(notebook).unwrap();
    assert!(notebook.contains("October 16, 2026."), "{notebook}");
    assert!(
        notebook.contains("/briefs/cache-rules/corrections/2026-10-16/brief.json"),
        "{notebook}"
    );
    let coverage: Value = serde_json::from_slice(&world.read("coverage.json")).unwrap();
    let versions = coverage["stories"]
        .as_array()
        .unwrap()
        .iter()
        .find(|story| story["story_id"] == "2026-10-15-cache-rules")
        .unwrap()["versions"]
        .as_array()
        .unwrap()
        .clone();
    let folder = "editions/2026-10-15/briefs/cache-rules";
    for (path, version) in [
        ("brief.json", &versions[1]),
        ("corrections/2026-10-16/brief.json", &versions[0]),
    ] {
        assert_eq!(
            world.record_file("main", &format!("{folder}/{path}")),
            world.read(version["article"].as_str().unwrap()),
            "{path}"
        );
    }
    assert_eq!(
        world.record_file(
            "main",
            &format!("{folder}/corrections/2026-10-16/notice.md")
        ),
        PUBLIC_NOTICE.trim().as_bytes()
    );
    assert!(
        world
            .target
            .show("main", "editions/2026-10-15/cache-rules/article.json")
            .is_none()
    );
    assert!(
        world
            .newsroom
            .join(format!("corrections/resolved/{id}.json"))
            .is_file()
    );
}

#[test]
fn a_new_notice_for_a_story_whose_correction_failed_replaces_the_pending_notice() {
    let world = World::new();
    world.plan(json!({
        "readers-editor": ["correct", "correct", "default"],
        "correction": ["bad-type", "bad-type", "default"]
    }));
    succeeded(&world.day(DATE));
    let first = pending(&world);
    assert_eq!(first.len(), 1);
    let failed = first[0].file_stem().unwrap().to_str().unwrap().to_string();

    // The correction fails, the day publishes and its reader's editor, handed
    // the failure, files a new notice for the same story.
    let next = world.day(NEXT);
    assert_eq!(next.status.code(), Some(0), "{}", stderr(&next));
    assert!(world.result(NEXT)["correction_failures"][&failed].is_string());
    let replacement = pending(&world)
        .into_iter()
        .map(|path| path.file_stem().unwrap().to_str().unwrap().to_string())
        .find(|id| *id != failed)
        .expect("the memo queued a new notice");
    let replaced: Value =
        serde_json::from_slice(&world.read(&format!("corrections/superseded/{failed}.json")))
            .unwrap();
    assert_eq!(replaced["by"], replacement.as_str());

    // The next day corrects the story once, from the newer notice.
    const LATER: &str = "2026-10-17";
    succeeded(&world.day(LATER));
    assert_eq!(world.result(LATER)["outcome"], "published");
    assert_eq!(world.prompts(&format!("correction-{failed}")).len(), 2);
    assert_eq!(world.prompts(&format!("correction-{replacement}")).len(), 1);
    assert!(
        world
            .newsroom
            .join(format!("corrections/resolved/{replacement}.json"))
            .is_file()
    );
    assert!(
        !world
            .newsroom
            .join(format!("corrections/resolved/{failed}.json"))
            .exists()
    );
    let edition = String::from_utf8(world.public("editions/2026-10-17/index.html").1).unwrap();
    let corrections = edition.split("<h2>Corrections</h2>").nth(1).unwrap();
    assert_eq!(
        corrections
            .matches("/stories/2026-10-15-client-arrives/")
            .count(),
        1,
        "{edition}"
    );
}

/// The block of the dated page of `DATE` that opens with `opening`, after a
/// correction of it published on `NEXT`.
fn corrected_block(world: &World, opening: &str) -> String {
    let (status, dated) = world.public(&format!("editions/{DATE}/index.html"));
    assert_eq!(status, 200);
    let dated = String::from_utf8(dated).unwrap();
    let start = dated
        .find(opening)
        .unwrap_or_else(|| panic!("{opening}: {dated}"));
    let end = start + dated[start..].find("</article>").unwrap();
    let block = dated[start..end].to_string();
    assert!(
        block.contains(&format!(
            r#"<aside class="correction"><h2>Correction: <time datetime="{NEXT}">October 16, 2026</time></h2><p>{}</p></aside>"#,
            PUBLIC_NOTICE.trim()
        )),
        "{block}"
    );
    block
}

#[test]
fn a_long_view_corrected_on_a_later_day_is_reprinted_in_its_block() {
    let world = World::new();
    world.plan(json!({
        "readers-editor": [format!("correct-story:{LONG_VIEW}"), "default"],
    }));
    succeeded(&world.day(DATE));
    succeeded(&world.day(NEXT));
    assert_eq!(world.result(NEXT)["outcome"], "published");
    let block = corrected_block(&world, r#"<article class="long-view">"#);
    assert!(
        block.starts_with(&format!(
            r#"<article class="long-view"><p class="label">The long view</p><h2><a href="/stories/{DATE}-{LONG_VIEW}/">"#
        )),
        "{block}"
    );
}

/// The JSON file at `path` on the record's `main`.
fn recorded(world: &World, path: &str) -> Value {
    serde_json::from_slice(&world.record_file("main", path)).unwrap()
}

#[test]
fn a_corrected_story_is_marked_again_on_the_day_that_republishes_it() {
    let world = World::new();
    world.plan(json!({
        "readers-editor": ["correct", "default"],
        "copy-desk": ["default", "links"]
    }));
    succeeded(&world.day(DATE));
    let folder = format!("editions/{DATE}/client-arrives");
    let first = world.record_file("main", &format!("{folder}/marks.json"));
    assert_eq!(
        serde_json::from_slice::<Value>(&first).unwrap(),
        json!({"links": []})
    );
    succeeded(&world.day(NEXT));
    assert_eq!(world.result(NEXT)["outcome"], "published");
    assert!(world.result(NEXT).get("copy_desk").is_none());
    // The day that republishes the story marks the corrected article.
    let corrected = sealed_marks(&world, NEXT)["articles"][STORY].clone();
    let links = corrected["links"].as_array().unwrap();
    assert!(!links.is_empty(), "{corrected}");
    let story = page(&world, &format!("stories/{STORY}/index.html"));
    let block = corrected_block(&world, r#"<article class="lead">"#);
    for link in links {
        assert!(story.contains(&anchor(link)), "{link}\n{story}");
        assert!(block.contains(&anchor(link)), "{link}\n{block}");
    }
    assert_eq!(recorded(&world, &format!("{folder}/marks.json")), corrected);
    // The marks first published go beside the article first published.
    assert_eq!(
        world.record_file("main", &format!("{folder}/corrections/{NEXT}/marks.json")),
        first
    );
}

#[test]
fn a_story_corrected_twice_keeps_the_marks_it_was_first_published_with() {
    const THIRD: &str = "2026-10-17";
    let world = World::new();
    world.plan(json!({
        "readers-editor": ["single-out+correct", "correct", "default"],
        "copy-desk": ["links", "default", "links"]
    }));
    succeeded(&world.day(DATE));
    let folder = format!("editions/{DATE}/client-arrives");
    let first = world.record_file("main", &format!("{folder}/marks.json"));
    let first_links = serde_json::from_slice::<Value>(&first).unwrap()["links"].clone();
    assert_eq!(first_links.as_array().unwrap().len(), 1, "{first_links}");
    let notebook = recorded(&world, &format!("{folder}/notebook.json"));
    assert!(
        !notebook["memos"].as_array().unwrap().is_empty(),
        "{notebook}"
    );
    for role in ["reporter", "writer"] {
        assert!(notebook["roles"][role].is_object(), "{role}: {notebook}");
    }
    succeeded(&world.day(NEXT));
    assert_eq!(
        recorded(&world, &format!("{folder}/marks.json")),
        json!({"links": []})
    );
    succeeded(&world.day(THIRD));
    assert_eq!(world.result(THIRD)["outcome"], "published");
    // Each correction keeps beside the article first published the marks
    // first published with it, not the first correction's.
    for date in [NEXT, THIRD] {
        assert_eq!(
            world.record_file("main", &format!("{folder}/corrections/{date}/marks.json")),
            first,
            "{date}"
        );
    }
    assert_eq!(
        recorded(&world, &format!("{folder}/marks.json")),
        sealed_marks(&world, THIRD)["articles"][STORY]
    );
    // The notebook names the last correcting day's copy desk and keeps every
    // other role and every memo as first published.
    let corrected = recorded(&world, &format!("{folder}/notebook.json"));
    assert!(corrected["roles"]["copy-desk"].is_object(), "{corrected}");
    let others = |notebook: &Value| {
        let mut roles = notebook["roles"].as_object().unwrap().clone();
        roles.remove("copy-desk");
        roles
    };
    assert_eq!(others(&corrected), others(&notebook));
    assert_eq!(corrected["memos"], notebook["memos"]);
    let bindings = gazette::bindings::Bindings::compiled().unwrap();
    assert_eq!(
        corrected["roles"]["copy-desk"]["model"],
        bindings.copy_desk().unwrap().model.as_str(),
        "{corrected}"
    );
}

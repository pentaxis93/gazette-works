mod support;

use gazette::collect::{self, SiteCapture, Statistics};
use gazette::ids::EditionDate;
use gazette::newsroom::Newsroom;
use gazette::observe;
use gazette::store::{Ref, Store};
use gazette_fakes::seed::{NODE_ID, RID};
use serde_json::json;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex};
use support::{World, stderr, succeeded};

const DATE: &str = "2026-10-15";

fn export_world(world: &World) -> PathBuf {
    world.seed.publish_repository(RID);
    let config = world.config();
    let newsroom = Newsroom::open_or_found(&config).unwrap();
    let client = gazette::http::client().unwrap();
    let baseline = observe::capture(&config, newsroom.store(), &client).unwrap();
    let site = collect::capture_site(
        &client,
        &world.site.url(),
        newsroom.store(),
        &r("capture-site"),
    )
    .unwrap();
    let output = world.root().join("capture");
    collect::export(newsroom.store(), &baseline, Some(&site), &output).unwrap();
    output
}

fn day_from(world: &World, capture: &Path) -> std::process::Output {
    world.gazette(&[
        "day",
        "--config",
        world.config.to_str().unwrap(),
        "--date",
        DATE,
        "--capture",
        capture.to_str().unwrap(),
    ])
}

#[test]
fn a_day_from_a_capture_runs_on_a_trial_site_and_is_refused_elsewhere() {
    use gazette_fakes::http::{Response, Server};

    for trial in [true, false] {
        let world = World::new();
        world.write_config_with(trial);
        world.site.set_page("/", "A retained page");
        let capture = export_world(&world);
        fs::remove_dir_all(&world.newsroom).unwrap();
        drop(Newsroom::open_or_found(&world.config()).unwrap());
        // Count even failed requests: a successful day alone cannot prove offline collection.
        let requests = Arc::new(Mutex::new(Vec::new()));
        let received = Arc::clone(&requests);
        let seed = Server::start(
            None,
            Arc::new(move |request| {
                received.lock().unwrap().push(request.path.clone());
                Response::status(503)
            }),
        );
        let config = fs::read_to_string(&world.config).unwrap().replace(
            &world.seed.url(),
            &format!("http://127.0.0.1:{}", seed.port()),
        );
        world.write_config(&config);
        world.site.set_page("/", "The live page changed");
        let result = day_from(&world, &capture);
        assert!(requests.lock().unwrap().is_empty());
        if trial {
            succeeded(&result);
            assert_eq!(world.result(DATE)["outcome"], "published");
            assert_eq!(world.result(DATE)["memo"], true);
            let baseline = world.result(DATE)["baseline"].as_str().unwrap().to_string();
            assert_eq!(
                world.read(&baseline),
                fs::read(capture.join("baseline.json")).unwrap()
            );
            assert_eq!(
                world.read(&format!("days/{DATE}/site/pages/index.html")),
                b"A retained page"
            );
            let (status, front) = world.public("index.html");
            assert_eq!(status, 200);
            assert!(
                String::from_utf8(front)
                    .unwrap()
                    .contains(gazette_fakes::harness::TITLE)
            );
            let feed: serde_json::Value =
                serde_json::from_slice(&world.public("feed.json").1).unwrap();
            assert_eq!(
                feed["stories"][0]["url"],
                format!("{}/stories/{DATE}-client-arrives/", world.target.url())
            );
        } else {
            assert_eq!(result.status.code(), Some(2), "{}", stderr(&result));
            assert!(stderr(&result).contains("publication.trial"));
            assert_eq!(
                fs::read_dir(world.newsroom.join("days")).unwrap().count(),
                0
            );
            assert!(world.tasks().is_empty());
            assert_eq!(world.public("index.html").0, 404);
        }
    }
}

#[test]
fn a_day_from_a_capture_is_resumed_with_the_same_capture() {
    let world = World::new();
    world.write_config_with(true);
    let capture = export_world(&world);
    world.faults(json!({"in_flight": true}));
    let first = day_from(&world, &capture);
    assert_eq!(first.status.code(), Some(1), "{}", stderr(&first));
    assert_eq!(world.record()["day"]["capture"], capture.to_str().unwrap());
    let recorded = world.read("record.json");
    let tasks = world.tasks();
    let other = world.root().join("other-capture");
    fs::create_dir(&other).unwrap();
    let refused = day_from(&world, &other);
    assert_eq!(refused.status.code(), Some(2), "{}", stderr(&refused));
    assert!(
        stderr(&refused).contains(capture.to_str().unwrap()),
        "{}",
        stderr(&refused)
    );
    assert_eq!(world.read("record.json"), recorded);
    assert_eq!(world.tasks(), tasks);
    world.faults(json!({}));
    succeeded(&day_from(&world, &capture));
    assert_eq!(world.result(DATE)["outcome"], "published");
    assert_eq!(world.public("index.html").0, 200);
}

#[test]
fn prepared_days_capture_their_repositories_issues_tags_and_site() {
    let world = World::new();
    let bin = world.root().join("capture-bin");
    fs::create_dir(&bin).unwrap();
    std::os::unix::fs::symlink(support::GAZETTE, bin.join("gazette")).unwrap();
    std::os::unix::fs::symlink(
        fs::read_link(world.bin.join("codex")).unwrap(),
        bin.join("gazette-fakes"),
    )
    .unwrap();
    let path = std::env::join_paths(
        std::iter::once(bin).chain(std::env::split_paths(&std::env::var_os("PATH").unwrap())),
    )
    .unwrap();
    let exercises = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../gazette/exercises/days");
    for (day, count, issues, tags) in [("incident", 2, 1, 1), ("quiet", 1, 0, 0)] {
        let output = world.root().join(format!("{day} capture"));
        let result = Command::new("sh")
            .arg(exercises.join(day).join("prepare.sh"))
            .arg(&output)
            .env("PATH", &path)
            .output()
            .unwrap();
        assert!(result.status.success(), "{day}: {}", stderr(&result));
        let baseline: observe::Baseline =
            serde_json::from_slice(&fs::read(output.join("baseline.json")).unwrap()).unwrap();
        assert!(baseline.manifest.usable);
        assert!(
            baseline.manifest.gaps.is_empty(),
            "{:?}",
            baseline.manifest.gaps
        );
        assert_eq!(baseline.manifest.repositories.len(), count);
        assert_eq!(
            baseline
                .manifest
                .repositories
                .values()
                .map(|repo| repo.activity["issues"].returned)
                .sum::<u64>(),
            issues
        );
        assert_eq!(
            baseline
                .manifest
                .repositories
                .values()
                .map(|repo| repo.retrieval.tags.len())
                .sum::<usize>(),
            tags
        );
        for (rid, repo) in &baseline.manifest.repositories {
            let mirror = output.join("sources").join(rid);
            assert_eq!(
                gazette::git::git(&mirror, &["rev-parse", "--is-bare-repository"]).unwrap(),
                b"true\n"
            );
            assert_eq!(repo.heads.len(), 1);
            assert_eq!(
                repo.heads[0].commit,
                repo.retrieval.heads["refs/heads/main"]
            );
            assert!(
                repo.heads[0]
                    .authored_at
                    .as_ref()
                    .unwrap()
                    .starts_with("2026-10-")
            );
            if day == "quiet" {
                assert_eq!(
                    gazette::git::git(&mirror, &["rev-list", "--count", "HEAD"]).unwrap(),
                    b"1\n"
                );
                assert_eq!(
                    gazette::git::git(&mirror, &["ls-tree", "--name-only", "HEAD"]).unwrap(),
                    b"README.md\n"
                );
            }
        }
        let site: SiteCapture =
            serde_json::from_slice(&fs::read(output.join("site/site.json")).unwrap()).unwrap();
        assert_ne!(baseline.manifest.seed.base_url, site.base_url);
        assert!(site.problems.is_empty(), "{:?}", site.problems);
        assert!(site.statistics.is_some());
        assert_eq!(
            fs::read(output.join("site/stats.json")).unwrap(),
            fs::read(exercises.join(day).join("site/stats.json")).unwrap()
        );
        assert_eq!(
            fs::read(output.join("site/pages/index.html")).unwrap(),
            fs::read(exercises.join(day).join("site/index.html")).unwrap()
        );
        if day == "quiet" {
            let previous: serde_json::Value = serde_json::from_slice(
                &fs::read(output.join("site/pages/previous/stats.json")).unwrap(),
            )
            .unwrap();
            let current: serde_json::Value =
                serde_json::from_slice(&fs::read(output.join("site/stats.json")).unwrap()).unwrap();
            assert_eq!(previous["stats"], current["stats"]);
            assert_eq!(previous["generatedAt"], "2026-10-14T14:00:00Z");
            assert_eq!(current["generatedAt"], "2026-10-15T14:00:00Z");
        }
        // The preparation script has stopped both listeners before returning.
        assert!(
            gazette::http::client()
                .unwrap()
                .get(format!("{}/api/v1/node", baseline.manifest.seed.base_url))
                .send()
                .is_err()
        );
        assert!(
            gazette::http::client()
                .unwrap()
                .get(&site.base_url)
                .send()
                .is_err()
        );
    }
}

fn r(value: &str) -> Ref {
    Ref::new(value).unwrap()
}

fn statistics() -> serde_json::Value {
    json!({"version":1,"generatedAt":"2026-10-14T23:56:54Z","stats":{
        "identities":3,"repositories":3,"issues":25,"commits":2764,"patches":54,"releases":0
    }})
}

#[test]
fn the_collector_keeps_statistics_pages_and_changes_for_the_day() {
    let world = World::new();
    world.seed.publish_repository(RID);
    world.site.set_statistics(statistics());
    world.site.set_page("/", "<a href=\"/about/\">About</a>");
    world.site.set_page("/about/", "About the project");
    let config = world.config();
    let newsroom = Newsroom::open_or_found(&config).unwrap();
    let store = newsroom.store();
    let client = gazette::http::client().unwrap();
    observe::capture(&config, store, &client).unwrap();
    let head = world.seed.commit(RID);
    let baseline = observe::capture(&config, store, &client).unwrap();
    let site =
        collect::capture_site(&client, &world.site.url(), store, &r("days/2026-10-15")).unwrap();
    assert_eq!(site.as_str(), "days/2026-10-15/site/site.json");
    let captured: SiteCapture = store.read_json(&site).unwrap();
    assert!(captured.problems.is_empty(), "{:?}", captured.problems);
    assert_eq!(captured.base_url, world.site.url());
    let pages: Vec<_> = captured
        .pages
        .iter()
        .map(|p| {
            (
                reqwest::Url::parse(&p.url).unwrap().path().to_string(),
                p.status,
            )
        })
        .collect();
    assert_eq!(pages, [("/".into(), 200), ("/about/".into(), 200)]);
    assert_eq!(
        store
            .read(&r("days/2026-10-15/site/pages/about/index.html"))
            .unwrap(),
        b"About the project"
    );
    assert_eq!(
        store.read(&r("days/2026-10-15/site/stats.json")).unwrap(),
        statistics().to_string().as_bytes()
    );
    let stats = captured.statistics.unwrap();
    assert_eq!(
        (
            stats.identities,
            stats.repositories,
            stats.issues,
            stats.commits,
            stats.patches,
            stats.releases
        ),
        (3, 3, 25, 2764, 54, 0)
    );
    assert_eq!(stats.generated_at, "2026-10-14T23:56:54Z");
    let date: EditionDate = "2026-10-15".parse().unwrap();
    collect::append_statistics(store, &date, &stats).unwrap();
    let mut changed = stats.clone();
    changed.commits = 9000;
    collect::append_statistics(store, &date, &changed).unwrap();
    let lines = store.read(&r(collect::SERIES)).unwrap();
    let line: serde_json::Value = serde_json::from_slice(&lines).unwrap();
    assert_eq!(line["date"], "2026-10-15");
    assert_eq!(line["commits"], 2764);
    assert_eq!(line["generated_at"], "2026-10-14T23:56:54Z");
    assert_eq!(
        collect::previous_statistics(store, &"2026-10-16".parse().unwrap()).unwrap(),
        Some((date, stats.clone()))
    );
    let changes = collect::changes(store, &baseline, Some(&stats), &date).unwrap();
    assert!(changes.statistics.unwrap().previous.is_none());
    let commits = &changes.commits[RID]["refs/heads/main"];
    assert_eq!(commits.len(), 1);
    assert_eq!(commits[0].sha, head);
    assert_eq!(commits[0].subject, "Continue the fixture");
    assert!(
        time::OffsetDateTime::parse(
            &commits[0].authored_at,
            &time::format_description::well_known::Rfc3339
        )
        .is_ok()
    );
}

#[test]
fn the_site_capture_fetches_each_page_file_once_without_queries_or_fragments() {
    use gazette_fakes::http::{Response, Server};

    let directory = tempfile::tempdir().unwrap();
    let store = Store::new(directory.path());
    let requests = Arc::new(Mutex::new(Vec::new()));
    let received = Arc::clone(&requests);
    let html = r#"<a href="/about/?lang=en#details">About</a>
        <a href="/about/">About</a><a href="/about/index.html">About file</a>
        <a href="/?lang=fr">Home</a><a href="/index.html">Home file</a>
        <a href="/story.html?lang=fr#read">Story</a><a href="/story.html">Story</a>"#;
    let server = Server::start(
        None,
        Arc::new(move |request| {
            received
                .lock()
                .unwrap()
                .push((request.path.clone(), request.query.clone()));
            if !request.query.is_empty() {
                return Response::html("A different language");
            }
            match request.path.as_str() {
                "/stats.json" => Response::json(&statistics()),
                "/" => Response::html(html),
                "/about/" => Response::html("About the project"),
                "/about/index.html" => Response::html("A different about page"),
                "/index.html" => Response::html("A different home page"),
                "/story.html" => Response::html("The story"),
                _ => Response::status(404),
            }
        }),
    );
    let site_url = format!("http://127.0.0.1:{}", server.port());
    let reference = collect::capture_site(
        &gazette::http::client().unwrap(),
        &site_url,
        &store,
        &r("days/aliases"),
    )
    .unwrap();
    let site: SiteCapture = store.read_json(&reference).unwrap();
    assert!(site.problems.is_empty(), "{:?}", site.problems);
    assert_eq!(site.pages.len(), 3);
    for (page, (path, file, body)) in site.pages.iter().zip([
        ("/", "index.html", html),
        ("/about/", "about/index.html", "About the project"),
        ("/story.html", "story.html", "The story"),
    ]) {
        assert_eq!(page.url, format!("{site_url}{path}"));
        assert_eq!(page.status, 200);
        assert_eq!(
            page.file.as_str(),
            format!("days/aliases/site/pages/{file}")
        );
        assert_eq!(store.read(&page.file).unwrap(), body.as_bytes());
    }
    assert_eq!(
        *requests.lock().unwrap(),
        ["/stats.json", "/", "/sitemap.xml", "/about/", "/story.html"]
            .map(|path| (path.to_string(), String::new()))
    );
}

#[test]
fn the_site_capture_records_pages_it_cannot_retain_and_keeps_collecting() {
    let world = World::new();
    let directory = tempfile::tempdir().unwrap();
    let store = Store::new(directory.path());
    world.site.set_page(
        "/",
        r#"<a href="/about/">About</a><a href="/bad//page.html">Bad path</a><a href="/story.html">Story</a>"#,
    );
    world.site.set_page("/about/", "About the project");
    world
        .site
        .set_page("/bad//page.html", "A page with a bad path");
    world.site.set_page("/story.html", "The story");
    let held = r("days/blocked/site/pages/about/index.html");
    store.write_once(&held, b"Already retained").unwrap();
    let reference = collect::capture_site(
        &gazette::http::client().unwrap(),
        &world.site.url(),
        &store,
        &r("days/blocked"),
    )
    .unwrap();
    let site: SiteCapture = store.read_json(&reference).unwrap();
    assert_eq!(site.pages.len(), 2);
    assert_eq!(site.problems.len(), 2);
    for path in ["/about/", "/bad//page.html"] {
        assert!(
            site.problems
                .iter()
                .any(|problem| problem.contains(&format!("{}{path}", world.site.url()))),
            "{:?}",
            site.problems
        );
    }
    assert_eq!(store.read(&held).unwrap(), b"Already retained");
    assert_eq!(
        store
            .read(&r("days/blocked/site/pages/story.html"))
            .unwrap(),
        b"The story"
    );
}

#[test]
fn a_capture_exports_from_a_newsroom_and_imports_into_another() {
    let world = World::new();
    let head = world.seed.publish_repository(RID);
    let config = world.config();
    let newsroom = Newsroom::open_or_found(&config).unwrap();
    let client = gazette::http::client().unwrap();
    let baseline = observe::capture(&config, newsroom.store(), &client).unwrap();
    let site = collect::capture_site(
        &client,
        &world.site.url(),
        newsroom.store(),
        &r("days/2026-10-15"),
    )
    .unwrap();
    fs::create_dir(world.newsroom.join("sources").join(RID).join("empty")).unwrap();
    let output = world.root().join("capture");
    collect::export(newsroom.store(), &baseline, Some(&site), &output).unwrap();
    assert!(output.join("sources").join(RID).join("empty").is_dir());
    let exported: SiteCapture =
        serde_json::from_slice(&fs::read(output.join("site/site.json")).unwrap()).unwrap();
    assert_eq!(exported.pages[0].file.as_str(), "pages/index.html");
    let captured = output.join("sources").join(RID);
    fs::create_dir_all(captured.join("hooks")).unwrap();
    fs::write(
        captured.join("hooks/reference-transaction"),
        "#!/bin/sh\ntouch hooked\n",
    )
    .unwrap();
    fs::set_permissions(
        captured.join("hooks/reference-transaction"),
        std::os::unix::fs::PermissionsExt::from_mode(0o755),
    )
    .unwrap();
    let mut config = fs::read_to_string(captured.join("config")).unwrap();
    config.push_str("[gazette]\n\tcaptured = true\n");
    fs::write(captured.join("config"), config).unwrap();
    let other = world.root().join("other");
    fs::create_dir(&other).unwrap();
    let store = Store::new(&other);
    for _ in 0..2 {
        let imported = collect::import(&output, &store, &r("days/2026-10-16")).unwrap();
        assert_eq!(imported.baseline, baseline);
        assert_eq!(
            store.read(&baseline).unwrap(),
            newsroom.store().read(&baseline).unwrap()
        );
        let read = observe::read_baseline(&store, &baseline).unwrap();
        for response in &read.manifest.responses {
            assert_eq!(
                store.read(&response.evidence).unwrap(),
                newsroom.store().read(&response.evidence).unwrap()
            );
        }
        let mirror = other.join("sources").join(RID);
        assert_eq!(
            gazette::git::git(&mirror, &["rev-parse", "--is-bare-repository"]).unwrap(),
            b"true\n"
        );
        assert!(!mirror.join("hooks/reference-transaction").exists());
        assert!(
            !fs::read_to_string(mirror.join("config"))
                .unwrap()
                .contains("captured"),
        );
        gazette::git::git(&mirror, &["update-ref", "refs/heads/probe", &head]).unwrap();
        assert!(!mirror.join("hooked").exists());
        assert_eq!(
            String::from_utf8(gazette::git::git(&mirror, &["rev-parse", "HEAD"]).unwrap())
                .unwrap()
                .trim(),
            head
        );
        let site: SiteCapture = store.read_json(&imported.site.unwrap()).unwrap();
        assert_eq!(
            site.pages[0].file.as_str(),
            "days/2026-10-16/site/pages/index.html"
        );
        assert!(store.exists(&site.pages[0].file).unwrap());
    }
    let read = observe::read_baseline(newsroom.store(), &baseline).unwrap();
    let evidence = &read.manifest.responses[0].evidence;
    fs::write(output.join(evidence.as_str()), b"changed").unwrap();
    let error = collect::import(&output, &store, &r("days/2026-10-17"))
        .unwrap_err()
        .to_string();
    assert!(error.contains(evidence.as_str()), "{error}");
}

#[test]
fn gazette_capture_writes_a_capture_directory_from_a_seed_or_a_newsroom() {
    let world = World::new();
    world.seed.publish_repository(RID);
    let output = world.root().join("from-seed");
    let result = world.gazette(&[
        "capture",
        "--seed-url",
        &world.seed.url(),
        "--node-id",
        NODE_ID,
        "--site-url",
        &world.site.url(),
        "--output",
        output.to_str().unwrap(),
    ]);
    assert!(result.status.success(), "{}", stderr(&result));
    for path in [
        "baseline.json",
        "site/stats.json",
        &format!("sources/{RID}"),
    ] {
        assert!(output.join(path).exists(), "{path}");
    }
    let config = world.config();
    let newsroom = Newsroom::open_or_found(&config).unwrap();
    let reference =
        observe::capture(&config, newsroom.store(), &gazette::http::client().unwrap()).unwrap();
    let baseline = observe::read_baseline(newsroom.store(), &reference).unwrap();
    fs::remove_file(world.newsroom.join("newsroom.json")).unwrap();
    let output = world.root().join("from-newsroom");
    let result = world.gazette(&[
        "capture",
        "--newsroom",
        world.newsroom.to_str().unwrap(),
        "--baseline",
        &baseline.id,
        "--output",
        output.to_str().unwrap(),
    ]);
    assert!(result.status.success(), "{}", stderr(&result));
    assert_eq!(
        fs::read(output.join("baseline.json")).unwrap(),
        newsroom.store().read(&reference).unwrap()
    );
    let result = world.gazette(&[
        "capture",
        "--seed-url",
        &world.seed.url(),
        "--newsroom",
        world.newsroom.to_str().unwrap(),
        "--output",
        output.to_str().unwrap(),
    ]);
    assert_eq!(result.status.code(), Some(2));
    let result = world.gazette(&[
        "capture",
        "--newsroom",
        world.newsroom.to_str().unwrap(),
        "--baseline",
        &baseline.id,
        "--site-url",
        &world.site.url(),
        "--output",
        output.to_str().unwrap(),
    ]);
    assert_eq!(result.status.code(), Some(2));
}

#[test]
fn edition_dates_and_statistics_refuse_malformed_values() {
    let date: EditionDate = "2026-10-15".parse().unwrap();
    assert_eq!(date.to_string(), "2026-10-15");
    assert_eq!(date.date(), time::macros::date!(2026 - 10 - 15));
    assert_eq!(serde_json::to_string(&date).unwrap(), "\"2026-10-15\"");
    assert_eq!(
        serde_json::from_str::<EditionDate>("\"2026-10-15\"").unwrap(),
        date
    );
    for bad in [
        "2026-1-15",
        "2026-10-5",
        "2026-02-30",
        "2026-10-15Z",
        " 2026-10-15",
        "+2026-10-15",
    ] {
        assert!(bad.parse::<EditionDate>().is_err(), "{bad}");
    }
    assert!(Statistics::parse(br#"{"version":1,"stats":{"identities":3}}"#).is_err());
    let mut value = statistics();
    value["stats"]["issues"] = json!(-1);
    assert!(Statistics::parse(value.to_string().as_bytes()).is_err());
}

#[test]
fn the_site_capture_bounds_links_and_records_fetch_problems() {
    let world = World::new();
    let root = world.root().join("store");
    fs::create_dir(&root).unwrap();
    let store = Store::new(root);
    let client = gazette::http::client().unwrap();
    let mut html = String::from(
        "<a href=\"https://elsewhere.example.invalid/\">away</a><a href=\"/\">home</a><a href=\"mailto:editor@example.invalid\">mail</a>",
    );
    for n in 0..60 {
        html.push_str(&format!("<a href=\"/page-{n}.html\">page</a>"));
        world.site.set_page(&format!("/page-{n}.html"), "Page");
    }
    world.site.set_page("/", &html);
    let site = collect::capture_site(&client, &world.site.url(), &store, &r("days/links")).unwrap();
    let site: SiteCapture = store.read_json(&site).unwrap();
    assert_eq!(site.pages.len(), 51);
    assert!(
        site.pages
            .iter()
            .all(|p| p.status == 200 && p.url.starts_with(&world.site.url()))
    );
    assert!(
        !store
            .exists(&r("days/links/site/pages/page-50.html"))
            .unwrap()
    );
    world.site.set_statistics(json!({"invalid": true}));
    let site =
        collect::capture_site(&client, &world.site.url(), &store, &r("days/invalid")).unwrap();
    let site: SiteCapture = store.read_json(&site).unwrap();
    assert!(site.statistics.is_none());
    assert!(site.problems.iter().any(|p| p.contains("stats.json")));
    // Port zero cannot accept a connection.
    let site =
        collect::capture_site(&client, "http://127.0.0.1:0", &store, &r("days/offline")).unwrap();
    let site: SiteCapture = store.read_json(&site).unwrap();
    assert!(site.statistics.is_none());
    assert!(site.pages.is_empty());
    assert!(!site.problems.is_empty());
}

#[test]
fn captures_refuse_symlinked_sources() {
    let world = World::new();
    world.seed.publish_repository(RID);
    let config = world.config();
    let newsroom = Newsroom::open_or_found(&config).unwrap();
    let reference =
        observe::capture(&config, newsroom.store(), &gazette::http::client().unwrap()).unwrap();
    let mirror = world.newsroom.join("sources").join(RID);
    std::os::unix::fs::symlink(world.config.as_path(), mirror.join("linked-file")).unwrap();
    let output = world.root().join("export");
    let error = collect::export(newsroom.store(), &reference, None, &output)
        .unwrap_err()
        .to_string();
    assert!(error.contains("symlink"), "{error}");
    fs::remove_file(mirror.join("linked-file")).unwrap();
    collect::export(newsroom.store(), &reference, None, &output).unwrap();
    std::os::unix::fs::symlink(
        world.config.as_path(),
        output.join("sources").join(RID).join("refs/linked-file"),
    )
    .unwrap();
    let target = world.root().join("import");
    fs::create_dir(&target).unwrap();
    let error = collect::import(&output, &Store::new(target), &r("days/import"))
        .unwrap_err()
        .to_string();
    assert!(error.contains("symlink"), "{error}");
}

#[test]
fn initial_heads_have_commits_and_the_series_uses_the_latest_earlier_date() {
    let world = World::new();
    let head = world.seed.publish_repository(RID);
    let config = world.config();
    let newsroom = Newsroom::open_or_found(&config).unwrap();
    let store = newsroom.store();
    let client = gazette::http::client().unwrap();
    let baseline = observe::capture(&config, store, &client).unwrap();
    let day: EditionDate = "2026-10-15".parse().unwrap();
    let changes = collect::changes(store, &baseline, None, &day).unwrap();
    assert!(changes.statistics.is_none());
    assert_eq!(changes.commits[RID]["refs/heads/main"][0].sha, head);
    let steady = observe::capture(&config, store, &client).unwrap();
    assert!(
        collect::changes(store, &steady, None, &day)
            .unwrap()
            .commits
            .is_empty()
    );
    let stats = Statistics::parse(statistics().to_string().as_bytes()).unwrap();
    for date in ["2026-10-14", "2026-10-12", "2026-10-16"] {
        collect::append_statistics(store, &date.parse().unwrap(), &stats).unwrap();
    }
    assert_eq!(
        collect::previous_statistics(store, &day)
            .unwrap()
            .unwrap()
            .0
            .to_string(),
        "2026-10-14"
    );
    assert!(
        collect::previous_statistics(store, &"2026-10-12".parse().unwrap())
            .unwrap()
            .is_none()
    );
}

#[test]
fn changes_read_the_head_alone_when_the_prior_commit_is_gone_from_the_mirror() {
    let world = World::new();
    let first = world.seed.publish_repository(RID);
    let config = world.config();
    let newsroom = Newsroom::open_or_found(&config).unwrap();
    let store = newsroom.store();
    let client = gazette::http::client().unwrap();
    observe::capture(&config, store, &client).unwrap();
    let head = world.seed.commit(RID);
    let baseline = observe::capture(&config, store, &client).unwrap();
    let mirror = world.newsroom.join("sources").join(RID);
    let git = |args: &[&str]| gazette::git::git(&mirror, args);
    fs::write(mirror.join("shallow"), format!("{head}\n")).unwrap();
    git(&["reflog", "expire", "--expire=now", "--all"]).unwrap();
    git(&["gc", "--quiet", "--prune=now"]).unwrap();
    assert!(git(&["cat-file", "-e", &format!("{first}^{{commit}}")]).is_err());
    let day: EditionDate = DATE.parse().unwrap();
    let changes = collect::changes(store, &baseline, None, &day).unwrap();
    let commits = &changes.commits[RID]["refs/heads/main"];
    assert_eq!(commits.len(), 1);
    assert_eq!(commits[0].sha, head);
}

#[test]
fn a_site_that_renders_in_the_browser_is_captured_as_one_shell_with_a_plain_statement() {
    use gazette_fakes::http::{Response, Server};

    let directory = tempfile::tempdir().unwrap();
    let store = Store::new(directory.path());
    let requests = Arc::new(Mutex::new(Vec::new()));
    let received = Arc::clone(&requests);
    let shell = r#"<!doctype html><html><head><title>Explorer</title>
        <link rel="stylesheet" href="/assets/app.css"><link rel="icon" href="/favicon.ico">
        <link rel="manifest" href="/manifest.json"><script type="module" src="/assets/app.js"></script>
        <style>body { margin: 0 }</style></head>
        <body><div id="app"></div><noscript>Turn on JavaScript to use the explorer.</noscript></body></html>"#;
    let server = Server::start(
        None,
        Arc::new(move |request| {
            received.lock().unwrap().push(request.path.clone());
            match request.path.as_str() {
                "/stats.json" => Response::json(&statistics()),
                _ => Response::html(shell),
            }
        }),
    );
    let site_url = format!("http://127.0.0.1:{}", server.port());
    let reference = collect::capture_site(
        &gazette::http::client().unwrap(),
        &site_url,
        &store,
        &r("days/shell"),
    )
    .unwrap();
    let site: SiteCapture = store.read_json(&reference).unwrap();
    assert!(site.problems.is_empty(), "{:?}", site.problems);
    assert!(site.statistics.is_some());
    assert_eq!(
        site.pages
            .iter()
            .map(|p| p.url.as_str())
            .collect::<Vec<_>>(),
        [format!("{site_url}/")]
    );
    let note = site.note.as_deref().unwrap();
    assert!(note.contains("no readable text"), "{note}");
    assert!(note.contains("browser"), "{note}");
    assert_eq!(
        *requests.lock().unwrap(),
        ["/stats.json", "/", "/sitemap.xml"]
    );
    let json: serde_json::Value = serde_json::from_slice(&store.read(&reference).unwrap()).unwrap();
    assert_eq!(json["note"], note);
}

#[test]
fn the_site_capture_keeps_pages_and_published_data_and_follows_an_xml_sitemap() {
    use gazette_fakes::http::{Response, Server};

    let directory = tempfile::tempdir().unwrap();
    let store = Store::new(directory.path());
    let requests = Arc::new(Mutex::new(Vec::new()));
    let received = Arc::clone(&requests);
    let root = r#"<html><body><h1>Project</h1><A class="nav" HREF='/story.html'>Story</A>
        <a href="/logo.png">Logo</a><a href="/release.tar.gz">Download</a>
        <a href="/data.json">Data</a><a href="/picture">Picture</a></body></html>"#;
    let sitemap = r#"<?xml version="1.0" encoding="UTF-8"?>
        <urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">
        <url><loc>SITE/docs/</loc></url><url><loc>SITE/story.html</loc></url>
        <url><loc>https://elsewhere.example.invalid/away/</loc></url></urlset>"#;
    let port = Arc::new(Mutex::new(0u16));
    let known = Arc::clone(&port);
    let server = Server::start(
        None,
        Arc::new(move |request| {
            received.lock().unwrap().push(request.path.clone());
            let site = format!("http://127.0.0.1:{}", known.lock().unwrap());
            match request.path.as_str() {
                "/stats.json" => Response::json(&statistics()),
                "/" => Response::html(root),
                "/sitemap.xml" => {
                    Response::typed("application/xml", sitemap.replace("SITE", &site))
                }
                "/story.html" => Response::html("<p>The story</p>"),
                "/docs/" => Response::html("<p>The documentation</p>"),
                "/data.json" => Response::json(&json!({"count": 3})),
                "/picture" => Response::typed("image/png", b"\x89PNG".to_vec()),
                _ => Response::status(404),
            }
        }),
    );
    *port.lock().unwrap() = server.port();
    let site_url = format!("http://127.0.0.1:{}", server.port());
    let reference = collect::capture_site(
        &gazette::http::client().unwrap(),
        &site_url,
        &store,
        &r("days/mapped"),
    )
    .unwrap();
    let site: SiteCapture = store.read_json(&reference).unwrap();
    assert!(site.problems.is_empty(), "{:?}", site.problems);
    assert!(site.note.is_none(), "{:?}", site.note);
    let pages: Vec<_> = site
        .pages
        .iter()
        .map(|p| p.url.strip_prefix(&site_url).unwrap())
        .collect();
    assert_eq!(pages, ["/", "/story.html", "/data.json", "/docs/"]);
    assert!(!store.exists(&r("days/mapped/site/pages/picture")).unwrap());
    let requested = requests.lock().unwrap().clone();
    for path in ["/logo.png", "/release.tar.gz", "/away/"] {
        assert!(!requested.iter().any(|p| p == path), "{requested:?}");
    }
    assert!(requested.iter().any(|p| p == "/picture"), "{requested:?}");
    assert_eq!(requested.iter().filter(|p| *p == "/story.html").count(), 1);
}

#[test]
fn a_root_that_is_not_an_html_page_is_a_capture_problem() {
    use gazette_fakes::http::{Response, Server};

    let directory = tempfile::tempdir().unwrap();
    let store = Store::new(directory.path());
    let server = Server::start(
        None,
        Arc::new(|request| match request.path.as_str() {
            "/stats.json" => Response::json(&statistics()),
            _ => Response::typed("text/plain", "Moved to another host."),
        }),
    );
    let site_url = format!("http://127.0.0.1:{}", server.port());
    let reference = collect::capture_site(
        &gazette::http::client().unwrap(),
        &site_url,
        &store,
        &r("days/plain"),
    )
    .unwrap();
    let site: SiteCapture = store.read_json(&reference).unwrap();
    assert!(site.pages.is_empty());
    assert_eq!(
        site.problems,
        [format!("{site_url}/ is not served as an HTML page")]
    );
    assert!(site.note.is_none());
}

#[test]
fn a_root_that_is_not_an_html_page_is_named_beside_a_statistics_problem() {
    use gazette_fakes::http::{Response, Server};

    let directory = tempfile::tempdir().unwrap();
    let store = Store::new(directory.path());
    let server = Server::start(
        None,
        Arc::new(|request| match request.path.as_str() {
            "/stats.json" => Response::status(404),
            _ => Response::typed("text/plain", "Moved to another host."),
        }),
    );
    let site_url = format!("http://127.0.0.1:{}", server.port());
    let reference = collect::capture_site(
        &gazette::http::client().unwrap(),
        &site_url,
        &store,
        &r("days/plain"),
    )
    .unwrap();
    let site: SiteCapture = store.read_json(&reference).unwrap();
    assert_eq!(
        site.problems,
        [
            format!("{site_url}/stats.json returned HTTP 404"),
            format!("{site_url}/ is not served as an HTML page"),
        ]
    );
}

#[test]
fn a_capture_moves_through_a_symlinked_parent_directory() {
    let world = World::new();
    world.seed.publish_repository(RID);
    let config = world.config();
    let newsroom = Newsroom::open_or_found(&config).unwrap();
    let client = gazette::http::client().unwrap();
    let baseline = observe::capture(&config, newsroom.store(), &client).unwrap();
    let site = collect::capture_site(
        &client,
        &world.site.url(),
        newsroom.store(),
        &r("days/linked"),
    )
    .unwrap();
    // As on a system whose /home is a symlink to var/home.
    let real = world.root().join("var-home-real");
    fs::create_dir(&real).unwrap();
    let home = world.root().join("home-link");
    std::os::unix::fs::symlink("var-home-real", &home).unwrap();
    let output = home.join("capture");
    collect::export(newsroom.store(), &baseline, Some(&site), &output).unwrap();
    assert!(real.join("capture/baseline.json").is_file());
    let other = home.join("other");
    fs::create_dir(&other).unwrap();
    let store = Store::new(&other);
    let imported = collect::import(&output, &store, &r("days/2026-10-16")).unwrap();
    assert_eq!(imported.baseline, baseline);
    assert!(store.exists(&imported.site.unwrap()).unwrap());
}

#[test]
fn an_imported_mirror_drops_the_alternates_its_capture_names() {
    let world = World::new();
    let head = world.seed.publish_repository(RID);
    let config = world.config();
    let newsroom = Newsroom::open_or_found(&config).unwrap();
    let baseline =
        observe::capture(&config, newsroom.store(), &gazette::http::client().unwrap()).unwrap();
    let output = world.root().join("capture");
    collect::export(newsroom.store(), &baseline, None, &output).unwrap();
    let info = output.join("sources").join(RID).join("objects/info");
    fs::create_dir_all(&info).unwrap();
    fs::write(info.join("alternates"), "/var/lib/elsewhere/objects\n").unwrap();
    fs::write(
        info.join("http-alternates"),
        "https://elsewhere.example.invalid/objects\n",
    )
    .unwrap();
    let other = world.root().join("other");
    fs::create_dir(&other).unwrap();
    collect::import(&output, &Store::new(&other), &r("days/2026-10-16")).unwrap();
    let mirror = other.join("sources").join(RID);
    for name in ["alternates", "http-alternates"] {
        assert!(
            fs::symlink_metadata(mirror.join("objects/info").join(name)).is_err(),
            "{name}"
        );
    }
    assert_eq!(
        String::from_utf8(gazette::git::git(&mirror, &["rev-parse", "HEAD"]).unwrap())
            .unwrap()
            .trim(),
        head
    );
}

fn seed_git(world: &World, path: &str, args: &[&str]) {
    let output = Command::new("git")
        .arg("-C")
        .arg(world.root().join("seed").join(path))
        .args([
            "-c",
            "user.name=Fixture",
            "-c",
            "user.email=fixture@example.invalid",
        ])
        .args(args)
        .output()
        .unwrap();
    assert!(output.status.success(), "{}", stderr(&output));
}

#[test]
fn a_new_mirror_points_head_at_the_seeds_default_branch() {
    for (default, expected) in [(Some("trunk"), "refs/heads/trunk"), (None, "")] {
        let world = World::new();
        let head = world.seed.publish_repository(RID);
        let bare = format!("{RID}.git");
        for branch in ["alpha", "trunk"] {
            seed_git(&world, &bare, &["branch", branch, "main"]);
        }
        seed_git(&world, &bare, &["update-server-info"]);
        world.seed.update(|state| {
            let entry = &mut state.listing[0][0];
            entry["refs"]["refs"]["refs/heads/alpha"] = json!(head);
            entry["refs"]["refs"]["refs/heads/trunk"] = json!(head);
            if let Some(default) = default {
                entry["payloads"] =
                    json!({"xyz.radicle.project": {"data": {"defaultBranch": default}}});
            }
        });
        let config = world.config();
        let newsroom = Newsroom::open_or_found(&config).unwrap();
        observe::capture(&config, newsroom.store(), &gazette::http::client().unwrap()).unwrap();
        let mirror = world.newsroom.join("sources").join(RID);
        let symbolic =
            String::from_utf8(gazette::git::git(&mirror, &["symbolic-ref", "HEAD"]).unwrap())
                .unwrap();
        if default.is_some() {
            assert_eq!(symbolic.trim(), expected);
        } else {
            assert!(symbolic.starts_with("refs/heads/"), "{symbolic}");
        }
    }
}

#[test]
fn a_comparison_reports_a_tag_that_moved_under_its_name() {
    let world = World::new();
    world.seed.publish_repository(RID);
    world.seed.tag(RID, "v1");
    let config = world.config();
    let newsroom = Newsroom::open_or_found(&config).unwrap();
    let client = gazette::http::client().unwrap();
    observe::capture(&config, newsroom.store(), &client).unwrap();
    world.seed.commit(RID);
    let bare = format!("{RID}.git");
    seed_git(&world, &bare, &["tag", "-f", "v1", "main"]);
    seed_git(&world, &bare, &["update-server-info"]);
    let later = observe::capture(&config, newsroom.store(), &client).unwrap();
    let comparison = observe::compare(newsroom.store(), &later).unwrap();
    let repository = &comparison.repositories[0];
    assert!(repository.new_tags.is_empty(), "{:?}", repository.new_tags);
    assert_eq!(repository.moved_tags, ["refs/tags/v1"]);
}

#[test]
fn changes_say_when_a_branch_lists_only_its_latest_commits() {
    let world = World::new();
    world.seed.publish_repository(RID);
    let work = format!(".work/{RID}");
    for n in 0..50 {
        seed_git(
            &world,
            &work,
            &["commit", "-q", "--allow-empty", "-m", &format!("Step {n}")],
        );
    }
    world.seed.commit(RID);
    let config = world.config();
    let newsroom = Newsroom::open_or_found(&config).unwrap();
    let store = newsroom.store();
    let client = gazette::http::client().unwrap();
    let baseline = observe::capture(&config, store, &client).unwrap();
    let day: EditionDate = DATE.parse().unwrap();
    let changes = collect::changes(store, &baseline, None, &day).unwrap();
    assert_eq!(changes.commits[RID]["refs/heads/main"].len(), 50);
    assert_eq!(
        changes.notes,
        [format!(
            "{RID} refs/heads/main: the latest 50 of 52 commits are listed."
        )]
    );
    world.seed.commit(RID);
    let next = observe::capture(&config, store, &client).unwrap();
    let changes = collect::changes(store, &next, None, &day).unwrap();
    assert_eq!(changes.commits[RID]["refs/heads/main"].len(), 1);
    assert!(changes.notes.is_empty(), "{:?}", changes.notes);
}

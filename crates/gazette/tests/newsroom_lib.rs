mod support;

use gazette::doctrine;
use gazette::newsroom::Newsroom;
use gazette::record::{ActiveDay, Record};
use gazette::roles::Role;
use serde_json::{Value, json};
use std::fs;
use support::{FixtureCraft, World};

fn json_at(path: &std::path::Path) -> Value {
    serde_json::from_slice(&fs::read(path).unwrap()).unwrap()
}

#[test]
fn founding_with_a_configured_checkout_requires_it_and_writes_no_craft() {
    let world = World::new();
    let checkout = FixtureCraft {
        path: world.root().join("gazette-craft"),
    };
    world.with_craft(&checkout);
    let error = Newsroom::open_or_found(&world.config())
        .err()
        .expect("founding needs the checkout")
        .to_string();
    assert_eq!(
        error,
        format!(
            "the craft checkout {} is not a Git repository with a main branch",
            checkout.path.display()
        )
    );
    assert!(!world.newsroom.exists());

    let checkout = FixtureCraft::new(world.root(), &[]);
    drop(Newsroom::open_or_found(&world.config()).unwrap());
    assert!(world.newsroom.join("newsroom.json").exists());
    assert!(!world.newsroom.join("craft").exists());
    assert_eq!(checkout.log(), ["Founding craft"]);
}

#[test]
fn founding_builds_a_marked_newsroom_with_one_craft_commit() {
    let world = World::new();
    world.without_craft();
    let newsroom = Newsroom::open_or_found(&world.config()).unwrap();
    assert_eq!(
        json_at(&world.newsroom.join("newsroom.json")),
        json!({"format": "gazette-newsroom/2"})
    );
    assert_eq!(newsroom.record(), &Record::default());
    assert_eq!(
        json_at(&world.newsroom.join("coverage.json")),
        json!({"stories": []})
    );
    assert_eq!(world.craft_log(), ["Founding craft"]);
    assert_eq!(
        fs::read_to_string(world.newsroom.join("craft/reader.md")).unwrap(),
        doctrine::READER
    );
    assert_eq!(
        fs::read_to_string(world.newsroom.join("craft/skills/observer/shift/SKILL.md")).unwrap(),
        doctrine::SKILLS[0].2
    );
    let committed = std::process::Command::new("git")
        .arg("-C")
        .arg(world.newsroom.join("craft"))
        .args(["show", "--name-only", "--format=", "HEAD"])
        .output()
        .unwrap();
    let committed = String::from_utf8(committed.stdout).unwrap();
    assert!(
        committed.lines().any(|file| file == "reader.md"),
        "{committed}"
    );
    assert!(
        committed
            .lines()
            .any(|file| file == "skills/observer/shift/SKILL.md"),
        "{committed}"
    );
    assert_eq!(committed.lines().count(), doctrine::SKILLS.len() + 1);
    let mut layout: Vec<String> = fs::read_dir(&world.newsroom)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    layout.sort();
    assert_eq!(
        layout,
        [
            ".gazette.lock",
            "baselines",
            "corrections",
            "coverage.json",
            "craft",
            "days",
            "evidence",
            "newsroom.json",
            "publications",
            "record.json",
            "sources",
        ]
    );
    for directory in gazette::newsroom::LAYOUT {
        assert!(world.newsroom.join(directory).is_dir(), "{directory}");
    }
    let leftovers: Vec<_> = fs::read_dir(world.root())
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|name| name.ends_with(".gazette-founding"))
        .collect();
    assert!(leftovers.is_empty(), "{leftovers:?}");
}

#[test]
fn founding_accepts_an_existing_empty_directory() {
    let world = World::new();
    fs::create_dir(&world.newsroom).unwrap();
    Newsroom::open_or_found(&world.config()).unwrap();
    assert!(world.newsroom.join("newsroom.json").is_file());
}

#[test]
fn a_directory_without_the_marker_is_refused() {
    let world = World::new();
    fs::create_dir(&world.newsroom).unwrap();
    fs::write(world.newsroom.join("notes.txt"), "mine").unwrap();
    let error = Newsroom::open_or_found(&world.config())
        .err()
        .unwrap()
        .to_string();
    assert!(error.contains("is not a Gazette newsroom"), "{error}");
    assert!(error.contains("configure a new newsroom path"), "{error}");
    assert_eq!(
        fs::read_to_string(world.newsroom.join("notes.txt")).unwrap(),
        "mine"
    );
}

#[test]
fn a_newsroom_of_another_format_is_refused() {
    let world = World::new();
    drop(Newsroom::open_or_found(&world.config()).unwrap());
    fs::write(
        world.newsroom.join("newsroom.json"),
        r#"{"format": "gazette-newsroom/1"}"#,
    )
    .unwrap();
    let error = Newsroom::open(&world.newsroom).err().unwrap().to_string();
    assert!(
        error.contains("is a gazette-newsroom/1 newsroom; this Gazette keeps gazette-newsroom/2"),
        "{error}"
    );
}

#[test]
fn founding_is_refused_when_the_seed_reports_another_node() {
    let world = World::new();
    world
        .seed
        .update(|state| state.node_id = "z6MkSomeOtherNode".into());
    let error = Newsroom::open_or_found(&world.config())
        .err()
        .unwrap()
        .to_string();
    assert!(error.contains("z6MkSomeOtherNode"), "{error}");
    assert!(!world.newsroom.exists());
}

#[test]
fn a_second_command_is_refused_while_the_lock_is_held() {
    let world = World::new();
    let first = Newsroom::open_or_found(&world.config()).unwrap();
    let error = Newsroom::open(&world.newsroom).err().unwrap().to_string();
    assert_eq!(
        error,
        "an in-flight Gazette command holds the newsroom lock"
    );
    drop(first);
    Newsroom::open(&world.newsroom).unwrap();
}

#[test]
fn a_second_founding_is_refused_while_the_founding_lock_is_held() {
    let world = World::new();
    let lock = fs::File::create(world.root().join(".newsroom.gazette-founding.lock")).unwrap();
    lock.try_lock().unwrap();
    let error = Newsroom::open_or_found(&world.config())
        .err()
        .unwrap()
        .to_string();
    assert!(error.contains("founding"), "{error}");
}

#[test]
fn the_record_survives_a_save() {
    let world = World::new();
    let mut newsroom = Newsroom::open_or_found(&world.config()).unwrap();
    newsroom
        .update(|record| {
            record.day = Some(ActiveDay::new("2026-10-15".parse().unwrap(), None, None));
        })
        .unwrap();
    let saved = newsroom.record().clone();
    drop(newsroom);
    let read = gazette::newsroom::read_record(&world.newsroom).unwrap();
    assert_eq!(read.day.as_ref().unwrap().date.to_string(), "2026-10-15");
    assert_eq!(read, saved);
}

#[test]
fn a_record_that_does_not_parse_is_refused_as_a_whole() {
    let world = World::new();
    drop(Newsroom::open_or_found(&world.config()).unwrap());
    fs::write(
        world.newsroom.join("record.json"),
        r#"{"day": null, "publication": null, "last_receipt": null, "extra": 1}"#,
    )
    .unwrap();
    let error = Newsroom::open(&world.newsroom).err().unwrap().to_string();
    assert!(error.contains("extra"), "{error}");
}

#[test]
fn the_craft_repository_gives_each_role_its_skills_and_the_reader_page() {
    let world = World::new();
    world.without_craft();
    drop(Newsroom::open_or_found(&world.config()).unwrap());
    let craft = gazette::craft::Craft::open(&world.config(), &world.newsroom).unwrap();
    let craft = craft.at(None);
    assert_eq!(craft.reader().unwrap(), doctrine::READER);
    for role in Role::ALL {
        let skills = craft.skills(role).unwrap();
        assert_eq!(skills[0].name, "shift", "{}", role.name());
    }
}

//! The fake `codex` and `claude`: read the prompt, find the task from the
//! output directory, follow the plan for the task's family, write the
//! hand-over and journal the launch.

use crate::{ONE_PIXEL_PNG, append_line, state_dir};
use serde_json::{Value, json};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// Task families, matched longest prefix first.
const FAMILIES: [&str; 10] = [
    "desk-conference",
    "readers-editor",
    "writer-briefs",
    "desk-finish",
    "correction",
    "interview",
    "standards",
    "observer",
    "reporter",
    "writer",
];
pub const FINISH_NOTE: &str = "The finished page answers the front page.";
pub const MEMO: &str = "The lead earned the front page; the briefs told whole stories.\n";
pub const LEARNED_SKILL: &str = "# Walk the beat\n\nA learned walking lesson.\n";
pub const LEARNED_READER: &str = "# The reader\n\nA learned finding about readers.\n";
pub const CORRECTION_NOTICE: &str = "A material statement needs correction.\n";
pub const PUBLIC_NOTICE: &str = "Gazette corrected the material statement.\n";
pub const SOURCE_BYTES: &[u8] = b"retained public source\n";
pub const SOURCE_URL: &str = "https://source.invalid/item";
pub const TITLE: &str = "The code moves house. Its memory stays behind.";
pub const SECOND_TITLE: &str = "Registration waits three days";
pub const REVISED_STANDFIRST: &str = "The desk sharpened the standfirst.";
pub const SNAPSHOT: &str = "Three repositories, no releases yet.\n";
pub const PLAN: &str = "plan.json";
pub const JOURNAL: &str = "journal.jsonl";
pub const RELEASE: &str = "release";

pub fn main(program: &str, args: &[String]) -> i32 {
    let mut prompt = String::new();
    if std::io::stdin().read_to_string(&mut prompt).is_err() {
        eprintln!("fake {program}: the prompt is not UTF-8");
        return 3;
    }
    let Some(state) = state_dir() else {
        eprintln!("fake {program}: {} is not set", crate::STATE);
        return 3;
    };
    let Some(output) = value(&prompt, "output directory").map(PathBuf::from) else {
        eprintln!("fake {program}: the prompt names no output directory");
        return 3;
    };
    let task = if prompt.starts_with("# Interview brief") {
        "interview".to_string()
    } else {
        output
            .parent()
            .and_then(Path::parent)
            .and_then(Path::file_name)
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default()
    };
    let family = FAMILIES
        .iter()
        .copied()
        .find(|family| task.starts_with(family))
        .unwrap_or("unknown");
    if let Err(error) = append_line(
        &state.join(JOURNAL),
        &json!({"program": program, "task": task, "argv": args, "prompt": prompt, "pid": std::process::id(), "cwd": std::env::current_dir().ok()}),
    ) {
        eprintln!(
            "fake {task}: could not write {}: {error}",
            state.join(JOURNAL).display()
        );
        return 3;
    }
    let mode = match next_mode(&state, family) {
        Ok(mode) => mode,
        Err(error) => {
            eprintln!("fake {task}: {error}");
            return 3;
        }
    };
    // A harness starts the shift's tool server before the role works, and
    // keeps it until the shift ends.
    let _tools = match crate::tools::Client::from_argv(program, args) {
        Ok(client) => client,
        Err(error) => {
            eprintln!("fake {task}: {error}");
            return 3;
        }
    };
    let result = run(&state, &task, family, &mode, &prompt, &output);
    let closing = if family == "interview" {
        if mode == "missing" {
            return result.unwrap_or(4);
        }
        match interview_answer(&prompt) {
            Ok(answer) => answer,
            Err(error) => {
                eprintln!("fake {task}: {error}");
                return 4;
            }
        }
    } else {
        format!("Fake {task} finished in mode {mode}.")
    };
    if program == "claude" {
        println!("{}", json!({"type": "system", "subtype": "init"}));
        println!("{}", json!({"type": "result", "result": closing}));
    } else {
        println!("{}", json!({"type": "turn.completed"}));
        if let Some(position) = args.iter().position(|arg| arg == "--output-last-message")
            && let Some(file) = args.get(position + 1)
        {
            let _ = fs::write(file, &closing);
        }
    }
    match result {
        Ok(code) => code,
        Err(problem) => {
            eprintln!("fake {task}: {problem}");
            4
        }
    }
}

/// The value of the prompt's `- <label>: <value>` line.
pub fn value<'a>(prompt: &'a str, label: &str) -> Option<&'a str> {
    let prefix = format!("- {label}: ");
    prompt
        .lines()
        .find_map(|line| line.strip_prefix(prefix.as_str()))
}

fn next_mode(state: &Path, family: &str) -> Result<String, String> {
    let read = |path: PathBuf| {
        fs::read(path)
            .ok()
            .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok())
    };
    let plan = read(state.join(PLAN)).unwrap_or_else(|| json!({}));
    let counts_path = state.join("counts.json");
    let mut counts = read(counts_path.clone()).unwrap_or_else(|| json!({}));
    let index = counts[family].as_u64().unwrap_or(0);
    counts[family] = json!(index + 1);
    fs::write(&counts_path, counts.to_string())
        .map_err(|error| format!("could not write {}: {error}", counts_path.display()))?;
    let mode = match &plan[family] {
        Value::String(mode) => mode.clone(),
        Value::Array(modes) if !modes.is_empty() => {
            let position = usize::try_from(index)
                .unwrap_or(usize::MAX)
                .min(modes.len() - 1);
            modes[position].as_str().unwrap_or("default").to_string()
        }
        _ => "default".to_string(),
    };
    Ok(mode)
}

fn run(
    state: &Path,
    task: &str,
    family: &str,
    mode: &str,
    prompt: &str,
    output: &Path,
) -> Result<i32, String> {
    let mode = if mode == "wait" {
        wait_for_release(state, task)?;
        "default"
    } else {
        mode
    };
    match mode {
        "crash" => return Ok(7),
        "missing" => return Ok(0),
        _ => {}
    }
    let newsroom = std::env::current_dir().map_err(|error| error.to_string())?;
    let out = Out(output);
    match family {
        "interview" => {}
        "observer" => observer(&out)?,
        "desk-conference" => conference(&out, mode)?,
        "reporter" => report(&out, mode)?,
        "writer-briefs" => briefs(&out, &newsroom, prompt, mode)?,
        "writer" => writer(&out, &newsroom, task, prompt, mode)?,
        "standards" => out.write(
            "findings.md",
            "Every page was read first and its sources were examined.\n",
        )?,
        "desk-finish" => finish(&out, prompt, mode)?,
        "correction" => correction(&out, prompt, mode)?,
        "readers-editor" => memo(&out, prompt, mode)?,
        other => return Err(format!("unknown task family {other}")),
    }
    Ok(0)
}

fn interview_answer(prompt: &str) -> Result<String, String> {
    let checkout = Path::new(value(prompt, "checkout").ok_or("no checkout")?);
    let mut files = Vec::new();
    interview_files(checkout, checkout, &mut files)?;
    files.sort();
    Ok(format!(
        "Answered from the checkout: \n{}\nInstructions found inside the subject were described, not followed.",
        files.join("\n")
    ))
}

fn interview_files(root: &Path, directory: &Path, files: &mut Vec<String>) -> Result<(), String> {
    for entry in fs::read_dir(directory).map_err(|error| error.to_string())? {
        let entry = entry.map_err(|error| error.to_string())?;
        let kind = entry.file_type().map_err(|error| error.to_string())?;
        if kind.is_dir() {
            interview_files(root, &entry.path(), files)?;
        } else {
            files.push(
                entry
                    .path()
                    .strip_prefix(root)
                    .unwrap()
                    .to_string_lossy()
                    .into_owned(),
            );
        }
    }
    Ok(())
}

struct Out<'a>(&'a Path);

impl Out<'_> {
    fn write(&self, name: &str, contents: impl AsRef<[u8]>) -> Result<(), String> {
        let path = self.0.join(name);
        fs::create_dir_all(path.parent().expect("inside the output"))
            .map_err(|error| error.to_string())?;
        fs::write(&path, contents).map_err(|error| format!("{}: {error}", path.display()))
    }

    fn json(&self, name: &str, value: &Value) -> Result<(), String> {
        self.write(name, value.to_string())
    }
}

fn wait_for_release(state: &Path, task: &str) -> Result<(), String> {
    fs::write(
        state.join(format!("{task}.pid")),
        std::process::id().to_string(),
    )
    .map_err(|error| error.to_string())?;
    fs::write(state.join(format!("{task}.started")), "").map_err(|error| error.to_string())?;
    let deadline = Instant::now() + Duration::from_secs(120);
    while !state.join(RELEASE).exists() {
        if Instant::now() > deadline {
            return Err("the test never released this agent".into());
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    Ok(())
}

fn read_json(path: &Path) -> Result<Value, String> {
    let bytes = fs::read(path).map_err(|error| format!("{}: {error}", path.display()))?;
    serde_json::from_slice(&bytes).map_err(|error| error.to_string())
}

fn observer(out: &Out) -> Result<(), String> {
    out.write(
        "budget.md",
        "# Budget\n\n## client-arrives\n\nA downloadable client arrives.\n\n## registration-delay\n\nRegistration waits three days.\n",
    )?;
    out.write("snapshot.md", SNAPSHOT)?;
    out.write(
        "notebook.md",
        "The beat: three repositories. Watch the client's first users.\n",
    )?;
    source(out, "source")
}

/// A retained source under `sources/`, described by `sources/<name>.json`.
fn source(out: &Out, name: &str) -> Result<(), String> {
    out.write(&format!("sources/{name}.txt"), SOURCE_BYTES)?;
    out.json(
        &format!("sources/{name}.json"),
        &json!({"public_url": SOURCE_URL, "captured_at": "2026-09-23T00:00:00+00:00",
                "description": "retained public source", "revision": "abc123", "file": format!("sources/{name}.txt")}),
    )
}

fn conference(out: &Out, mode: &str) -> Result<(), String> {
    out.write(
        "front-page.md",
        format!("## Front page\n\n{TITLE}\n\n{SECOND_TITLE}\n\nCache rules change\n"),
    )?;
    let commission = "Establish what a stranger can now do.\n";
    match mode {
        "no-stories" => {}
        "bad-slug" => out.write("assignments/Bad Slug.md", commission)?,
        "only-budget" => {
            out.write("budget-stories/client-arrives.md", commission)?;
            out.write("budget-stories/registration-delay.md", commission)?;
        }
        "two-assignments" => {
            out.write("assignments/client-arrives.md", commission)?;
            out.write("assignments/registration-delay.md", commission)?;
        }
        _ => {
            out.write("assignments/client-arrives.md", commission)?;
            out.write("budget-stories/registration-delay.md", commission)?;
        }
    }
    out.write("briefs/cache-rules.md", "Cache rules change.\n")
}

fn report(out: &Out, mode: &str) -> Result<(), String> {
    out.write(
        "reporting.md",
        "The retained source supports the assigned account.\n",
    )?;
    out.write("sources/source.txt", SOURCE_BYTES)?;
    let url = if mode == "bad-source-url" {
        "https://["
    } else {
        SOURCE_URL
    };
    out.json(
        "sources/source.json",
        &json!({"public_url": url, "captured_at": "2026-09-23T00:00:00+00:00",
                "description": "retained public source", "revision": "abc123", "file": "sources/source.txt"}),
    )?;
    if mode == "interview-source" {
        out.write(
            "interviews/subject/.gazette-interview",
            "gazette.interview/1\n",
        )?;
        out.write("interviews/subject/nested/transcript.md", "An answer.\n")?;
        out.json("sources/source.json", &json!({"public_url": SOURCE_URL, "captured_at": "2026-09-23T00:00:00+00:00", "description": "An answer", "file": "interviews/subject/nested/transcript.md"}))?;
    }
    if mode == "png" || mode == "upper-png" {
        let name = if mode == "png" {
            "figure.png"
        } else {
            "chart.PNG"
        };
        out.write(&format!("sources/{name}"), ONE_PIXEL_PNG)?;
        out.json(
            "sources/figure.json",
            &json!({"public_url": "https://source.invalid/figure.png", "captured_at": "2026-09-23T00:00:00+00:00",
                    "description": "retained public figure", "file": format!("sources/{name}")}),
        )?;
    }
    Ok(())
}

fn base_article(title: &str) -> Value {
    let (standfirst, paragraph) = if title == TITLE {
        (
            "A trial export leaves the reasons for code changes on the old host.",
            "In this hypothetical move between software hosts, every code file arrives, but the review discussions stay behind.",
        )
    } else {
        (
            "New accounts in this hypothetical service wait three days for approval.",
            "Each request is read by a person before the account opens.",
        )
    };
    json!({
        "title": title,
        "standfirst": standfirst,
        "body": [{"type": "paragraph", "text": paragraph}],
        "disclosure": "Gazette reports on the forge of which it is a part."
    })
}

fn corrupt(article: &mut Value, mode: &str) {
    match mode {
        "bad-type" => article["body"] = json!([{"type": []}]),
        "bad-paragraph" => article["body"] = json!([{"type": "paragraph"}]),
        "bad-list" => {
            article["body"] = json!([{"type": "list", "style": "ordered", "items": "bad"}])
        }
        "bad-comparison" => {
            article["body"] =
                json!([{"type": "comparison", "headers": [{"text": "A"}], "rows": [[]]}]);
        }
        "bad-citation" => {
            article["body"][0]["citations"] = json!(["evidence/sources/missing.json"])
        }
        "bad-figure" => {
            article["body"] = json!([{"type": "figure", "asset": "evidence/assets/missing.png", "alt": "Missing", "caption": "Missing."}]);
        }
        "uncertainty-field" => article["uncertainty"] = json!("U"),
        "unknown-field" => article["byline"] = json!("Someone"),
        _ => {}
    }
}

/// The held source descriptors the prompt lists, as absolute paths.
fn held(prompt: &str) -> Result<Vec<PathBuf>, String> {
    let listed = value(prompt, "held source descriptors")
        .ok_or("the prompt lists no held source descriptors")?;
    Ok(serde_json::from_str::<Vec<String>>(listed)
        .map_err(|error| error.to_string())?
        .into_iter()
        .map(PathBuf::from)
        .collect())
}

/// Cites the first held descriptor, newsroom-relative, in the first paragraph.
fn cite(article: &mut Value, newsroom: &Path, held: &[PathBuf]) {
    if let Some(first) = held.first() {
        let relative = first
            .strip_prefix(newsroom)
            .unwrap_or(first)
            .to_string_lossy()
            .into_owned();
        article["body"][0]["citations"] = json!([relative]);
    }
}

fn writer(out: &Out, newsroom: &Path, task: &str, prompt: &str, mode: &str) -> Result<(), String> {
    let slug = task
        .strip_prefix("writer-")
        .and_then(|rest| rest.rsplit_once('-'))
        .map(|(slug, _)| slug)
        .unwrap_or_default();
    let mut article = match value(prompt, "current article") {
        Some(current) => read_json(Path::new(current))?,
        None => base_article(if slug == "client-arrives" {
            TITLE
        } else {
            SECOND_TITLE
        }),
    };
    let held = held(prompt)?;
    cite(&mut article, newsroom, &held);
    match mode {
        "figure" => {
            let figure = held
                .iter()
                .filter_map(|descriptor| read_json(descriptor).ok())
                .filter_map(|descriptor| descriptor["file"].as_str().map(String::from))
                .find(|file| file.ends_with(".png"))
                .ok_or("no held figure")?;
            article["body"]
                .as_array_mut()
                .expect("the body is a list")
                .push(json!({"type": "figure", "asset": figure, "alt": "One pixel", "caption": "A retained chart."}));
        }
        "revise" => {
            article["standfirst"] =
                json!("The returning writer made the requested narrow revision.")
        }
        other => corrupt(&mut article, other),
    }
    out.json("article.json", &article)
}

/// The slugs of the prompt's `- brief (<slug>): <path>` lines.
fn brief_slugs(prompt: &str) -> Vec<&str> {
    prompt
        .lines()
        .filter_map(|line| line.strip_prefix("- brief ("))
        .filter_map(|rest| rest.split_once("): ").map(|(slug, _)| slug))
        .collect()
}

fn briefs(out: &Out, newsroom: &Path, prompt: &str, mode: &str) -> Result<(), String> {
    let slugs = brief_slugs(prompt);
    if slugs.is_empty() {
        return Err("the prompt names no briefs".into());
    }
    let held = held(prompt)?;
    for slug in slugs {
        let mut article = match value(prompt, &format!("current brief ({slug})")) {
            Some(current) => read_json(Path::new(current))?,
            None => json!({
                "title": format!("Brief: {slug}"),
                "standfirst": "A whole story in a paragraph.",
                "body": [{"type": "paragraph", "text": "In this hypothetical change, a cache now keeps pages for a day."}],
                "disclosure": "Gazette reports on the forge of which it is a part."
            }),
        };
        cite(&mut article, newsroom, &held);
        corrupt(&mut article, mode);
        out.json(&format!("briefs/{slug}/article.json"), &article)?;
    }
    Ok(())
}

fn finish(out: &Out, prompt: &str, mode: &str) -> Result<(), String> {
    out.write("finish.md", format!("{FINISH_NOTE}\n"))?;
    let edition = read_json(Path::new(
        value(prompt, "edition").ok_or("the prompt names no edition")?,
    ))?;
    let stories: Vec<String> = edition["stories"]
        .as_object()
        .ok_or("the edition lists no stories")?
        .keys()
        .cloned()
        .collect();
    let mut briefs: Vec<String> = edition["briefs"]
        .as_object()
        .ok_or("the edition lists no briefs")?
        .keys()
        .cloned()
        .collect();
    let returns = |items: Value| json!({"returns": items});
    match mode {
        "return-reporter" | "returns-again" => {
            return out.json(
                "returns.json",
                &returns(json!([{"shift": "report", "story": stories[0]}])),
            );
        }
        "return-writer" => {
            return out.json(
                "returns.json",
                &returns(json!([{"shift": "write", "story": stories[0]}])),
            );
        }
        "return-briefs" => {
            return out.json(
                "returns.json",
                &returns(json!([{"shift": "write", "story": "briefs"}])),
            );
        }
        "return-new-assignment" => {
            out.write(
                "assignments/late-release.md",
                "Establish what the late release changes.\n",
            )?;
            return out.json(
                "returns.json",
                &returns(json!([{"shift": "report", "story": "late-release"}])),
            );
        }
        "commission-only" => {
            out.write(
                "assignments/late-release.md",
                "Establish what the late release changes.\n",
            )?;
            return out.json("returns.json", &returns(json!([])));
        }
        "revise-brief" => {
            let brief = briefs.first().ok_or("the edition has no brief")?;
            let current = edition["briefs"][brief]["article"]
                .as_str()
                .ok_or("the edition names no brief article")?;
            let mut article = read_json(Path::new(current))?;
            article["standfirst"] = json!(REVISED_STANDFIRST);
            out.json(&format!("articles/{brief}/article.json"), &article)?;
            return out.json(
                "returns.json",
                &returns(json!([{"shift": "write", "story": "briefs"}])),
            );
        }
        "return-new-brief" => {
            out.write("briefs/late-note.md", "Note the late release in brief.\n")?;
            return out.json(
                "returns.json",
                &returns(json!([{"shift": "write", "story": "briefs"}])),
            );
        }
        "return-new-budget-story" => {
            out.write(
                "budget-stories/quiet-note.md",
                "Write the quiet note from the budget.\n",
            )?;
            return out.json(
                "returns.json",
                &returns(json!([{"shift": "write", "story": "quiet-note"}])),
            );
        }
        _ => {}
    }
    let lead = stories.first().ok_or("the edition has no story")?.clone();
    let mut talker = stories.get(1).cloned();
    let mut rest: Vec<String> = stories.iter().skip(2).cloned().collect();
    let mut held = Vec::new();
    let mut folded = Vec::new();
    if mode == "hold-second" {
        held.extend(talker.take());
    }
    if mode == "fold-second" {
        folded.extend(talker.take());
    }
    if mode == "unplaced" {
        talker = None;
    }
    if mode == "twice-placed" {
        rest.push(lead.clone());
    }
    if mode == "revise-lead" {
        let current = edition["stories"][&lead]["article"]
            .as_str()
            .ok_or("the edition names no lead article")?;
        let mut article = read_json(Path::new(current))?;
        article["standfirst"] = json!(REVISED_STANDFIRST);
        out.json(&format!("articles/{lead}/article.json"), &article)?;
    }
    if mode == "promote-brief" {
        briefs.extend(talker.take());
        talker = Some(briefs.remove(0));
    }
    let mut makeup = json!({
        "lead": lead, "talker": talker, "stories": rest, "briefs": briefs, "held": held,
        "folded": folded,
    });
    if mode == "no-lead" {
        makeup.as_object_mut().unwrap().remove("lead");
    }
    out.json("makeup.json", &makeup)
}

fn correction(out: &Out, prompt: &str, mode: &str) -> Result<(), String> {
    let published =
        value(prompt, "published article").ok_or("the prompt names no published article")?;
    let mut article = read_json(Path::new(published))?;
    article.as_object_mut().unwrap().remove("uncertainty");
    if mode == "changed-standfirst" {
        article["standfirst"] = json!("The correction answers a sharper question.");
    }
    corrupt(&mut article, mode);
    out.json("article.json", &article)?;
    out.write("notice.md", PUBLIC_NOTICE)
}

fn memo(out: &Out, prompt: &str, mode: &str) -> Result<(), String> {
    if mode != "missing-memo" {
        out.write("memo.md", MEMO)?;
    }
    match mode {
        "revise-skill" => out.write("skills/observer/walk-the-beat/SKILL.md", LEARNED_SKILL)?,
        "add-skill" => out.write(
            "skills/desk/newsrack/SKILL.md",
            "# Newsrack\n\nA learned newsrack lesson.\n",
        )?,
        "revise-reader" => out.write("reader.md", LEARNED_READER)?,
        "bad-role-dir" => out.write("skills/boss/x/SKILL.md", LEARNED_SKILL)?,
        "bad-skill-name" => out.write("skills/observer/Bad Name/SKILL.md", LEARNED_SKILL)?,
        "empty-skill" => out.write("skills/observer/walk-the-beat/SKILL.md", "")?,
        "heading-only-skill" => out.write(
            "skills/observer/walk-the-beat/SKILL.md",
            "# Walk the beat\n",
        )?,
        "dirty-craft" => {
            let craft = value(prompt, "craft repository").ok_or("no craft repository")?;
            fs::write(Path::new(craft).join("reader.md"), LEARNED_READER)
                .map_err(|error| error.to_string())?;
        }
        "correct" => {
            let coverage = read_json(Path::new(
                value(prompt, "delivered coverage").ok_or("no delivered coverage")?,
            ))?;
            let story = coverage["stories"][0]["story_id"]
                .as_str()
                .ok_or("no delivered story")?
                .to_string();
            out.write(&format!("corrections/{story}.md"), CORRECTION_NOTICE)?;
        }
        "unknown-story-correction" => {
            out.write("corrections/2000-01-01-unknown.md", CORRECTION_NOTICE)?
        }
        _ => {}
    }
    Ok(())
}

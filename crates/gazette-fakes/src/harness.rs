//! The fake `codex` and `claude`: read the prompt, find the task from the
//! output directory, follow the plan for the task's family, write the
//! hand-over and journal the launch.

use crate::{ONE_PIXEL_PNG, append_line, state_dir};
use serde_json::{Value, json};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const FAMILIES: [&str; 9] = [
    "interview",
    "reporter-pitch",
    "reporter-report",
    "editor-meeting",
    "editor-finish",
    "editor-correction",
    "writer",
    "standards",
    "readers-editor",
];
pub const MEETING_NOTE: &str = "The meeting compared both pitches.";
pub const MEETING_CHALLENGE: &str =
    "The reporter must compare the public consequences of both pitches.";
pub const FINISH_NOTE: &str = "The finished page answers the assignment.";
pub const FINISH_CHALLENGE: &str = "The next version must make the central consequence visible.";
pub const LEARNED_REPORTER: &str = "# Reporter\n\nA learned fixture lesson.\n";
pub const LEARNED_SKILL: &str = "# Interview\n\nA learned interview lesson.\n";
pub const CORRECTION_NOTICE: &str = "A material statement needs correction.\n";
pub const PUBLIC_NOTICE: &str = "Gazette corrected the material statement.\n";
pub const SOURCE_BYTES: &[u8] = b"retained public source\n";
pub const SOURCE_URL: &str = "https://source.invalid/item";
pub const TITLE: &str = "The code moves house. Its memory stays behind.";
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
        "reporter-pitch" => {
            out.write(
                "pitches/pitch-a.md",
                "# The containing story\n\nReport the bounded observation.\n",
            )?;
            out.write(
                "pitches/pitch-b.md",
                "# The alternate story\n\nReport the visible detail.\n",
            )?;
            out.write("recommendation.md", "Recommend pitch-a.md.\n")?;
        }
        "editor-meeting" => meeting(&out, prompt, mode)?,
        "reporter-report" => report(&out, mode)?,
        "writer" => writer(&out, &newsroom, prompt, mode)?,
        "standards" => out.write(
            "findings.md",
            "The page was read first and its source was examined.\n",
        )?,
        "editor-finish" => finish(&out, prompt, mode)?,
        "editor-correction" => correction(&out, prompt, mode)?,
        "readers-editor" => review(&out, prompt, mode)?,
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

fn meeting(out: &Out, prompt: &str, mode: &str) -> Result<(), String> {
    let mut note = MEETING_NOTE.to_string();
    let decision = match mode {
        "send_back" => {
            note = format!("{note} {MEETING_CHALLENGE}");
            json!({"decision": "send_back"})
        }
        "hold" => json!({"decision": "hold"}),
        "alternate" => json!({"decision": "assign", "pitch": "pitch-b.md"}),
        "unknown-pitch" => json!({"decision": "assign", "pitch": "absent.md"}),
        "decision-array" => json!({"decision": []}),
        _ => {
            let pitches = Path::new(value(prompt, "pitches").ok_or("no pitches")?);
            let pitch = if pitches.join("pitch-a.md").is_file() {
                "pitch-a.md".to_string()
            } else {
                let mut names = Vec::new();
                for entry in fs::read_dir(pitches).map_err(|error| error.to_string())? {
                    let entry = entry.map_err(|error| error.to_string())?;
                    let name = entry.file_name().to_string_lossy().into_owned();
                    if name.ends_with(".md") && entry.path().is_file() {
                        names.push(name);
                    }
                }
                names.sort();
                names.into_iter().next().ok_or("no .md pitch")?
            };
            json!({"decision": "assign", "pitch": pitch})
        }
    };
    out.write("meeting.md", format!("{note}\n"))?;
    out.json("decision.json", &decision)
}

fn report(out: &Out, mode: &str) -> Result<(), String> {
    out.write(
        "reporting.md",
        "The retained source supports the assigned account.\n",
    )?;
    out.write(
        "beat.md",
        "The beat remembers the bounded observation and its source.\n",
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

fn base_article() -> Value {
    json!({
        "title": TITLE,
        "standfirst": "A trial export leaves the reasons for code changes on the old host.",
        "body": [{"type": "paragraph", "text": "In this hypothetical move between software hosts, every code file arrives, but the review discussions stay behind."}],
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

fn writer(out: &Out, newsroom: &Path, prompt: &str, mode: &str) -> Result<(), String> {
    let mut article = match value(prompt, "current article") {
        Some(current) => read_json(Path::new(current))?,
        None => base_article(),
    };
    let listed = value(prompt, "held source descriptors")
        .ok_or("the prompt lists no held source descriptors")?;
    let held: Vec<PathBuf> = serde_json::from_str::<Vec<String>>(listed)
        .map_err(|error| error.to_string())?
        .into_iter()
        .map(PathBuf::from)
        .collect();
    if let Some(first) = held.first() {
        let relative = first
            .strip_prefix(newsroom)
            .unwrap_or(first)
            .to_string_lossy()
            .into_owned();
        article["body"][0]["citations"] = json!([relative]);
    }
    match mode {
        "note" => out.write("note.md", "The assignment keeps the reader outside.\n")?,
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

fn finish(out: &Out, prompt: &str, mode: &str) -> Result<(), String> {
    let mut note = FINISH_NOTE.to_string();
    let decision = match mode {
        "send_reporter" => {
            note = format!("{note} {FINISH_CHALLENGE}");
            json!({"decision": "send_back", "target": "reporter"})
        }
        "send_writer" => {
            note = format!("{note} {FINISH_CHALLENGE}");
            json!({"decision": "send_back", "target": "writer"})
        }
        "spike" => json!({"decision": "spike"}),
        "decision-array" => json!({"decision": []}),
        _ => json!({"decision": "approve"}),
    };
    out.write("finish.md", format!("{note}\n"))?;
    let writer_article =
        value(prompt, "writer article").ok_or("the prompt names no writer article")?;
    let mut article = read_json(Path::new(writer_article))?;
    corrupt(&mut article, mode);
    out.json("article.json", &article)?;
    out.json("decision.json", &decision)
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

fn review(out: &Out, prompt: &str, mode: &str) -> Result<(), String> {
    out.write(
        "critique.md",
        "The cycle's consequential choices were reviewed.\n",
    )?;
    let mut learning = json!({"craft": {}, "corrections": []});
    let skill = match mode {
        "revise-skill" => Some(("interview", "skills/interview/SKILL.md", LEARNED_SKILL)),
        "add-skill" => Some((
            "newsrack",
            "skills/newsrack/SKILL.md",
            "# Newsrack\n\nA learned newsrack lesson.\n",
        )),
        "bad-skill-name" => Some(("Bad Name", "skills/interview/SKILL.md", LEARNED_SKILL)),
        "slash-skill-name" => Some(("inter/view", "skills/interview/SKILL.md", LEARNED_SKILL)),
        "uppercase-skill-name" => Some(("Interview", "skills/interview/SKILL.md", LEARNED_SKILL)),
        "outside-skill-path" => Some(("interview", "../SKILL.md", LEARNED_SKILL)),
        "absolute-skill-path" => Some(("interview", "/SKILL.md", LEARNED_SKILL)),
        "symlink-skill-path" => Some(("interview", "skills/interview/SKILL.md", LEARNED_SKILL)),
        "heading-only-skill" => Some((
            "interview",
            "skills/interview/SKILL.md",
            "# Interview\n\n## Technique\n",
        )),
        "empty-skill" => Some(("interview", "skills/interview/SKILL.md", "")),
        _ => None,
    };
    if let Some((name, path, text)) = skill {
        if mode == "symlink-skill-path" {
            out.write("../skill-source/SKILL.md", text)?;
            fs::create_dir_all(out.0.join("skills")).map_err(|error| error.to_string())?;
            std::os::unix::fs::symlink(
                out.0.parent().unwrap().join("skill-source"),
                out.0.join("skills/interview"),
            )
            .map_err(|error| error.to_string())?;
        } else if mode == "add-skill" {
            out.write(path, text)?;
        } else {
            out.write("skills/interview/SKILL.md", text)?;
        }
        learning["skills"] = json!({name: path});
        if mode != "revise-skill" && mode != "add-skill" {
            out.write("craft/reporter.md", LEARNED_REPORTER)?;
            learning["craft"] = json!({"reporter": "craft/reporter.md"});
        }
    }
    if mode == "revise" || mode == "revise-and-correct" {
        out.write("craft/reporter.md", LEARNED_REPORTER)?;
        learning["craft"] = json!({"reporter": "craft/reporter.md"});
    }
    if mode == "correct" || mode == "revise-and-correct" || mode == "duplicate-correct" {
        let coverage = read_json(Path::new(
            value(prompt, "delivered coverage").ok_or("no delivered coverage")?,
        ))?;
        let story = coverage["stories"][0]["story_id"]
            .as_str()
            .ok_or("no delivered story")?
            .to_string();
        out.write("corrections/notice.md", CORRECTION_NOTICE)?;
        learning["corrections"] = json!([{"story_id": story, "notice": "corrections/notice.md"}]);
        if mode == "duplicate-correct" {
            out.write("corrections/again.md", CORRECTION_NOTICE)?;
            learning["corrections"] = json!([
                {"story_id": story, "notice": "corrections/notice.md"},
                {"story_id": story, "notice": "corrections/again.md"}
            ]);
        }
    }
    if mode == "malformed" {
        learning["corrections"] = json!([{"story_id": [], "notice": null}]);
    }
    out.json("learning.json", &learning)
}

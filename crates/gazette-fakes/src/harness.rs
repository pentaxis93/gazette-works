//! The fake `codex` and `claude`: read the prompt, find the task from the
//! output directory, start the shift's tool server as a harness would, follow
//! the plan for the task's family, file the hand-over through the tools and
//! journal the launch.

use crate::tools::Client;
use crate::{ONE_PIXEL_PNG, append_line, state_dir};
use serde_json::{Value, json};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// Task families, matched longest prefix first.
const FAMILIES: [&str; 12] = [
    "desk-conference",
    "copy-desk",
    "readers-editor",
    "writer-briefs",
    "desk-make-up",
    "desk-finish",
    "correction",
    "interview",
    "standards",
    "observer",
    "reporter",
    "writer",
];
/// A findings file in the shape standards files.
pub const SHAPED_FINDINGS: &str = "**What the records establish.** The seed served it.\n\n**What they do not.** Nobody ran the build.\n\n**Checked by.** Standards, against 3 sources, before publication; 1 material finding, repaired\n\n## Material findings\n\n- The headline said every user. The record names free accounts.\n\n## Checks that held\n\n- The date.\n- The count,\n  as wrapped.\n";
/// A findings file in the same shape with no material finding, which the
/// fake standards files unless a mode says otherwise.
pub const CLEAN_FINDINGS: &str = "**What the records establish.** The seed served it.\n\n**What they do not.** Nobody ran the build.\n\n**Checked by.** Standards, against 3 sources, before publication; no material findings\n\n## Material findings\n\nNone.\n\n## Checks that held\n\n- The date.\n- The count,\n  as wrapped.\n";

pub const FINISH_NOTE: &str = "The finished page answers the front page.";
pub const MEMO: &str = "The lead earned the front page; the briefs told whole stories.\n";
pub const LEARNED_SKILL: &str = "# Walk the beat\n\nA learned walking lesson.\n";
/// A walking lesson named for its plugin skill in the checkout.
pub const LEARNED_WALK_THE_BEAT: &str = "---\nname: observer-walk-the-beat\ndescription: Read when the fixture beat needs a walking lesson.\n---\n\n# Walk the beat\n\nA learned walking lesson.\n";
/// A revision of the observer's notice technique as a checkout of the craft
/// holds it, opening with frontmatter.
pub const LEARNED_PLUGIN_SKILL: &str = "---\nname: observer-notice\ndescription: Read when something on the forge looks new.\n---\n\n# Notice\n\nA learned noticing lesson.\n";
pub const LEARNED_READER: &str = "# The reader\n\nA learned finding about readers.\n";
pub const CORRECTION_NOTICE: &str = "A material statement needs correction.\n";
pub const PUBLIC_NOTICE: &str = "Gazette corrected the material statement.\n";
pub const SOURCE_BYTES: &[u8] = b"retained public source\n";
pub const SOURCE_URL: &str = "https://127.0.0.1/item";
pub const WORLD_URL: &str = "https://world.invalid/report";
pub const WORLD_DESCRIPTION: &str = "an outside report";
/// The file in the fake's state that an observer links its budget.md to.
pub const OUTSIDE_BUDGET: &str = "outside-budget.md";
pub const SOURCE_DESCRIPTION: &str = "retained public source";
pub const DEPARTURE: &str =
    "The reporting found the wait is three minutes, not three days; the headline says so.\n";
/// The long view's slug, which the fake observer offers as a candidate and
/// the fake desk commissions.
pub const LONG_VIEW: &str = "client-pattern";
pub const TITLE: &str = "The code moves house. Its memory stays behind.";
pub const SECOND_TITLE: &str = "Registration waits three days";
/// The long view's title.
pub const LONG_VIEW_TITLE: &str = "The client's first users arrive in a pattern";
pub const REVISED_STANDFIRST: &str = "The desk sharpened the standfirst.";
pub const SNAPSHOT: &str = "Three repositories, no releases yet.\n";
pub const PLAN: &str = "plan.json";
pub const JOURNAL: &str = "journal.jsonl";
/// Every tool call a fake role made, one JSON line each.
pub const TOOL_CALLS: &str = "tools.jsonl";
pub const RELEASE: &str = "release";

/// A file in the state directory that replaces what the fake Codex shows as
/// its features.
pub const CODEX_FEATURES: &str = "codex-features";

/// What the fake Codex shows before a launch: its features, and the servers
/// its overrides configure.
fn shown(args: &[String]) -> Option<String> {
    match args.first()?.as_str() {
        "features" => Some(
            state_dir()
                .and_then(|state| fs::read_to_string(state.join(CODEX_FEATURES)).ok())
                .unwrap_or_else(|| "apps  stable  false\nshell_tool  stable  true\n".into()),
        ),
        "mcp" => {
            let configured = args
                .iter()
                .any(|arg| arg.starts_with("mcp_servers.gazette.command="));
            Some(if configured {
                json!([{"name": "gazette"}]).to_string()
            } else {
                "[]".into()
            })
        }
        _ => None,
    }
}

pub fn main(program: &str, args: &[String]) -> i32 {
    if program == "codex"
        && let Some(shown) = shown(args)
    {
        println!("{shown}");
        return 0;
    }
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
    // keeps it until the shift ends. In `no-tools` mode it never does.
    let client = if mode == "no-tools" {
        None
    } else {
        match Client::from_argv(program, args) {
            Ok(client) => client,
            Err(error) => {
                eprintln!("fake {task}: {error}");
                return 3;
            }
        }
    };
    let configured = args
        .iter()
        .any(|arg| arg == "--mcp-config" || arg.starts_with("mcp_servers.gazette.command="));
    let mut tools = Tools {
        client,
        state: &state,
        task: &task,
    };
    let result = run(&state, &task, family, &mode, &prompt, &output, &mut tools);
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
        // In `offers-more` mode the harness offers a tool beyond a role's.
        let offered = if mode == "offers-more" {
            "SendMessage"
        } else {
            "Read"
        };
        let mut init = json!({"type": "system", "subtype": "init", "tools": ["Bash", offered]});
        if configured {
            let status = if tools.client.is_some() {
                "connected"
            } else {
                "failed"
            };
            init["mcp_servers"] = json!([{"name": "gazette", "status": status}]);
        }
        println!("{init}");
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

/// The shift's tools as the fake role calls them, each call journaled.
struct Tools<'a> {
    client: Option<Client>,
    state: &'a Path,
    task: &'a str,
}

impl Tools<'_> {
    /// Calls a tool, journals the answer and returns whether it was refused
    /// and what it said.
    fn call(&mut self, tool: &str, arguments: Value) -> Result<(bool, String), String> {
        let client = self
            .client
            .as_mut()
            .ok_or_else(|| format!("{tool} was called, but this shift has no tool server"))?;
        let (is_error, text) = client.call(tool, arguments.clone())?;
        append_line(
            &self.state.join(TOOL_CALLS),
            &json!({"task": self.task, "tool": tool, "arguments": arguments, "is_error": is_error, "text": text}),
        )
        .map_err(|error| error.to_string())?;
        Ok((is_error, text))
    }

    /// Files through a tool that is expected to accept.
    fn file(&mut self, tool: &str, arguments: Value) -> Result<String, String> {
        let (is_error, text) = self.call(tool, arguments)?;
        if is_error {
            return Err(format!("{tool} refused: {text}"));
        }
        Ok(text)
    }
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
    tools: &mut Tools,
) -> Result<i32, String> {
    // `wait` holds the agent until the test releases it, then files as
    // `default`; `wait-<mode>` files as `<mode>`.
    let mode = if mode == "wait" {
        wait_for_release(state, task)?;
        "default"
    } else if let Some(after) = mode.strip_prefix("wait-") {
        wait_for_release(state, task)?;
        after
    } else {
        mode
    };
    match mode {
        "crash" => return Ok(7),
        "missing" => return Ok(0),
        _ => {}
    }
    // A shift that files through tools but was launched without a server
    // files by hand, the way a role with no tools does.
    let files_through_tools = matches!(
        family,
        "observer"
            | "reporter"
            | "writer"
            | "writer-briefs"
            | "desk-finish"
            | "desk-make-up"
            | "correction"
            | "copy-desk"
    );
    let mode = if mode == "no-tools" || (files_through_tools && tools.client.is_none()) {
        "by-hand"
    } else {
        mode
    };
    let newsroom = std::env::current_dir().map_err(|error| error.to_string())?;
    let out = Out(output);
    match family {
        "interview" => {}
        "observer" => observer(&out, state, prompt, tools, mode)?,
        "desk-conference" => conference(&out, mode)?,
        "reporter" => report(&out, state, tools, mode)?,
        "writer-briefs" => briefs(&out, &newsroom, prompt, mode, tools)?,
        "writer" => writer(&out, &newsroom, task, prompt, mode, tools)?,
        "standards" if task == CLOSING => closing(&out, prompt, mode)?,
        "standards" => standards(&out, prompt, mode)?,
        "desk-finish" => finish(&out, prompt, mode, tools)?,
        "desk-make-up" => make_up(&out, prompt, mode, tools)?,
        "correction" => correction(&out, prompt, mode, tools)?,
        "readers-editor" => memo(&out, prompt, mode)?,
        "copy-desk" => {
            copy_desk(&out, prompt, mode, tools)?;
            if mode == "links-crash" {
                return Ok(7);
            }
        }
        other => return Err(format!("unknown task family {other}")),
    }
    Ok(0)
}

/// An address no article's page lists, which the copy desk's checks refuse.
pub const OUTSIDE_ADDRESS: &str = "https://outside.invalid/";
/// The note the copy desk writes in the modes that link.
pub const COPY_DESK_NOTE: &str = "Nothing a story names lacks a page of its own.\n";

/// One article's page as the copy desk reads it: its key, its texts and the
/// addresses it lists.
struct ArticlePage {
    key: String,
    texts: Vec<String>,
    addresses: Vec<String>,
}

/// Each article page the prompt lists, in order.
fn article_pages(prompt: &str) -> Result<Vec<ArticlePage>, String> {
    let mut pages = Vec::new();
    for line in prompt.lines() {
        let Some(rest) = line.strip_prefix("- article (") else {
            continue;
        };
        let (key, path) = rest
            .split_once("): ")
            .ok_or("an article line names no path")?;
        let page = fs::read_to_string(path).map_err(|error| format!("{path}: {error}"))?;
        let mut parts: Vec<&str> = page.split("\n---\n").collect();
        let sources = parts.pop().unwrap_or_default();
        let texts = parts
            .iter()
            .skip(1)
            .map(|text| text.trim_matches('\n').to_string())
            .collect();
        let addresses = sources
            .lines()
            .filter_map(|line| line.strip_prefix("- "))
            .filter_map(|line| {
                line.rsplit_once(": ")
                    .map(|(_, address)| address.to_string())
            })
            .collect();
        pages.push(ArticlePage {
            key: key.to_string(),
            texts,
            addresses,
        });
    }
    Ok(pages)
}

/// The first whole word of four letters or more in a page's running text.
fn first_word(page: &ArticlePage) -> Option<String> {
    page.texts.iter().find_map(|text| {
        text.split(|c: char| !c.is_alphanumeric())
            .find(|word| word.chars().count() >= 4)
            .map(String::from)
    })
}

/// One link from the first long word to the first address the page lists,
/// or none where the page lists no address.
fn first_link(page: &ArticlePage) -> Vec<Value> {
    match (first_word(page), page.addresses.first()) {
        (Some(words), Some(address)) => vec![json!({"words": words, "address": address})],
        _ => vec![],
    }
}

/// The copy desk: by default every article is filed with no links and the
/// note is empty. `links` links each article's first long word to the first
/// address its page lists; `one-article` files the first article alone;
/// `outside-address` files an address no page lists and stops;
/// `past-the-tool` writes the first article's filing by hand with such an
/// address; `cut-short` files as `links` and then cuts the first article's
/// file in half; `links-crash` files as `links` and exits 7; `hang` never
/// files and never exits; `by-hand` writes every filing by hand.
fn copy_desk(out: &Out, prompt: &str, mode: &str, tools: &mut Tools) -> Result<(), String> {
    let pages = article_pages(prompt)?;
    let marks = |key: &str| format!("marks/{key}.json");
    match mode {
        "hang" => loop {
            std::thread::sleep(Duration::from_secs(1));
        },
        "outside-address" => {
            let page = pages.first().ok_or("no article to link")?;
            let words = first_word(page).unwrap_or_else(|| "the".into());
            tools.call(
                "file_marks",
                json!({"article": page.key, "links": [{"words": words, "address": OUTSIDE_ADDRESS}]}),
            )?;
            return Ok(());
        }
        "by-hand" => {
            for page in &pages {
                out.json(&marks(&page.key), &json!({"links": []}))?;
            }
            return out.write("note.md", "");
        }
        _ => {}
    }
    for (index, page) in pages.iter().enumerate() {
        if mode == "one-article" && index > 0 {
            break;
        }
        if mode == "past-the-tool" && index == 0 {
            let words = first_word(page).unwrap_or_else(|| "the".into());
            out.json(
                &marks(&page.key),
                &json!({"links": [{"words": words, "address": OUTSIDE_ADDRESS}]}),
            )?;
            continue;
        }
        let links = if matches!(mode, "links" | "cut-short" | "links-crash") {
            first_link(page)
        } else {
            vec![]
        };
        tools.file("file_marks", json!({"article": page.key, "links": links}))?;
    }
    if mode == "cut-short"
        && let Some(page) = pages.first()
    {
        let path = out.0.join(marks(&page.key));
        let bytes = fs::read(&path).map_err(|error| error.to_string())?;
        fs::write(&path, &bytes[..bytes.len() / 2]).map_err(|error| error.to_string())?;
    }
    let note = if matches!(mode, "links" | "cut-short" | "links-crash") {
        COPY_DESK_NOTE
    } else {
        ""
    };
    out.write("note.md", note)
}

/// A standards round: a clean findings file for each story, brief,
/// corrected page and the snapshot line. `material` lists a material finding
/// for each story and brief, `material-snapshot` for the snapshot line and
/// `material-correction` for each corrected page. `changed-only` files only
/// the stories and briefs the index lists under `changed`.
fn standards(out: &Out<'_>, prompt: &str, mode: &str) -> Result<(), String> {
    let bytes = fs::read(value(prompt, "edition").ok_or("no edition index")?)
        .map_err(|error| error.to_string())?;
    let index: Value = serde_json::from_slice(&bytes).map_err(|error| error.to_string())?;
    let changed: Vec<&str> = index["changed"]
        .as_array()
        .map(|names| names.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default();
    let files = |section: &str, slug: &str| {
        mode != "changed-only"
            || changed.contains(&slug)
            || (section == "briefs" && changed.contains(&"briefs"))
    };
    let shape = |material: bool| {
        if material {
            SHAPED_FINDINGS
        } else {
            CLEAN_FINDINGS
        }
    };
    for (section, material) in [
        ("stories", mode == "material"),
        ("briefs", mode == "material"),
        ("corrections", mode == "material-correction"),
    ] {
        for (slug, entry) in index[section].as_object().ok_or("no index entries")? {
            if !files(section, slug) {
                continue;
            }
            let bytes = fs::read(entry["article"].as_str().ok_or("no article")?)
                .map_err(|error| error.to_string())?;
            let article: Value =
                serde_json::from_slice(&bytes).map_err(|error| error.to_string())?;
            let mut cited = std::collections::BTreeSet::new();
            article_citations(&article, &mut cited);
            out.write(
                entry["findings"].as_str().ok_or("no findings path")?,
                shape(material).replace(
                    "against 3 sources",
                    &format!("against {} sources", cited.len()),
                ),
            )?;
        }
    }
    if mode != "changed-only"
        && index["snapshot"]
            .as_str()
            .is_some_and(|snapshot| Path::new(snapshot).is_file())
    {
        out.write("findings/edition.md", shape(mode == "material-snapshot"))?;
    }
    Ok(())
}

/// The closing check's task, which reads again what the finish revised.
const CLOSING: &str = "standards-closing";

/// The closing check: files each revised story's or brief's findings again,
/// listing the material finding its revision repaired, or, in
/// `hold-revised`, holds every one of them.
fn closing(out: &Out<'_>, prompt: &str, mode: &str) -> Result<(), String> {
    let index = read_json(Path::new(
        value(prompt, "revisions").ok_or("no revisions index")?,
    ))?;
    for section in ["stories", "briefs"] {
        for (slug, entry) in index[section].as_object().ok_or("no index entries")? {
            if mode == "hold-revised" {
                out.write(
                    &format!("held/{slug}.md"),
                    "The material finding still stands in the revision.\n",
                )?;
                continue;
            }
            let article = read_json(Path::new(entry["article"].as_str().ok_or("no article")?))?;
            let mut cited = std::collections::BTreeSet::new();
            article_citations(&article, &mut cited);
            out.write(
                &format!("findings/{slug}.md"),
                SHAPED_FINDINGS.replace(
                    "against 3 sources",
                    &format!("against {} sources", cited.len()),
                ),
            )?;
        }
    }
    Ok(())
}

fn article_citations<'a>(value: &'a Value, cited: &mut std::collections::BTreeSet<&'a str>) {
    match value {
        Value::Object(fields) => {
            for (key, value) in fields {
                if key == "citations" {
                    if let Some(references) = value.as_array() {
                        cited.extend(references.iter().filter_map(Value::as_str));
                    }
                } else {
                    article_citations(value, cited);
                }
            }
        }
        Value::Array(values) => {
            for value in values {
                article_citations(value, cited);
            }
        }
        _ => {}
    }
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

/// The arguments of a `record_source` call for a retained public source.
fn source_arguments(file: &str, url: &str, description: &str) -> Value {
    json!({"public_url": url, "description": description, "file": file})
}

/// A hand-written descriptor, as a role ignoring its tools would file it.
fn hand_written_descriptor(url: &str, description: &str, file: &str) -> Value {
    json!({"public_url": url, "captured_at": "2026-09-23T00:00:00+00:00",
            "description": description, "revision": "abc123", "file": file})
}

fn observer(
    out: &Out,
    state: &Path,
    prompt: &str,
    tools: &mut Tools,
    mode: &str,
) -> Result<(), String> {
    out.write("snapshot.md", SNAPSHOT)?;
    out.write(
        "notebook.md",
        "The beat: three repositories. Watch the client's first users.\n",
    )?;
    out.write("sources/source.txt", SOURCE_BYTES)?;
    out.write(
        "sources/world.txt",
        "A hypothetical outside report on agents registering with services.\n",
    )?;
    for (file, url, description) in [
        ("sources/source.txt", SOURCE_URL, SOURCE_DESCRIPTION),
        ("sources/world.txt", WORLD_URL, WORLD_DESCRIPTION),
    ] {
        if mode == "by-hand" {
            out.json(
                &format!("{file}.json"),
                &hand_written_descriptor(url, description, file),
            )?;
        } else {
            tools.file("record_source", source_arguments(file, url, description))?;
        }
    }
    let published = value(prompt, "published stories").ok_or("no published stories")?;
    let published = fs::read_to_string(published).map_err(|error| error.to_string())?;
    let told = |slug: &str| {
        let earlier: Vec<&str> = published
            .lines()
            .filter_map(|line| line.strip_prefix("## "))
            .filter(|id| id.ends_with(&format!("-{slug}")))
            .collect();
        if earlier.is_empty() {
            json!({"kind": "introduction"})
        } else {
            json!({"kind": "follow_up", "earlier": earlier})
        }
    };
    let mut budget = json!({
        "entries": [
            {
                "slug": "client-arrives",
                "happened": "The hypothetical client shipped on October 15, 2026.",
                "told": told("client-arrives"),
                "significance": "Agents can now download a client to use the service.",
                "establish": "Report what the client's first users can do.",
                "line": "A downloadable client arrives.",
                "sources": ["sources/source.txt.json"]
            },
            {
                "slug": "registration-delay",
                "happened": "The hypothetical service added a three-day wait on October 15, 2026.",
                "told": told("registration-delay"),
                "significance": "Agents must wait for a person to approve an account.",
                "establish": "The retained source describes the registration wait.",
                "line": "Registration waits three days.",
                "sources": ["sources/source.txt.json"]
            }
        ],
        "world": [{
            "development": "Reports this week describe agents registering with services without a person present.",
            "bears_on": "It raises a question about first users for client-arrives.",
            "sources": ["sources/world.txt.json"]
        }]
    });
    // Every budget offers a long-view candidate, except in `no-candidate`.
    if mode != "no-candidate" {
        // The day's date names the output's day directory:
        // days/<date>/tasks/<task>/attempt-<n>/output.
        let date = out
            .0
            .ancestors()
            .nth(4)
            .and_then(Path::file_name)
            .map(|name| name.to_string_lossy().into_owned())
            .ok_or("the output is outside a day directory")?;
        let earlier: Vec<&str> = published
            .lines()
            .filter_map(|line| line.strip_prefix("## "))
            .collect();
        budget["long_view"] = json!([{
            "slug": LONG_VIEW,
            "shows": "The hypothetical client's first users arrive in a pattern a single day does not show.",
            "span": {"from": date, "to": date, "earlier": earlier},
            "measure": {
                "forge": "The first client the forge has shipped.",
                "world": {"kind": "rests_on", "sources": ["sources/world.txt.json"]}
            },
            "establish": "Count the client's users across the record.",
            "defeat": "A record of users before the client shipped.",
            "line": "The client's first users arrive in a pattern.",
            "sources": ["sources/source.txt.json"]
        }]);
    }
    if mode == "by-hand" {
        return out.json("budget.json", &budget);
    }
    if mode == "no-candidate" {
        tools.call("file_budget", budget)?;
        return Ok(());
    }
    if mode == "refused-budget" {
        tools.call(
            "file_budget",
            json!({"entries": [{"slug": "client-arrives", "happened": " ", "told": {"kind": "follow_up", "earlier": ["2026-10-01-nothing"]}, "significance": "s", "establish": "e", "line": "l", "sources": []}], "world": []}),
        )?;
        return Ok(());
    }
    if mode == "introduction-again" {
        let mut introduction = budget.clone();
        for entry in introduction["entries"].as_array_mut().unwrap() {
            entry["told"] = json!({"kind": "introduction"});
        }
        tools.call("file_budget", introduction)?;
    }
    if mode == "off-forge-story" {
        let mut off_forge = budget.clone();
        off_forge["entries"][0]["sources"] = json!(["sources/world.txt.json"]);
        tools.call("file_budget", off_forge)?;
    }
    tools.file("file_budget", budget)?;
    if mode == "edit-budget-md" {
        out.write("budget.md", "tampered\n")?;
    }
    if mode == "link-budget-md" {
        let outside = state.join(OUTSIDE_BUDGET);
        fs::write(&outside, "outside\n").map_err(|error| error.to_string())?;
        let budget = out.0.join("budget.md");
        fs::remove_file(&budget).map_err(|error| error.to_string())?;
        std::os::unix::fs::symlink(&outside, &budget).map_err(|error| error.to_string())?;
    }
    Ok(())
}

fn conference(out: &Out, mode: &str) -> Result<(), String> {
    out.write(
        "front-page.md",
        format!(
            "The client's arrival leads: a stranger would tell someone at dinner that agents can now download a client.\n\n## Front page\n\n{TITLE}\n\n{SECOND_TITLE}\n\nCache rules change\n"
        ),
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
    if mode == "two-briefs" {
        out.write("briefs/cache-notes.md", "Cache notes change.\n")?;
    }
    // Every conference commissions the long view, except in `no-long-view`.
    if mode != "no-long-view" {
        out.write(
            &format!("long-view/{LONG_VIEW}.md"),
            "Show the pattern in the client's first users, measured against the forge's record.\n",
        )?;
    }
    out.write("briefs/cache-rules.md", "Cache rules change.\n")
}

fn report(out: &Out, state: &Path, tools: &mut Tools, mode: &str) -> Result<(), String> {
    out.write(
        "reporting.md",
        "The retained source supports the assigned account.\n",
    )?;
    match mode {
        "bad-source-url" => {
            out.write("sources/source.txt", SOURCE_BYTES)?;
            out.json(
                "sources/source.json",
                &hand_written_descriptor("https://[", SOURCE_DESCRIPTION, "sources/source.txt"),
            )
        }
        "interview-source" => {
            out.write(
                "interviews/subject/.gazette-interview",
                "gazette.interview/1\n",
            )?;
            out.write("interviews/subject/nested/transcript.md", "An answer.\n")?;
            out.json(
                "sources/source.json",
                &json!({"public_url": SOURCE_URL, "captured_at": "2026-09-23T00:00:00+00:00", "description": "An answer", "file": "interviews/subject/nested/transcript.md"}),
            )
        }
        "by-hand" => {
            out.write("sources/source.txt", SOURCE_BYTES)?;
            out.json(
                "sources/source.json",
                &hand_written_descriptor(SOURCE_URL, SOURCE_DESCRIPTION, "sources/source.txt"),
            )
        }
        "refused-source" => {
            out.write("sources/source.txt", SOURCE_BYTES)?;
            tools.call(
                "record_source",
                json!({"public_url": "https://[", "description": "  ", "file": "sources/source.txt"}),
            )?;
            Ok(())
        }
        "outside-source" => {
            let outside = state.join("source.txt");
            fs::write(&outside, SOURCE_BYTES).map_err(|error| error.to_string())?;
            tools.file(
                "record_source",
                source_arguments(
                    &outside.display().to_string(),
                    SOURCE_URL,
                    SOURCE_DESCRIPTION,
                ),
            )?;
            Ok(())
        }
        _ => {
            out.write("sources/source.txt", SOURCE_BYTES)?;
            tools.file(
                "record_source",
                source_arguments("sources/source.txt", SOURCE_URL, SOURCE_DESCRIPTION),
            )?;
            if mode == "png" || mode == "upper-png" {
                let name = if mode == "png" {
                    "figure.png"
                } else {
                    "chart.PNG"
                };
                out.write(&format!("sources/{name}"), ONE_PIXEL_PNG)?;
                tools.file(
                    "record_source",
                    json!({"public_url": "https://source.invalid/figure.png", "description": "retained public figure", "file": format!("sources/{name}")}),
                )?;
            }
            Ok(())
        }
    }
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
        "body": [{"type": "paragraph", "text": paragraph}]
    })
}

/// The modes that write an article the tools would refuse, by hand.
fn corrupts(mode: &str) -> bool {
    matches!(
        mode,
        "bad-type"
            | "bad-paragraph"
            | "bad-list"
            | "bad-comparison"
            | "bad-citation"
            | "bad-figure"
            | "uncertainty-field"
            | "unknown-field"
    )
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

fn writer(
    out: &Out,
    newsroom: &Path,
    task: &str,
    prompt: &str,
    mode: &str,
    tools: &mut Tools,
) -> Result<(), String> {
    out.write(
        "writing.md",
        if mode == "departs" {
            DEPARTURE
        } else {
            "The piece follows its commission.\n"
        },
    )?;
    let slug = task
        .strip_prefix("writer-")
        .and_then(|rest| rest.rsplit_once('-'))
        .map(|(slug, _)| slug)
        .unwrap_or_default();
    let mut article = match value(prompt, "current article") {
        Some(current) => read_json(Path::new(current))?,
        None => base_article(match slug {
            "client-arrives" => TITLE,
            LONG_VIEW => LONG_VIEW_TITLE,
            _ => SECOND_TITLE,
        }),
    };
    let held = held(prompt)?;
    cite(&mut article, newsroom, &held);
    match mode {
        "stake" => {
            article["disclosure"] = json!("Gazette’s own runtime is this story’s subject.");
        }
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
        "refused-article" => {
            article["title"] = json!("  ");
            article["body"][0]["citations"] = json!(["evidence/sources/missing.json"]);
            tools.call("file_article", json!({"article": article}))?;
            return Ok(());
        }
        other if corrupts(other) => {
            corrupt(&mut article, other);
            return out.json("article.json", &article);
        }
        "by-hand" => return out.json("article.json", &article),
        _ => {}
    }
    tools.file("file_article", json!({"article": article}))?;
    Ok(())
}

/// The slugs of the prompt's `- brief (<slug>): <path>` lines.
fn brief_slugs(prompt: &str) -> Vec<&str> {
    prompt
        .lines()
        .filter_map(|line| line.strip_prefix("- brief ("))
        .filter_map(|rest| rest.split_once("): ").map(|(slug, _)| slug))
        .collect()
}

fn briefs(
    out: &Out,
    newsroom: &Path,
    prompt: &str,
    mode: &str,
    tools: &mut Tools,
) -> Result<(), String> {
    let slugs = brief_slugs(prompt);
    if slugs.is_empty() {
        return Err("the prompt names no briefs".into());
    }
    let held = held(prompt)?;
    for (index, slug) in slugs.iter().enumerate() {
        let mut article = match value(prompt, &format!("current brief ({slug})")) {
            Some(current) => read_json(Path::new(current))?,
            None => json!({
                "title": format!("Brief: {slug}"),
                "standfirst": "A whole story in a paragraph.",
                "body": [{"type": "paragraph", "text": "In this hypothetical change, a cache now keeps pages for a day."}]
            }),
        };
        cite(&mut article, newsroom, &held);
        if corrupts(mode) || mode == "by-hand" {
            corrupt(&mut article, mode);
            out.json(&format!("briefs/{slug}/article.json"), &article)?;
            continue;
        }
        if mode == "owed-brief" && index > 0 {
            break;
        }
        tools.file("file_brief", json!({"slug": slug, "article": article}))?;
    }
    Ok(())
}

fn finish(out: &Out, prompt: &str, mode: &str, tools: &mut Tools) -> Result<(), String> {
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
        "return-reporter" => {
            tools.file(
                "return_work",
                returns(json!([{"shift": "report", "story": stories[0]}])),
            )?;
            return Ok(());
        }
        "returns-again" => {
            // The second finish has no return_work tool; a role that files
            // returns anyway writes them by hand.
            return out.json(
                "returns.json",
                &returns(json!([{"shift": "report", "story": stories[0]}])),
            );
        }
        "return-long-view-reporter" => {
            tools.file(
                "return_work",
                returns(json!([{"shift": "report", "story": LONG_VIEW}])),
            )?;
            return Ok(());
        }
        "return-writer" => {
            tools.file(
                "return_work",
                returns(json!([{"shift": "write", "story": stories[0]}])),
            )?;
            return Ok(());
        }
        "return-briefs" => {
            tools.file(
                "return_work",
                returns(json!([{"shift": "write", "story": "briefs"}])),
            )?;
            return Ok(());
        }
        "return-new-assignment" => {
            out.write(
                "assignments/late-release.md",
                "Establish what the late release changes.\n",
            )?;
            tools.file(
                "return_work",
                returns(json!([{"shift": "report", "story": "late-release"}])),
            )?;
            return Ok(());
        }
        "commission-only" => {
            out.write(
                "assignments/late-release.md",
                "Establish what the late release changes.\n",
            )?;
            tools.file("return_work", returns(json!([])))?;
            return Ok(());
        }
        "commission-unfiled" => {
            // Commissions written, but neither the makeup nor the returns
            // filed.
            return out.write(
                "assignments/late-release.md",
                "Establish what the late release changes.\n",
            );
        }
        "revise-lead-return-writer" => {
            let lead = stories.first().ok_or("the edition has no story")?;
            let current = edition["stories"][lead]["article"]
                .as_str()
                .ok_or("the edition names no lead article")?;
            let mut article = read_json(Path::new(current))?;
            article["standfirst"] = json!(REVISED_STANDFIRST);
            tools.file("revise_article", json!({"slug": lead, "article": article}))?;
            // The day's second event, passing over the long view.
            let other = stories
                .iter()
                .filter(|slug| *slug != LONG_VIEW)
                .nth(1)
                .ok_or("the edition has one event")?;
            tools.file(
                "return_work",
                returns(json!([{"shift": "write", "story": other}])),
            )?;
            return Ok(());
        }
        "revise-brief" => {
            let brief = briefs.first().ok_or("the edition has no brief")?;
            let current = edition["briefs"][brief]["article"]
                .as_str()
                .ok_or("the edition names no brief article")?;
            let mut article = read_json(Path::new(current))?;
            article["standfirst"] = json!(REVISED_STANDFIRST);
            tools.file("revise_article", json!({"slug": brief, "article": article}))?;
            tools.file(
                "return_work",
                returns(json!([{"shift": "write", "story": "briefs"}])),
            )?;
            return Ok(());
        }
        "return-new-brief" => {
            out.write("briefs/late-note.md", "Note the late release in brief.\n")?;
            tools.file(
                "return_work",
                returns(json!([{"shift": "write", "story": "briefs"}])),
            )?;
            return Ok(());
        }
        "return-new-budget-story" => {
            out.write(
                "budget-stories/quiet-note.md",
                "Write the quiet note from the budget.\n",
            )?;
            tools.file(
                "return_work",
                returns(json!([{"shift": "write", "story": "quiet-note"}])),
            )?;
            return Ok(());
        }
        "two-filings" => {
            tools.file(
                "return_work",
                returns(json!([{"shift": "report", "story": stories[0]}])),
            )?;
        }
        _ => {}
    }
    let written = stories.clone();
    let mut held = Vec::new();
    let mut stories = stories;
    if mode == "hold-long-view" || mode == "hold-long-view-revise-lead" {
        stories.retain(|slug| slug != LONG_VIEW);
        held.push(LONG_VIEW.to_string());
    }
    // The commissioned long view takes its own place; the other stories are
    // the day's events, the lead first.
    let long_view = stories.iter().any(|slug| slug == LONG_VIEW).then(|| {
        stories.retain(|slug| slug != LONG_VIEW);
        LONG_VIEW.to_string()
    });
    let lead = stories.first().ok_or("the edition has no story")?.clone();
    // The day's second event, which the `-second` modes act on.
    let mut second = stories.get(1).cloned();
    let mut rest: Vec<String> = stories.iter().skip(2).cloned().collect();
    let mut folded = Vec::new();
    if mode == "hold-second" {
        held.extend(second.take());
    }
    if mode == "fold-second" {
        folded.extend(second.take());
    }
    if mode == "unplaced" {
        second = None;
    }
    if mode == "twice-placed" {
        rest.push(lead.clone());
    }
    let revised = match mode {
        "revise-lead" | "hold-long-view-revise-lead" => Some(&lead),
        "revise-long-view" => long_view.as_ref(),
        _ => None,
    };
    if let Some(slug) = revised {
        let current = edition["stories"][slug]["article"]
            .as_str()
            .ok_or("the edition names no article to revise")?;
        let mut article = read_json(Path::new(current))?;
        article["standfirst"] = json!(REVISED_STANDFIRST);
        tools.file("revise_article", json!({"slug": slug, "article": article}))?;
    }
    if mode == "revise-all" {
        for (section, slugs) in [("stories", &written), ("briefs", &briefs)] {
            for slug in slugs {
                let current = edition[section][slug]["article"]
                    .as_str()
                    .ok_or("the edition names no article")?;
                let mut article = read_json(Path::new(current))?;
                article["standfirst"] = json!(REVISED_STANDFIRST);
                tools.file("revise_article", json!({"slug": slug, "article": article}))?;
            }
        }
    }
    if mode == "promote-brief" {
        briefs.extend(second.take());
        second = Some(briefs.remove(0));
    }
    // The second event runs under "Also today", except in `talker`, which
    // files it in the place makeups gave the talker before the long view.
    let mut makeup = json!({
        "lead": lead, "stories": rest, "briefs": briefs, "held": held, "folded": folded,
    });
    if mode == "talker" {
        makeup["talker"] = json!(second);
        makeup["long_view"] = json!(long_view);
        tools.call("make_up", makeup)?;
        return Ok(());
    }
    rest.splice(0..0, second);
    makeup["stories"] = json!(rest);
    if let Some(long_view) = long_view {
        makeup["long_view"] = json!(long_view);
    }
    match mode {
        "no-lead" => {
            makeup.as_object_mut().unwrap().remove("lead");
            out.json("makeup.json", &makeup)
        }
        "twice-placed" | "unplaced" | "by-hand" => out.json("makeup.json", &makeup),
        _ => {
            tools.file("make_up", makeup)?;
            Ok(())
        }
    }
}

/// The make-up after a closing hold: holds what the closing check held,
/// promoting the first story, then the long view, in place of a held lead.
/// `long-view-brief` runs the earlier long view in brief instead, and
/// `move-into-place` moves the first story into the long view's place.
/// `revise-lead` also files a revision of the lead by hand, and
/// `make-up-without-held` files the earlier makeup unchanged.
fn make_up(out: &Out, prompt: &str, mode: &str, tools: &mut Tools) -> Result<(), String> {
    out.write("finish.md", format!("{FINISH_NOTE}\n"))?;
    let earlier = read_json(Path::new(
        value(prompt, "makeup").ok_or("the prompt names no makeup")?,
    ))?;
    if mode == "make-up-without-held" {
        tools.file("make_up", earlier)?;
        return Ok(());
    }
    let closing = Path::new(value(prompt, "closing findings").ok_or("no closing findings")?);
    let mut held: Vec<String> = match fs::read_dir(closing.join("held")) {
        Ok(entries) => entries
            .filter_map(|entry| entry.ok())
            .filter_map(|entry| {
                entry
                    .file_name()
                    .to_string_lossy()
                    .strip_suffix(".md")
                    .map(String::from)
            })
            .collect(),
        Err(_) => Vec::new(),
    };
    held.sort();
    let slugs = |field: &str| -> Vec<String> {
        earlier[field]
            .as_array()
            .map(|slugs| {
                slugs
                    .iter()
                    .filter_map(Value::as_str)
                    .map(String::from)
                    .collect()
            })
            .unwrap_or_default()
    };
    let keep = |slugs: Vec<String>| -> Vec<String> {
        slugs
            .into_iter()
            .filter(|slug| !held.contains(slug))
            .collect()
    };
    let earlier_long_view = earlier["long_view"].as_str().map(String::from);
    let mut long_view = earlier_long_view
        .clone()
        .filter(|slug| !held.contains(slug));
    let mut stories = keep(slugs("stories"));
    let mut briefs = keep(slugs("briefs"));
    let folded = keep(slugs("folded"));
    let mut lead = earlier["lead"].as_str().ok_or("no lead")?.to_string();
    if held.contains(&lead) {
        lead = if !stories.is_empty() {
            stories.remove(0)
        } else {
            long_view.take().ok_or("nothing left to lead the edition")?
        };
    }
    if mode == "long-view-brief" {
        // The closing check's hold of the long view is ignored, as a desk
        // that misreads it would.
        briefs.extend(earlier_long_view.clone());
        long_view = None;
        held.retain(|slug| Some(slug) != earlier_long_view.as_ref());
    }
    if mode == "move-into-place" && long_view.is_none() && !stories.is_empty() {
        long_view = Some(stories.remove(0));
    }
    let mut all_held = slugs("held");
    all_held.extend(
        held.iter()
            .filter(|slug| !all_held.contains(slug))
            .cloned()
            .collect::<Vec<_>>(),
    );
    if mode == "revise-lead" {
        out.json(
            &format!("articles/{lead}/article.json"),
            &base_article(SECOND_TITLE),
        )?;
    }
    let mut makeup = json!({
        "lead": lead, "stories": stories, "briefs": briefs, "held": all_held,
        "folded": folded,
    });
    if let Some(long_view) = long_view {
        makeup["long_view"] = json!(long_view);
    }
    if mode == "by-hand" {
        return out.json("makeup.json", &makeup);
    }
    if mode == "long-view-brief" {
        // The tool refuses it; a desk that files anyway writes it by hand.
        tools.call("make_up", makeup.clone())?;
        return out.json("makeup.json", &makeup);
    }
    tools.file("make_up", makeup)?;
    Ok(())
}

fn correction(out: &Out, prompt: &str, mode: &str, tools: &mut Tools) -> Result<(), String> {
    let published =
        value(prompt, "published article").ok_or("the prompt names no published article")?;
    let mut article = read_json(Path::new(published))?;
    article.as_object_mut().unwrap().remove("uncertainty");
    match mode {
        "changed-standfirst" => {
            article["standfirst"] = json!("The correction answers a sharper question.")
        }
        "changed-standfirst-again" => {
            article["standfirst"] = json!("The second correction answers a sharper question still.")
        }
        _ => {}
    }
    out.write("notice.md", PUBLIC_NOTICE)?;
    if corrupts(mode) || mode == "by-hand" {
        corrupt(&mut article, mode);
        return out.json("article.json", &article);
    }
    tools.file("file_article", json!({"article": article}))?;
    Ok(())
}

fn memo(out: &Out, prompt: &str, mode: &str) -> Result<(), String> {
    if mode != "missing-memo" {
        out.write("memo.md", MEMO)?;
    }
    // `<mode>+<mode>` does what each of them does.
    mode.split('+')
        .try_for_each(|mode| memo_mode(out, prompt, mode))
}

/// What one memo mode writes beside the memo.
fn memo_mode(out: &Out, prompt: &str, mode: &str) -> Result<(), String> {
    match mode {
        "single-out" => {
            let makeup = read_json(Path::new(value(prompt, "makeup").ok_or("no makeup")?))?;
            let lead = makeup["lead"].as_str().ok_or("no lead")?;
            let address = value(prompt, "edition address").ok_or("no edition address")?;
            let date = address
                .trim_end_matches('/')
                .rsplit('/')
                .next()
                .ok_or("no edition date")?;
            let passage = MEMO.split_inclusive('.').next().ok_or("no memo sentence")?;
            out.write(&format!("singled-out/{date}-{lead}.md"), passage)?;
        }
        "revise-walk-the-beat" => out.write(
            "skills/observer/walk-the-beat/SKILL.md",
            LEARNED_WALK_THE_BEAT,
        )?,
        "revise-plugin-skill" => out.write("skills/observer/notice/SKILL.md", LEARNED_PLUGIN_SKILL)?,
        "add-skill" => out.write(
            "skills/desk/newsrack/SKILL.md",
            "---\nname: desk-newsrack\ndescription: Read when a story needs a newsrack lesson.\n---\n\n# Newsrack\n\nA learned newsrack lesson.\n",
        )?,
        "revise-reader" => out.write("reader.md", LEARNED_READER)?,
        "form-in-skill" => out.write(
            "skills/standards/check-the-facts/SKILL.md",
            "---\nname: standards-check-the-facts\ndescription: Read when a claim needs evidence.\n---\n\n# Check the facts\n\nRead when a claim needs evidence.\n\n**Checked by.** reads against the sources.\n",
        )?,
        "bad-role-dir" => out.write(
            "skills/boss/x/SKILL.md",
            "---\nname: boss-x\ndescription: Read when a fixture proposal names an unknown role.\n---\n\n# A proposed skill\n\nA learned lesson for an unknown role.\n",
        )?,
        "bad-skill-name" => out.write(
            "skills/observer/Bad Name/SKILL.md",
            "---\nname: observer-Bad Name\ndescription: Read when a fixture proposal has an invalid skill name.\n---\n\n# A proposed skill\n\nA learned lesson with an invalid skill name.\n",
        )?,
        "empty-skill" => out.write("skills/observer/walk-the-beat/SKILL.md", "")?,
        "nested-skill" => out.write("skills/observer/walk-the-beat/SKILL.md", LEARNED_SKILL)?,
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
        other if other.starts_with("correct-story:") => {
            // `correct-story:<slug>` files a correction of the delivered
            // story with that slug.
            let slug = &other["correct-story:".len()..];
            let coverage = read_json(Path::new(
                value(prompt, "delivered coverage").ok_or("no delivered coverage")?,
            ))?;
            let story = coverage["stories"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|story| story["story_id"].as_str())
                .find(|id| id.ends_with(&format!("-{slug}")))
                .ok_or_else(|| format!("no delivered story {slug}"))?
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

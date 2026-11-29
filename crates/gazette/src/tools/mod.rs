//! The tools a shift files its hand-overs through: the argument types with
//! their schemas, the protocol the harnesses speak to call them, and the
//! server that answers one shift's calls inside its output directory.

pub mod args;
pub mod articles;
pub mod budget;
pub mod finish;
pub mod marks;
pub mod protocol;
pub mod sources;

#[cfg(test)]
pub(crate) mod test_support;

use crate::budget::Material;
use crate::error::{Context, Result};
use crate::ids::{EditionDate, Slug, StoryId};
use crate::record::Sealed;
use crate::store::Store;
use args::{
    FileArticle, FileBrief, FileBudget, FileMarks, MakeUp, RecordSource, ReturnWork, ReviseArticle,
};
use protocol::{CallResult, Handler, Tool};
use schemars::JsonSchema;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

/// The file in the invocation directory that tells the server its shift.
pub const CONTEXT: &str = "tools.json";
/// The file in the invocation directory recording every message served, each
/// answer with its method, tool, outcome and duration.
pub const LOG: &str = "tools.jsonl";
/// How a tool answer names a failure to write the log.
pub const LOG_FAILURE: &str = "cannot write the tool log";

/// Which shift the server serves; the kind decides how an article is placed
/// and rendered.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ShiftKind {
    Observe,
    Report,
    Write,
    WriteBriefs,
    Finish,
    Correct,
    CopyDesk,
}

/// Everything one shift's server needs: the tools it offers, where it writes,
/// and the day's names.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ToolContext {
    pub shift: ShiftKind,
    /// The tools this shift files through, by name.
    pub tools: Vec<String>,
    pub newsroom: PathBuf,
    /// The shift's output directory; every file the server writes is inside.
    pub output: PathBuf,
    pub base_url: String,
    /// The hosts whose addresses are Gazette's own: the seed, the site and the publication.
    pub hosts: Vec<String>,
    /// The material the shift works from, which decides whether a story needs a source on the forge.
    pub material: Material,
    pub date: EditionDate,
    /// The story an article is rendered as, for a writer or a correction.
    pub story: Option<StoryId>,
    /// For a finish, the story the long view's place belongs to: the
    /// conference's long view, or at the make-up after the closing check the
    /// story the earlier makeup placed there.
    #[serde(default)]
    pub long_view: Option<Slug>,
    pub stories: Vec<Slug>,
    pub briefs: Vec<Slug>,
    pub assignments: Vec<Slug>,
    /// For the copy desk, the sealed edition it links; absent for every
    /// other shift.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub edition: Option<Sealed>,
    /// For the copy desk, the dates of the editions Gazette has published.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub published: Vec<EditionDate>,
}

/// Every problem a tool found, one sentence each.
pub type Problems = Vec<String>;

/// A tool's answer as the harness receives it.
pub(crate) fn answer(result: std::result::Result<String, Problems>) -> CallResult {
    match result {
        Ok(text) => CallResult {
            text,
            is_error: false,
        },
        Err(problems) => CallResult {
            text: problems.join("\n"),
            is_error: true,
        },
    }
}

/// One shift's tool server.
pub struct Server {
    context: ToolContext,
    log: PathBuf,
    /// The last failure to write the log, for the next tool answer to name.
    log_failure: Option<String>,
}

impl Server {
    pub fn new(context: ToolContext, invocation: &Path) -> Server {
        Server {
            context,
            log: invocation.join(LOG),
            log_failure: None,
        }
    }

    fn describe(name: &str) -> Option<Tool> {
        let schema = match name {
            "record_source" => args::schema_for::<RecordSource>(),
            "file_budget" => args::schema_for::<FileBudget>(),
            "file_article" => args::schema_for::<FileArticle>(),
            "file_brief" => args::schema_for::<FileBrief>(),
            "revise_article" => args::schema_for::<ReviseArticle>(),
            "make_up" => args::schema_for::<MakeUp>(),
            "return_work" => args::schema_for::<ReturnWork>(),
            "file_marks" => args::schema_for::<FileMarks>(),
            _ => return None,
        };
        Some(Tool {
            name: name.to_string(),
            description: schema["description"]
                .as_str()
                .unwrap_or_default()
                .to_string(),
            input_schema: schema,
        })
    }

    /// The arguments as the tool's type, or the problem with the path to
    /// the argument it is in.
    fn parse<T: DeserializeOwned + JsonSchema>(
        name: &str,
        arguments: Value,
    ) -> std::result::Result<T, Problems> {
        serde_path_to_error::deserialize(arguments).map_err(|error| {
            let path = error.path().to_string();
            let inner = error.into_inner();
            vec![if path == "." {
                format!("{name}'s arguments are not valid: {inner}")
            } else {
                format!("{name}'s argument {path} is not valid: {inner}")
            }]
        })
    }
}

impl Handler for Server {
    fn tools(&self) -> Vec<Tool> {
        self.context
            .tools
            .iter()
            .filter_map(|name| Self::describe(name))
            .collect()
    }

    fn call(&mut self, name: &str, arguments: Value) -> CallResult {
        let context = &self.context;
        let result =
            match name {
                "record_source" => Self::parse(name, arguments)
                    .and_then(|args| sources::record_source(context, args)),
                "file_budget" => {
                    Self::parse(name, arguments).and_then(|args| budget::file_budget(context, args))
                }
                "file_article" => Self::parse(name, arguments)
                    .and_then(|args| articles::file_article(context, args)),
                "file_brief" => Self::parse(name, arguments)
                    .and_then(|args| articles::file_brief(context, args)),
                "revise_article" => Self::parse(name, arguments)
                    .and_then(|args| articles::revise_article(context, args)),
                "make_up" => {
                    Self::parse(name, arguments).and_then(|args| finish::make_up(context, args))
                }
                "return_work" => {
                    Self::parse(name, arguments).and_then(|args| finish::return_work(context, args))
                }
                "file_marks" => {
                    Self::parse(name, arguments).and_then(|args| marks::file_marks(context, args))
                }
                other => Err(vec![format!("no tool named {other} in this shift")]),
            };
        let mut answer = answer(result);
        if let Some(failure) = self.log_failure.take() {
            answer.text.push_str(&format!("\n{failure}"));
        }
        answer
    }

    /// Appends a line to the log. A failure is written to standard error and
    /// named in the next tool answer: the log is how the runtime knows the
    /// server started.
    fn log(&mut self, line: &Value) {
        let written = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.log)
            .and_then(|mut file| writeln!(file, "{line}"));
        if let Err(error) = written {
            let failure = format!("{LOG_FAILURE} {}: {error}", self.log.display());
            eprintln!("gazette tools: {failure}");
            self.log_failure = Some(failure);
        }
    }
}

/// Whether the server of this invocation ever received initialize.
pub fn started(invocation: &Path) -> bool {
    crate::tasks::read_left(&invocation.join(LOG))
        .map(|log| {
            log.lines()
                .filter_map(|line| serde_json::from_str::<Value>(line).ok())
                .any(|line| line["message"]["method"] == "initialize")
        })
        .unwrap_or(false)
}

/// Serves the shift described in the invocation directory until the harness
/// closes the connection.
pub fn run(newsroom: PathBuf, invocation: PathBuf) -> Result<u8> {
    let bytes = fs::read(invocation.join(CONTEXT))
        .context(|| format!("cannot read {}", invocation.join(CONTEXT).display()))?;
    let mut context: ToolContext = serde_json::from_slice(&bytes)
        .map_err(|error| crate::error::Error::new(format!("{CONTEXT} is not valid: {error}")))?;
    context.newsroom = newsroom;
    let mut server = Server::new(context, &invocation);
    let stdin = std::io::stdin();
    let stdout = std::io::stdout();
    protocol::serve(stdin.lock(), stdout.lock(), &mut server)
        .context(|| "the tool server's connection failed".to_string())?;
    Ok(0)
}

/// The newsroom's store, for rendering against held evidence.
pub(crate) fn store(context: &ToolContext) -> Store {
    Store::new(&context.newsroom)
}

/// Writes a hand-over file inside the output directory, creating its parents.
pub(crate) fn write_output(
    context: &ToolContext,
    relative: &str,
    bytes: &[u8],
) -> std::result::Result<(), Problems> {
    sources::replace_in(&context.output, Path::new(relative), bytes)
        .map_err(|error| vec![format!("cannot write {relative}: {error}")])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tools::test_support::context;
    use serde_json::{Value, json};
    use std::fs;
    use std::io::Cursor;

    fn drive(server: &mut Server, lines: &[Value]) -> Vec<Value> {
        let input = lines
            .iter()
            .map(|line| line.to_string())
            .collect::<Vec<_>>()
            .join("\n")
            + "\n";
        let mut output = Vec::new();
        protocol::serve(Cursor::new(input), &mut output, server).unwrap();
        String::from_utf8(output)
            .unwrap()
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect()
    }

    fn initialize() -> Value {
        json!({"jsonrpc": "2.0", "id": 0, "method": "initialize", "params": {"protocolVersion": "2025-06-18"}})
    }

    #[test]
    fn the_server_offers_exactly_the_contexts_tools() {
        let (dir, context) = context(ShiftKind::Observe);
        let invocation = context.output.parent().unwrap().to_path_buf();
        let mut server = Server::new(context, &invocation);
        let replies = drive(
            &mut server,
            &[json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list"})],
        );
        let tools = replies[0]["result"]["tools"].as_array().unwrap();
        assert_eq!(tools.len(), 2);
        assert_eq!(tools[0]["name"], "record_source");
        assert!(tools[0]["description"].as_str().unwrap().contains("source"));
        assert_eq!(tools[0]["inputSchema"]["additionalProperties"], false);
        assert_eq!(tools[1]["name"], "file_budget");
        assert!(!tools[1]["description"].as_str().unwrap().trim().is_empty());
        assert!(
            tools[1]["description"]
                .as_str()
                .unwrap()
                .contains("on the forge")
        );
        assert_eq!(
            tools[1]["inputSchema"]["properties"]
                .as_object()
                .unwrap()
                .keys()
                .map(String::as_str)
                .collect::<Vec<_>>(),
            ["entries", "long_view", "world"]
        );
        let candidate = &tools[1]["inputSchema"]["properties"]["long_view"]["items"]["properties"];
        for field in [
            "slug",
            "shows",
            "span",
            "measure",
            "establish",
            "defeat",
            "line",
            "sources",
        ] {
            assert!(
                candidate[field]["description"]
                    .as_str()
                    .is_some_and(|text| !text.trim().is_empty()),
                "{field}: {candidate}"
            );
        }
        drop(dir);
    }

    #[test]
    fn the_copy_desk_is_offered_file_marks_and_nothing_else() {
        let (dir, context) = context(ShiftKind::CopyDesk);
        let invocation = context.output.parent().unwrap().to_path_buf();
        let mut server = Server::new(context, &invocation);
        let replies = drive(
            &mut server,
            &[json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list"})],
        );
        let tools = replies[0]["result"]["tools"].as_array().unwrap();
        assert_eq!(
            tools.iter().map(|tool| &tool["name"]).collect::<Vec<_>>(),
            ["file_marks"]
        );
        let schema = &tools[0]["inputSchema"];
        assert_eq!(schema["additionalProperties"], false);
        let link = &schema["properties"]["links"]["items"];
        for field in ["words", "address", "occurrence"] {
            assert!(
                link["properties"][field]["description"]
                    .as_str()
                    .is_some_and(|text| !text.trim().is_empty()),
                "{field}: {link}"
            );
        }
        assert_eq!(link["additionalProperties"], false);
        let replies = drive(
            &mut server,
            &[
                json!({"jsonrpc": "2.0", "id": 2, "method": "tools/call", "params": {"name": "file_article", "arguments": {}}}),
            ],
        );
        assert_eq!(
            replies[0]["result"]["content"][0]["text"],
            "no tool named file_article in this shift"
        );
        drop(dir);
    }

    #[test]
    fn the_server_logs_and_reports_whether_it_started() {
        let (dir, context) = context(ShiftKind::Observe);
        let invocation = context.output.parent().unwrap().to_path_buf();
        assert!(!started(&invocation));
        let mut server = Server::new(context, &invocation);
        drive(
            &mut server,
            &[
                initialize(),
                json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list"}),
            ],
        );
        assert!(started(&invocation));
        let log = fs::read_to_string(invocation.join(LOG)).unwrap();
        assert_eq!(log.lines().count(), 4);
        drop(dir);
    }

    #[test]
    fn the_server_answers_a_budget_filing_with_its_problems() {
        let (_dir, context) = context(ShiftKind::Observe);
        crate::coverage::Coverage::default()
            .save(&store(&context))
            .unwrap();
        let invocation = context.output.parent().unwrap().to_path_buf();
        let mut server = Server::new(context, &invocation);
        let replies = drive(
            &mut server,
            &[
                json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": "file_budget", "arguments": {"entries": [], "world": []}}}),
            ],
        );
        assert_eq!(replies[0]["result"]["isError"], true);
        assert_eq!(
            replies[0]["result"]["content"][0]["text"],
            "the budget has no entries\nthe budget has no long-view candidates\nthe budget has no world items"
        );
    }

    #[test]
    fn a_log_that_cannot_be_written_is_named_in_the_answer() {
        let (dir, context) = context(ShiftKind::Observe);
        let invocation = context.output.parent().unwrap().to_path_buf();
        fs::create_dir_all(invocation.join(LOG)).unwrap();
        fs::write(context.output.join("a.txt"), b"a").unwrap();
        let mut server = Server::new(context, &invocation);
        let replies = drive(
            &mut server,
            &[
                initialize(),
                json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": "record_source", "arguments": {"public_url": "https://example.org/a", "description": "A", "file": "a.txt"}}}),
            ],
        );
        let text = replies[1]["result"]["content"][0]["text"].as_str().unwrap();
        assert!(text.starts_with("recorded A as "), "{text}");
        assert!(text.contains("cannot write the tool log"), "{text}");
        drop(dir);
    }

    #[test]
    fn a_tool_of_another_shift_is_refused_by_name() {
        let (dir, context) = context(ShiftKind::Observe);
        let invocation = context.output.parent().unwrap().to_path_buf();
        let mut server = Server::new(context, &invocation);
        let replies = drive(
            &mut server,
            &[
                json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": "make_up", "arguments": {}}}),
            ],
        );
        assert_eq!(replies[0]["result"]["isError"], true);
        assert_eq!(
            replies[0]["result"]["content"][0]["text"],
            "no tool named make_up in this shift"
        );
        drop(dir);
    }

    #[test]
    fn an_unknown_field_is_refused_by_name() {
        let (dir, context) = context(ShiftKind::Observe);
        let invocation = context.output.parent().unwrap().to_path_buf();
        fs::write(context.output.join("a.txt"), b"a").unwrap();
        let mut server = Server::new(context, &invocation);
        let replies = drive(
            &mut server,
            &[
                json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": "record_source", "arguments": {"public_url": "https://example.org/a", "description": "A", "file": "a.txt", "repository": "x"}}}),
            ],
        );
        assert_eq!(replies[0]["result"]["isError"], true);
        let text = replies[0]["result"]["content"][0]["text"].as_str().unwrap();
        assert!(text.contains("unknown field `repository`"), "{text}");
        drop(dir);
    }

    #[test]
    fn an_argument_of_the_wrong_type_is_refused_by_its_path() {
        let (dir, mut context) = context(ShiftKind::Write);
        context.story = Some("2026-10-16-client-arrives".parse().unwrap());
        let invocation = context.output.parent().unwrap().to_path_buf();
        let mut server = Server::new(context, &invocation);
        let replies = drive(
            &mut server,
            &[
                json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": "file_article", "arguments": {"article": {"title": "T", "standfirst": 3, "body": [], "disclosure": "D"}}}}),
            ],
        );
        assert_eq!(replies[0]["result"]["isError"], true);
        let text = replies[0]["result"]["content"][0]["text"].as_str().unwrap();
        assert!(text.contains("article.standfirst"), "{text}");
        drop(dir);
    }

    #[test]
    fn the_context_round_trips_through_its_file() {
        let (dir, context) = context(ShiftKind::Finish);
        let invocation = context.output.parent().unwrap();
        fs::write(
            invocation.join(CONTEXT),
            serde_json::to_vec(&context).unwrap(),
        )
        .unwrap();
        let read: ToolContext =
            serde_json::from_slice(&fs::read(invocation.join(CONTEXT)).unwrap()).unwrap();
        assert_eq!(read.hosts, ["gazette.example.org"]);
        assert_eq!(read, context);
        drop(dir);
    }
}

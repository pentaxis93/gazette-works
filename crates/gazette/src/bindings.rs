//! The harness, model and effort for each role and the interview agent,
//! compiled from `gazette/agents.toml`.

use crate::doctrine;
use crate::error::{Error, Result};
use crate::roles::Role;
use serde::{Deserialize, Serialize};
use std::ffi::{OsStr, OsString};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum Harness {
    Codex,
    Claude,
}

impl Harness {
    pub fn program(self) -> &'static str {
        match self {
            Harness::Codex => "codex",
            Harness::Claude => "claude",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Effort {
    Low,
    Medium,
    High,
    Xhigh,
}

impl Effort {
    pub fn as_str(self) -> &'static str {
        match self {
            Effort::Low => "low",
            Effort::Medium => "medium",
            Effort::High => "high",
            Effort::Xhigh => "xhigh",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Binding {
    pub harness: Harness,
    pub model: String,
    pub effort: Effort,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
pub struct Bindings {
    observer: Binding,
    desk: Binding,
    reporter: Binding,
    writer: Binding,
    standards: Binding,
    readers_editor: Binding,
    interview: Binding,
}

impl Bindings {
    pub fn parse(text: &str) -> Result<Self> {
        let bindings: Bindings =
            toml::from_str(text).map_err(|error| Error::new(error.message().to_string()))?;
        for (name, binding) in bindings.all() {
            let model = &binding.model;
            if model.is_empty()
                || model.starts_with('-')
                || model.chars().any(|c| c.is_whitespace() || c.is_control())
            {
                return Err(Error::new(format!(
                    "the {} binding's model must be one safe model name",
                    name
                )));
            }
        }
        Ok(bindings)
    }

    /// The bindings compiled into this binary.
    pub fn compiled() -> Result<Self> {
        Self::parse(doctrine::BINDINGS)
            .map_err(|error| Error::new(format!("the compiled role bindings: {error}")))
    }

    pub fn for_role(&self, role: Role) -> &Binding {
        match role {
            Role::Observer => &self.observer,
            Role::Desk => &self.desk,
            Role::Reporter => &self.reporter,
            Role::Writer => &self.writer,
            Role::Standards => &self.standards,
            Role::ReadersEditor => &self.readers_editor,
        }
    }

    pub fn interview(&self) -> &Binding {
        &self.interview
    }

    fn all(&self) -> impl Iterator<Item = (&'static str, &Binding)> {
        Role::ALL
            .into_iter()
            .map(|role| (role.name(), self.for_role(role)))
            .chain(std::iter::once(("interview", self.interview())))
    }

    /// Fails unless every bound harness is an executable on `path`.
    pub fn require_harnesses(&self, path: Option<&OsStr>) -> Result<()> {
        for (name, binding) in self.all() {
            let program = binding.harness.program();
            if find_on_path(program, path).is_none() {
                return Err(Error::new(format!(
                    "{program}, bound to the {}, is not an executable on PATH",
                    name
                )));
            }
        }
        Ok(())
    }
}

/// The file in an invocation directory that tells Claude Code about the
/// shift's tool server.
pub const CLAUDE_TOOLS_CONFIG: &str = "mcp.json";

/// How a harness starts the shift's tool server: the gazette binary serving
/// one invocation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ToolServer {
    pub command: PathBuf,
    pub args: Vec<String>,
}

impl ToolServer {
    pub fn for_invocation(gazette: &Path, newsroom: &Path, invocation: &Path) -> ToolServer {
        ToolServer {
            command: gazette.to_path_buf(),
            args: vec![
                "tools".into(),
                "--newsroom".into(),
                newsroom.display().to_string(),
                "--invocation".into(),
                invocation.display().to_string(),
            ],
        }
    }

    /// The configuration Claude Code loads from `mcp.json`.
    pub fn claude_config(&self) -> serde_json::Value {
        serde_json::json!({
            "mcpServers": {
                "gazette": {
                    "type": "stdio",
                    "command": self.command.display().to_string(),
                    "args": self.args,
                }
            }
        })
    }

    /// Codex's `-c` overrides; a JSON string or array reads as the same TOML.
    fn codex_overrides(&self) -> Vec<OsString> {
        let command =
            serde_json::to_string(&self.command.display().to_string()).expect("a path serializes");
        let args = serde_json::to_string(&self.args).expect("arguments serialize");
        vec![
            "-c".into(),
            format!("mcp_servers.gazette.command={command}").into(),
            "-c".into(),
            format!("mcp_servers.gazette.args={args}").into(),
            "-c".into(),
            "mcp_servers.gazette.required=true".into(),
        ]
    }
}

impl Binding {
    /// The harness command; the prompt arrives on standard input. With a tool
    /// server, the harness starts it for the shift and refuses to run without
    /// it where it can.
    pub fn argv(&self, invocation: &Path, tools: Option<&ToolServer>) -> Vec<OsString> {
        let mut words: Vec<OsString> = match self.harness {
            Harness::Codex => vec![
                "codex".into(),
                "exec".into(),
                "--dangerously-bypass-approvals-and-sandbox".into(),
                "--model".into(),
                self.model.clone().into(),
                "-c".into(),
                format!("model_reasoning_effort=\"{}\"", self.effort.as_str()).into(),
                "--json".into(),
                "--output-last-message".into(),
                invocation.join("last-message.txt").into_os_string(),
            ],
            Harness::Claude => vec![
                "claude".into(),
                "--print".into(),
                "--dangerously-skip-permissions".into(),
                "--model".into(),
                self.model.clone().into(),
                "--effort".into(),
                self.effort.as_str().into(),
                "--output-format".into(),
                "stream-json".into(),
                "--verbose".into(),
            ],
        };
        if let Some(server) = tools {
            match self.harness {
                Harness::Codex => words.extend(server.codex_overrides()),
                Harness::Claude => words.extend([
                    "--mcp-config".into(),
                    invocation.join(CLAUDE_TOOLS_CONFIG).into_os_string(),
                    "--strict-mcp-config".into(),
                ]),
            }
        }
        words
    }
}

/// The first executable regular file named `program` on `path`.
pub fn find_on_path(program: &str, path: Option<&OsStr>) -> Option<PathBuf> {
    std::env::split_paths(path?)
        .map(|directory| directory.join(program))
        .find(|candidate| {
            candidate
                .metadata()
                .is_ok_and(|meta| meta.is_file() && meta.permissions().mode() & 0o111 != 0)
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    const SIX: &str = r#"
[observer]
harness = "codex"
model = "gpt-6-astra"
effort = "high"
[desk]
harness = "codex"
model = "gpt-6-astra"
effort = "high"
[reporter]
harness = "codex"
model = "gpt-6-astra"
effort = "high"
[writer]
harness = "codex"
model = "gpt-6-astra"
effort = "medium"
[standards]
harness = "claude"
model = "claude-opus-5-5"
effort = "xhigh"
[readers-editor]
harness = "codex"
model = "gpt-6-astra"
effort = "low"
[interview]
harness = "codex"
model = "gpt-6-astra"
effort = "high"
"#;

    #[test]
    fn the_compiled_bindings_bind_all_six_roles() {
        let bindings = Bindings::compiled().unwrap();
        assert!(!bindings.interview().model.is_empty());
        for role in Role::ALL {
            assert!(!bindings.for_role(role).model.is_empty());
        }
    }

    #[test]
    fn the_desk_and_the_readers_editor_run_on_different_families() {
        let bindings = Bindings::compiled().unwrap();
        let desk = bindings.for_role(Role::Desk);
        let readers_editor = bindings.for_role(Role::ReadersEditor);
        assert_ne!(desk.harness, readers_editor.harness);
        let family = |model: &str| model.split('-').take(2).collect::<Vec<_>>().join("-");
        assert_ne!(family(&desk.model), family(&readers_editor.model));
    }

    #[test]
    fn each_role_binds_exactly_a_harness_a_model_and_an_effort() {
        let bindings = Bindings::parse(SIX).unwrap();
        assert_eq!(bindings.for_role(Role::Standards).harness, Harness::Claude);
        assert_eq!(bindings.for_role(Role::ReadersEditor).effort, Effort::Low);
        let refusals = [
            (SIX.replace("[writer]", "[boss]"), "boss"),
            (SIX.replace("[desk]", "[editor]"), "editor"),
            (SIX.replace("effort = \"low\"\n", ""), "effort"),
            (
                SIX.replace("effort = \"low\"", "effort = \"low\"\nextra = 1"),
                "extra",
            ),
            (
                SIX.replace("harness = \"claude\"", "harness = \"gemini\""),
                "gemini",
            ),
            (SIX.replace("\"xhigh\"", "\"max\""), "max"),
            (SIX.replace("\"claude-opus-5-5\"", "\"opus 5\""), "model"),
            (SIX.replace("\"claude-opus-5-5\"", "\"-x\""), "model"),
        ];
        for (text, named) in refusals {
            let error = Bindings::parse(&text).unwrap_err().to_string();
            assert!(error.contains(named), "{named}: {error}");
        }
    }

    #[test]
    fn an_interview_binding_is_required() {
        Bindings::parse(SIX).unwrap();
        let missing = SIX.split("[interview]").next().unwrap();
        let error = Bindings::parse(missing).unwrap_err();
        assert!(error.to_string().contains("interview"), "{error}");
    }

    #[test]
    fn the_harness_argv_follows_the_documented_shape() {
        let bindings = Bindings::parse(SIX).unwrap();
        let dir = Path::new("/n/days/2026-10-15/tasks/writer-briefs-1/attempt-1");
        let codex: Vec<_> = bindings.for_role(Role::Writer).argv(dir, None);
        assert_eq!(
            codex,
            [
                "codex",
                "exec",
                "--dangerously-bypass-approvals-and-sandbox",
                "--model",
                "gpt-6-astra",
                "-c",
                "model_reasoning_effort=\"medium\"",
                "--json",
                "--output-last-message",
                "/n/days/2026-10-15/tasks/writer-briefs-1/attempt-1/last-message.txt",
            ]
        );
        let claude: Vec<_> = bindings.for_role(Role::Standards).argv(dir, None);
        assert_eq!(
            claude,
            [
                "claude",
                "--print",
                "--dangerously-skip-permissions",
                "--model",
                "claude-opus-5-5",
                "--effort",
                "xhigh",
                "--output-format",
                "stream-json",
                "--verbose",
            ]
        );
    }

    #[test]
    fn a_shift_with_tools_starts_its_server_from_the_launch_line() {
        let bindings = Bindings::parse(SIX).unwrap();
        let dir = Path::new("/n/days/2026-10-15/tasks/writer-briefs-1/attempt-1");
        let server = ToolServer::for_invocation(
            Path::new("/opt/gaz ette's/bin/gazette"),
            Path::new("/n"),
            dir,
        );
        let codex: Vec<_> = bindings.for_role(Role::Writer).argv(dir, Some(&server));
        assert_eq!(
            &codex[codex.len() - 6..],
            [
                "-c",
                "mcp_servers.gazette.command=\"/opt/gaz ette's/bin/gazette\"",
                "-c",
                "mcp_servers.gazette.args=[\"tools\",\"--newsroom\",\"/n\",\"--invocation\",\"/n/days/2026-10-15/tasks/writer-briefs-1/attempt-1\"]",
                "-c",
                "mcp_servers.gazette.required=true",
            ]
        );
        assert_eq!(
            codex[..codex.len() - 6],
            bindings.for_role(Role::Writer).argv(dir, None)
        );
        let claude: Vec<_> = bindings.for_role(Role::Standards).argv(dir, Some(&server));
        assert_eq!(
            &claude[claude.len() - 3..],
            [
                "--mcp-config",
                "/n/days/2026-10-15/tasks/writer-briefs-1/attempt-1/mcp.json",
                "--strict-mcp-config",
            ]
        );
    }

    #[test]
    fn the_claude_config_names_the_server() {
        let server = ToolServer::for_invocation(
            Path::new("/opt/bin/gazette"),
            Path::new("/n"),
            Path::new("/n/days/2026-10-15/tasks/observer-1/attempt-1"),
        );
        let config = server.claude_config();
        let gazette = &config["mcpServers"]["gazette"];
        assert_eq!(gazette["type"], "stdio");
        assert_eq!(gazette["command"], "/opt/bin/gazette");
        assert_eq!(gazette["args"][0], "tools");
        assert_eq!(
            gazette["args"][4],
            "/n/days/2026-10-15/tasks/observer-1/attempt-1"
        );
        assert_eq!(CLAUDE_TOOLS_CONFIG, "mcp.json");
    }

    #[test]
    fn a_harness_is_found_only_as_an_executable_on_path() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("codex"), "#!/bin/sh\n").unwrap();
        std::fs::write(dir.path().join("claude"), "#!/bin/sh\n").unwrap();
        std::fs::set_permissions(
            dir.path().join("codex"),
            std::fs::Permissions::from_mode(0o755),
        )
        .unwrap();
        let path = dir.path().as_os_str();
        assert_eq!(
            find_on_path("codex", Some(path)),
            Some(dir.path().join("codex"))
        );
        assert_eq!(find_on_path("claude", Some(path)), None);
        let error = Bindings::parse(SIX)
            .unwrap()
            .require_harnesses(Some(path))
            .unwrap_err();
        assert!(error.to_string().contains("claude"), "{error}");
    }
}

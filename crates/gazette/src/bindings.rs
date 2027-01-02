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
    const ALL: [Harness; 2] = [Harness::Codex, Harness::Claude];

    pub fn program(self) -> &'static str {
        match self {
            Harness::Codex => "codex",
            Harness::Claude => "claude",
        }
    }

    /// The file holding this harness's saved login.
    fn login(self) -> Option<PathBuf> {
        let (variable, folder, file) = match self {
            Harness::Claude => ("CLAUDE_CONFIG_DIR", ".claude", ".credentials.json"),
            Harness::Codex => ("CODEX_HOME", ".codex", "auth.json"),
        };
        // An empty variable counts as unset, as the harnesses read it.
        let set = |name| std::env::var_os(name).filter(|value| !value.is_empty());
        set(variable)
            .map(PathBuf::from)
            .or_else(|| set("HOME").map(|home| Path::new(&home).join(folder)))
            .map(|directory| directory.join(file))
    }
}

/// The saved logins of every harness not in `kept`.
pub fn logins_but(kept: &[Harness]) -> Vec<PathBuf> {
    Harness::ALL
        .into_iter()
        .filter(|harness| !kept.contains(harness))
        .filter_map(Harness::login)
        .collect()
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

/// The bindings of every role but the copy desk and of the interview agent,
/// and the copy desk's, read apart: a bindings file whose copy desk
/// table is missing or refused still binds the rest, and gives the copy desk
/// no binding with the reason.
#[derive(Clone, Debug)]
pub struct Bindings {
    observer: Binding,
    desk: Binding,
    reporter: Binding,
    writer: Binding,
    standards: Binding,
    readers_editor: Binding,
    interview: Binding,
    copy_desk: std::result::Result<Binding, String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
struct File {
    observer: Binding,
    desk: Binding,
    reporter: Binding,
    writer: Binding,
    standards: Binding,
    readers_editor: Binding,
    interview: Binding,
    #[serde(default)]
    copy_desk: Option<toml::Value>,
}

/// The problem with a binding's model, if it is not one safe model name.
fn unsafe_model(name: &str, binding: &Binding) -> Option<String> {
    let model = &binding.model;
    (model.is_empty()
        || model.starts_with('-')
        || model.chars().any(|c| c.is_whitespace() || c.is_control()))
    .then(|| format!("the {name} binding's model must be one safe model name"))
}

impl Bindings {
    pub fn parse(text: &str) -> Result<Self> {
        let file: File =
            toml::from_str(text).map_err(|error| Error::new(error.message().to_string()))?;
        let copy_desk = match file.copy_desk {
            None => Err("the bindings hold no copy-desk table".to_string()),
            Some(table) => table
                .try_into::<Binding>()
                .map_err(|error| format!("the copy-desk binding: {}", error.message()))
                .and_then(|binding| match unsafe_model("copy-desk", &binding) {
                    Some(problem) => Err(problem),
                    None => Ok(binding),
                }),
        };
        let bindings = Bindings {
            observer: file.observer,
            desk: file.desk,
            reporter: file.reporter,
            writer: file.writer,
            standards: file.standards,
            readers_editor: file.readers_editor,
            interview: file.interview,
            copy_desk,
        };
        for (name, binding) in bindings.required() {
            if let Some(problem) = unsafe_model(name, binding) {
                return Err(Error::new(problem));
            }
        }
        Ok(bindings)
    }

    /// The bindings compiled into this binary.
    pub fn compiled() -> Result<Self> {
        Self::parse(doctrine::BINDINGS)
            .map_err(|error| Error::new(format!("the compiled role bindings: {error}")))
    }

    /// A role's binding. The copy desk's fails with the reason it has none.
    pub fn for_role(&self, role: Role) -> Result<&Binding> {
        Ok(match role {
            Role::Observer => &self.observer,
            Role::Desk => &self.desk,
            Role::Reporter => &self.reporter,
            Role::Writer => &self.writer,
            Role::Standards => &self.standards,
            Role::ReadersEditor => &self.readers_editor,
            Role::CopyDesk => return self.copy_desk().map_err(Error::new),
        })
    }

    /// The copy desk's binding, or why it has none.
    pub fn copy_desk(&self) -> std::result::Result<&Binding, &str> {
        self.copy_desk.as_ref().map_err(String::as_str)
    }

    pub fn interview(&self) -> &Binding {
        &self.interview
    }

    /// The saved logins a role's shift must not read: every harness's but its
    /// own, and but the interview agent's for a role handed the interview
    /// command, which starts that harness from its shell.
    pub fn hidden_logins(&self, role: Role) -> Result<Vec<PathBuf>> {
        let mut kept = vec![self.for_role(role)?.harness];
        if matches!(role, Role::Observer | Role::Reporter) {
            kept.push(self.interview.harness);
        }
        Ok(logins_but(&kept))
    }

    /// The bindings a day cannot start without: every role's but the copy
    /// desk's, and the interview agent's.
    fn required(&self) -> impl Iterator<Item = (&'static str, &Binding)> {
        [
            (Role::Observer.name(), &self.observer),
            (Role::Desk.name(), &self.desk),
            (Role::Reporter.name(), &self.reporter),
            (Role::Writer.name(), &self.writer),
            (Role::Standards.name(), &self.standards),
            (Role::ReadersEditor.name(), &self.readers_editor),
            ("interview", &self.interview),
        ]
        .into_iter()
    }

    /// Fails unless the harness of every binding a day cannot start without
    /// is an executable on `path`, and, where that harness is Claude Code, a
    /// shell it accepts is one too. The copy desk's harness is its step's to
    /// find.
    pub fn require_harnesses(&self, path: Option<&OsStr>) -> Result<()> {
        self.require_harnesses_in(path, &SHELL_DIRECTORIES)
    }

    fn require_harnesses_in(&self, path: Option<&OsStr>, directories: &[&str]) -> Result<()> {
        for (name, binding) in self.required() {
            let program = binding.harness.program();
            if find_on_path(program, path).is_none() {
                return Err(Error::new(format!(
                    "{program}, bound to the {}, is not an executable on PATH",
                    name
                )));
            }
            if binding.harness == Harness::Claude && shell_in(path, directories).is_none() {
                return Err(Error::new(format!(
                    "{program}, bound to the {name}, would give its agent no shell: neither bash nor zsh is an executable on PATH or in {}",
                    directories.join(", ")
                )));
            }
        }
        Ok(())
    }
}

/// The shells Claude Code runs its agent's commands in. Without one of them
/// it starts with no shell at all: the agent can neither clone a repository
/// nor start an interview, and reads the forge only through the web.
pub const CLAUDE_SHELLS: [&str; 2] = ["bash", "zsh"];

/// Where a shell for Claude Code is looked for after `PATH`: the system's
/// own directories, which only root writes, and NixOS's system profile,
/// since a NixOS `/bin` holds only `sh`, which Claude Code does not accept.
pub const SHELL_DIRECTORIES: [&str; 3] = ["/bin", "/usr/bin", "/run/current-system/sw/bin"];

/// The variable that names the shell Claude Code runs its agent's commands
/// in, read before any search of its own.
pub const CLAUDE_SHELL_VARIABLE: &str = "CLAUDE_CODE_SHELL";

/// The shell Gazette hands Claude Code: bash, else zsh, on `path`, else in
/// [`SHELL_DIRECTORIES`].
pub fn claude_shell(path: Option<&OsStr>) -> Option<PathBuf> {
    shell_in(path, &SHELL_DIRECTORIES)
}

fn shell_in(path: Option<&OsStr>, directories: &[&str]) -> Option<PathBuf> {
    let fallback = std::env::join_paths(directories).ok()?;
    [path, Some(fallback.as_os_str())]
        .into_iter()
        .find_map(|path| {
            CLAUDE_SHELLS
                .iter()
                .find_map(|shell| find_on_path(shell, path))
        })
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

/// The built-in tools a Claude Code role is offered: its shell, its files, the
/// web and sub-agents, and the search that loads the shift's own tools.
const CLAUDE_TOOLS: &str = "Bash,Read,Edit,Write,WebFetch,WebSearch,Agent,TaskStop,ToolSearch";

/// The Codex features that would offer a role more than its shell, its patch
/// tool, images, the web and sub-agents. Codex takes no list of tools, so each
/// is turned off by name.
const CODEX_FEATURES_OFF: [&str; 15] = [
    "apps",
    "plugins",
    "remote_plugin",
    "hooks",
    "tool_suggest",
    "skill_search",
    "skill_mcp_dependency_install",
    "goals",
    "sleep_tool",
    "image_generation",
    "browser_use",
    "browser_use_external",
    "computer_use",
    "in_app_browser",
    "workspace_dependencies",
];

/// The Codex features the works knows to be on once its own overrides are
/// made, as `codex features list` names them in the version they were read
/// from. One switched on beside these is reported with the day.
const CODEX_KNOWN_FEATURES: &str = "api_key_cyber_access_programs api_key_model_discovery auth_elicitation \
    browser_annotation_api browser_use_full_cdp_access cli_daybreak \
    code_mode_host code_mode_interrupt collaboration_modes \
    compaction_image_budget content_item_kinds daemon_auto_start \
    enable_request_compression fast_mode guardian_approval \
    guardian_reuse_parent_compaction in_app_chat in_app_dictation \
    in_app_local_automation in_app_updates in_app_voice \
    instant_interrupt item_ids mentions_v2 \
    multi_agent plugin_sharing realtime_conversation \
    resize_all_images shell_snapshot shell_tool \
    sqlite steer system_proxy_fallback \
    terminal_resize_reflow tool_call_mcp_elicitation tool_search_always_defer_mcp_tools \
    tui_app_server ultrafast_mode unbounded_connection_retries \
    unified_exec unified_exec_tty view_image \
    worktrees write_stdin_approval";

impl Binding {
    /// The harness command; the prompt arrives on standard input. With a tool
    /// server, the harness starts it for the shift and refuses to run without
    /// it where it can.
    ///
    /// A shift reads strangers' pages with nobody watching, so the command
    /// holds it to the tools the works names: the built-ins above and the
    /// shift's own server. What the signed-in account and the host's harness
    /// settings would add, connectors, plugins and skills among them, stays out.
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
                "--ignore-user-config".into(),
                "-c".into(),
                "skills.include_instructions=false".into(),
                "-c".into(),
                "skills.bundled.enabled=false".into(),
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
                "--disable-slash-commands".into(),
                "--settings".into(),
                concat!(
                    r#"{"disableClaudeAiConnectors":true,"#,
                    r#""syncClaudeAiPlugins":false,"syncClaudeAiSkills":false}"#,
                )
                .into(),
                "--setting-sources".into(),
                "".into(),
                "--strict-mcp-config".into(),
                "--tools".into(),
                CLAUDE_TOOLS.into(),
            ],
        };
        if self.harness == Harness::Codex {
            for feature in CODEX_FEATURES_OFF {
                words.extend(["-c".into(), format!("features.{feature}=false").into()]);
            }
        }
        if let Some(server) = tools {
            match self.harness {
                Harness::Codex => words.extend(server.codex_overrides()),
                Harness::Claude => words.extend([
                    "--mcp-config".into(),
                    invocation.join(CLAUDE_TOOLS_CONFIG).into_os_string(),
                ]),
            }
        }
        words
    }
}

impl Binding {
    /// The command that asks Codex to show `words` under the overrides of
    /// its launch, which is what it can say of itself before one.
    pub fn codex_show_argv(&self, words: &[&str], tools: Option<&ToolServer>) -> Vec<OsString> {
        let mut argv: Vec<OsString> = vec!["codex".into()];
        argv.extend(words.iter().map(OsString::from));
        let launch = self.argv(Path::new(""), tools);
        for pair in launch.windows(2).filter(|pair| pair[0] == "-c") {
            argv.extend_from_slice(pair);
        }
        argv
    }

    /// The check of what the harness says it offers, for the harness that
    /// says so before a shift reads anything: Claude Code, in its first event.
    /// Codex states no list of its tools.
    pub fn admit(&self) -> Option<agent_launch::Admit> {
        (self.harness == Harness::Claude).then_some(claude_offer as agent_launch::Admit)
    }

    /// What the harness needs in its environment beside the launch's own,
    /// whose `PATH` is `path`: for Claude Code, the shell its agent runs
    /// commands in, so the shell preflight found is the one it uses.
    pub fn env(&self, path: Option<&OsStr>) -> Vec<(OsString, OsString)> {
        match (self.harness, claude_shell(path)) {
            (Harness::Claude, Some(shell)) => {
                vec![(CLAUDE_SHELL_VARIABLE.into(), shell.into_os_string())]
            }
            _ => Vec::new(),
        }
    }
}

/// Refuses what Claude Code's first event offers beyond the built-in tools
/// the works names, the shift's tool server and the harness's own plugins.
fn claude_offer(output: &str) -> Option<Result<(), String>> {
    let init = output
        .lines()
        .filter_map(|line| serde_json::from_str::<serde_json::Value>(line).ok())
        .find(|event| event["type"] == "system" && event["subtype"] == "init")?;
    if !init["tools"].is_array() {
        return Some(Err("the harness did not say which tools it offers".into()));
    }
    let mut unnamed = Vec::new();
    for (key, kind) in [
        ("tools", "tool"),
        ("mcp_servers", "MCP server"),
        ("skills", "skill"),
        ("slash_commands", "command"),
        ("plugins", "plugin"),
    ] {
        for entry in init[key].as_array().into_iter().flatten() {
            let name = entry.as_str().or_else(|| entry["name"].as_str());
            let named = match (key, name) {
                // Claude Code reports its `Agent` tool as `Task`.
                ("tools", Some(name)) => {
                    name == "Task"
                        || name.starts_with("mcp__gazette__")
                        || CLAUDE_TOOLS.split(',').any(|tool| tool == name)
                }
                ("mcp_servers", Some(name)) => name == "gazette",
                ("plugins", _) => entry["source"]
                    .as_str()
                    .is_some_and(|source| source.ends_with("@builtin")),
                _ => false,
            };
            if !named {
                unnamed.push(format!("the {kind} {}", name.unwrap_or("without a name")));
            }
        }
    }
    Some(if unnamed.is_empty() {
        Ok(())
    } else {
        Err(format!(
            "the harness offered what the newsroom does not name: {}",
            unnamed.join(", ")
        ))
    })
}

/// Each feature of `codex features list` and whether it is on.
fn codex_features(listed: &str) -> impl Iterator<Item = (&str, bool)> {
    listed.lines().filter_map(|line| {
        let mut words = line.split_whitespace();
        let name = words.next()?;
        match words.next_back()? {
            "true" => Some((name, true)),
            "false" => Some((name, false)),
            _ => None,
        }
    })
}

/// Why a Codex shift may not start, from what Codex shows before a launch,
/// under the launch's own overrides: `features` as `codex features list`
/// prints them, and `servers` as `codex mcp list --json` does. The apps
/// feature must be shown off. The plugin features must not be on, since a
/// plugin brings servers that the list of servers leaves out.
pub fn codex_refusal(features: &str, servers: &str) -> Option<String> {
    let on = |feature: &str| {
        codex_features(features)
            .find(|(name, _)| *name == feature)
            .map(|(_, on)| on)
    };
    let mut unnamed = Vec::new();
    if on("apps") != Some(false) {
        unnamed.push("the apps feature, which it did not show to be off".to_string());
    }
    for feature in ["plugins", "remote_plugin"] {
        if on(feature) == Some(true) {
            unnamed.push(format!("the {feature} feature"));
        }
    }
    match serde_json::from_str::<Vec<serde_json::Value>>(servers) {
        Ok(servers) => unnamed.extend(
            servers
                .iter()
                .map(|server| server["name"].as_str().unwrap_or("without a name"))
                .filter(|name| *name != "gazette")
                .map(|name| format!("the MCP server {name}")),
        ),
        Err(_) => unnamed.push("MCP servers it did not list".to_string()),
    }
    (!unnamed.is_empty()).then(|| {
        format!(
            "the harness would offer what the newsroom does not name: {}",
            unnamed.join(", ")
        )
    })
}

/// The features `features` shows on that the works does not know.
pub fn unknown_codex_features(features: &str) -> Vec<String> {
    codex_features(features)
        .filter(|(name, on)| {
            *on && !CODEX_KNOWN_FEATURES
                .split_whitespace()
                .any(|known| known == *name)
        })
        .map(|(name, _)| name.to_string())
        .collect()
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
    fn the_compiled_bindings_bind_all_seven_roles() {
        let bindings = Bindings::compiled().unwrap();
        assert!(!bindings.interview().model.is_empty());
        for role in Role::ALL {
            assert!(!bindings.for_role(role).unwrap().model.is_empty());
        }
        assert_eq!(
            bindings.for_role(Role::CopyDesk).unwrap(),
            &Binding {
                harness: Harness::Claude,
                model: "claude-haiku-5-5".into(),
                effort: Effort::Medium,
            }
        );
    }

    const COPY_DESK: &str =
        "[copy-desk]\nharness = \"claude\"\nmodel = \"claude-haiku-5-5\"\neffort = \"medium\"\n";

    #[test]
    fn a_shift_is_denied_every_login_it_has_no_use_for() {
        let mixed = SIX.replacen("\"codex\"", "\"claude\"", 3);
        let names = |bindings: &str, role| -> Vec<String> {
            let hidden = Bindings::parse(bindings).unwrap().hidden_logins(role);
            hidden
                .unwrap()
                .iter()
                .map(|path| path.file_name().unwrap().to_string_lossy().into_owned())
                .collect()
        };
        assert_eq!(names(SIX, Role::Reporter), [".credentials.json"]);
        assert_eq!(names(SIX, Role::Standards), ["auth.json"]);
        // Observer, desk and reporter on Claude, the interview still on Codex.
        assert_eq!(names(&mixed, Role::Desk), ["auth.json"]);
        assert!(names(&mixed, Role::Reporter).is_empty());
    }

    #[test]
    fn a_bindings_file_without_the_copy_desk_still_binds_the_six_and_says_why_it_binds_no_copy_desk()
     {
        let bindings = Bindings::parse(SIX).unwrap();
        for role in Role::ALL.into_iter().filter(|role| *role != Role::CopyDesk) {
            bindings.for_role(role).unwrap();
        }
        assert_eq!(
            bindings.copy_desk().unwrap_err(),
            "the bindings hold no copy-desk table"
        );
        let error = bindings.for_role(Role::CopyDesk).unwrap_err().to_string();
        assert_eq!(error, "the bindings hold no copy-desk table");
        let with = Bindings::parse(&format!("{SIX}{COPY_DESK}")).unwrap();
        assert_eq!(with.copy_desk().unwrap().model, "claude-haiku-5-5");
        for (table, named) in [
            (COPY_DESK.replace("\"claude\"", "\"gemini\""), "gemini"),
            (COPY_DESK.replace("effort = \"medium\"\n", ""), "effort"),
            (format!("{COPY_DESK}extra = 1\n"), "extra"),
        ] {
            let bindings = Bindings::parse(&format!("{SIX}{table}")).unwrap();
            let problem = bindings.copy_desk().unwrap_err();
            assert!(problem.starts_with("the copy-desk binding"), "{problem}");
            assert!(problem.contains(named), "{named}: {problem}");
            bindings.for_role(Role::Standards).unwrap();
        }
    }

    #[test]
    fn a_copy_desk_bound_to_an_unsafe_model_name_binds_the_six_and_no_copy_desk() {
        for model in ["haiku 5", "-x", ""] {
            let table = COPY_DESK.replace("claude-haiku-5-5", model);
            let bindings = Bindings::parse(&format!("{SIX}{table}")).unwrap();
            assert_eq!(
                bindings.copy_desk().unwrap_err(),
                "the copy-desk binding's model must be one safe model name"
            );
            bindings.for_role(Role::Writer).unwrap();
        }
    }

    #[test]
    fn the_harnesses_required_before_a_day_are_the_six_roles_and_the_interviews() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("codex"), "#!/bin/sh\n").unwrap();
        std::fs::set_permissions(
            dir.path().join("codex"),
            std::fs::Permissions::from_mode(0o755),
        )
        .unwrap();
        let path = dir.path().as_os_str();
        let codex = SIX.replace("\"claude\"", "\"codex\"");
        let bindings = Bindings::parse(&format!("{codex}{COPY_DESK}")).unwrap();
        assert_eq!(bindings.copy_desk().unwrap().harness, Harness::Claude);
        bindings.require_harnesses(Some(path)).unwrap();
        let error = Bindings::parse(&format!("{SIX}{COPY_DESK}"))
            .unwrap()
            .require_harnesses(Some(path))
            .unwrap_err();
        assert!(
            error.to_string().contains("claude, bound to the standards"),
            "{error}"
        );
    }

    #[test]
    fn claude_code_is_required_with_a_shell_it_accepts() {
        let dir = tempfile::tempdir().unwrap();
        let system = tempfile::tempdir().unwrap();
        let executable = |at: &Path, name: &str| {
            std::fs::write(at.join(name), "#!/bin/sh\n").unwrap();
            std::fs::set_permissions(at.join(name), std::fs::Permissions::from_mode(0o755))
                .unwrap();
        };
        executable(dir.path(), "codex");
        executable(dir.path(), "claude");
        executable(dir.path(), "sh");
        let path = dir.path().as_os_str();
        let system_dir = system.path().to_str().unwrap();
        let bindings = Bindings::parse(SIX).unwrap();
        let error = bindings
            .require_harnesses_in(Some(path), &[system_dir])
            .unwrap_err();
        assert!(
            error
                .to_string()
                .contains("claude, bound to the standards, would give its agent no shell"),
            "{error}"
        );
        for shell in CLAUDE_SHELLS {
            executable(dir.path(), shell);
            bindings
                .require_harnesses_in(Some(path), &[system_dir])
                .unwrap();
            std::fs::remove_file(dir.path().join(shell)).unwrap();
        }
        executable(system.path(), "bash");
        bindings
            .require_harnesses_in(Some(path), &[system_dir])
            .unwrap();
        assert_eq!(
            shell_in(Some(path), &[system_dir]),
            Some(system.path().join("bash"))
        );
        executable(dir.path(), "zsh");
        assert_eq!(
            shell_in(Some(path), &[system_dir]),
            Some(dir.path().join("zsh"))
        );
        std::fs::remove_file(dir.path().join("zsh")).unwrap();
        Bindings::parse(&SIX.replace("\"claude\"", "\"codex\""))
            .unwrap()
            .require_harnesses_in(Some(path), &[])
            .unwrap();
    }

    #[test]
    fn a_claude_launch_is_told_its_shell() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("bash"), "#!/bin/sh\n").unwrap();
        std::fs::set_permissions(
            dir.path().join("bash"),
            std::fs::Permissions::from_mode(0o755),
        )
        .unwrap();
        let bindings = Bindings::parse(SIX).unwrap();
        let path = dir.path().as_os_str();
        assert_eq!(
            bindings.for_role(Role::Standards).unwrap().env(Some(path)),
            [(
                OsString::from("CLAUDE_CODE_SHELL"),
                dir.path().join("bash").into_os_string()
            )]
        );
        assert!(
            bindings
                .for_role(Role::Writer)
                .unwrap()
                .env(Some(path))
                .is_empty()
        );
    }

    #[test]
    fn the_desk_and_the_readers_editor_run_on_different_families() {
        let bindings = Bindings::compiled().unwrap();
        let desk = bindings.for_role(Role::Desk).unwrap();
        let readers_editor = bindings.for_role(Role::ReadersEditor).unwrap();
        // The model IDs in gazette/agents.toml start with the maker's model family.
        fn family(model: &str) -> &str {
            model.split('-').next().unwrap_or(model)
        }
        assert_eq!(family("claude-opus-5-5"), family("claude-fable-5-2"));
        assert_ne!(family(&desk.model), family(&readers_editor.model));
    }

    #[test]
    fn each_role_binds_exactly_a_harness_a_model_and_an_effort() {
        let bindings = Bindings::parse(SIX).unwrap();
        assert_eq!(
            bindings.for_role(Role::Standards).unwrap().harness,
            Harness::Claude
        );
        assert_eq!(
            bindings.for_role(Role::ReadersEditor).unwrap().effort,
            Effort::Low
        );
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
        let codex: Vec<_> = bindings.for_role(Role::Writer).unwrap().argv(dir, None);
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
                "--ignore-user-config",
                "-c",
                "skills.include_instructions=false",
                "-c",
                "skills.bundled.enabled=false",
                "-c",
                "features.apps=false",
                "-c",
                "features.plugins=false",
                "-c",
                "features.remote_plugin=false",
                "-c",
                "features.hooks=false",
                "-c",
                "features.tool_suggest=false",
                "-c",
                "features.skill_search=false",
                "-c",
                "features.skill_mcp_dependency_install=false",
                "-c",
                "features.goals=false",
                "-c",
                "features.sleep_tool=false",
                "-c",
                "features.image_generation=false",
                "-c",
                "features.browser_use=false",
                "-c",
                "features.browser_use_external=false",
                "-c",
                "features.computer_use=false",
                "-c",
                "features.in_app_browser=false",
                "-c",
                "features.workspace_dependencies=false",
            ]
        );
        let claude: Vec<_> = bindings.for_role(Role::Standards).unwrap().argv(dir, None);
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
                "--disable-slash-commands",
                "--settings",
                r#"{"disableClaudeAiConnectors":true,"syncClaudeAiPlugins":false,"syncClaudeAiSkills":false}"#,
                "--setting-sources",
                "",
                "--strict-mcp-config",
                "--tools",
                "Bash,Read,Edit,Write,WebFetch,WebSearch,Agent,TaskStop,ToolSearch",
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
        let codex: Vec<_> = bindings
            .for_role(Role::Writer)
            .unwrap()
            .argv(dir, Some(&server));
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
            bindings.for_role(Role::Writer).unwrap().argv(dir, None)
        );
        let claude: Vec<_> = bindings
            .for_role(Role::Standards)
            .unwrap()
            .argv(dir, Some(&server));
        assert_eq!(
            &claude[claude.len() - 2..],
            [
                "--mcp-config",
                "/n/days/2026-10-15/tasks/writer-briefs-1/attempt-1/mcp.json",
            ]
        );
    }

    #[test]
    fn claude_is_admitted_only_with_what_the_newsroom_names() {
        let opening = |offered: serde_json::Value| {
            let mut init = serde_json::json!({"type": "system", "subtype": "init"});
            init.as_object_mut()
                .unwrap()
                .extend(offered.as_object().unwrap().clone());
            claude_offer(&format!("{init}\n")).expect("the first event says")
        };
        opening(serde_json::json!({
            "tools": ["Task", "Bash", "Read", "mcp__gazette__record_source"],
            "mcp_servers": [{"name": "gazette"}],
            "skills": [],
            "slash_commands": [],
            "plugins": [{"name": "cc-plugin-privacy", "source": "cc-plugin-privacy@builtin"}],
        }))
        .unwrap();
        let refused = opening(serde_json::json!({
            "tools": ["Bash", "SendMessage", "mcp__claude_ai_Mail__send"],
            "mcp_servers": [{"name": "claude.ai Mail"}],
            "skills": ["notes"],
            "slash_commands": ["loop"],
            "plugins": [{"name": "cc-plugin-notes", "source": "cc-plugin-notes@market"}],
        }))
        .unwrap_err();
        for named in [
            "the tool SendMessage",
            "the tool mcp__claude_ai_Mail__send",
            "the MCP server claude.ai Mail",
            "the skill notes",
            "the command loop",
            "the plugin cc-plugin-notes",
        ] {
            assert!(refused.contains(named), "{refused}");
        }
        assert!(!refused.contains("the tool Bash"), "{refused}");
        assert!(claude_offer("").is_none());
    }

    #[test]
    fn codex_starts_only_with_apps_shown_off_and_no_unnamed_server() {
        let features = "apps  stable  false\nplugins  stable  false\nshell_tool  stable  true\n";
        assert_eq!(codex_refusal(features, r#"[{"name": "gazette"}]"#), None);
        for (features, servers, named) in [
            ("apps  stable  true\n", "[]", "the apps feature"),
            ("shell_tool  stable  true\n", "[]", "the apps feature"),
            (
                "apps  stable  false\nplugins  stable  true\n",
                "[]",
                "the plugins feature",
            ),
            (
                features,
                r#"[{"name": "gazette"}, {"name": "mail"}]"#,
                "the MCP server mail",
            ),
            (features, "", "did not list"),
        ] {
            let refused = codex_refusal(features, servers).expect("refused");
            assert!(refused.contains(named), "{refused}");
        }
    }

    #[test]
    fn a_codex_feature_the_works_does_not_know_is_named_when_on() {
        let features = "shell_tool  stable  true\nmind_reading  under development  true\n\
                        time_travel  experimental  false\n";
        assert_eq!(unknown_codex_features(features), ["mind_reading"]);
    }

    #[test]
    fn codex_is_shown_under_the_overrides_of_its_launch() {
        let bindings = Bindings::parse(SIX).unwrap();
        let writer = bindings.for_role(Role::Writer).unwrap();
        let argv = writer.codex_show_argv(&["mcp", "list", "--json"], None);
        assert_eq!(argv[..5], ["codex", "mcp", "list", "--json", "-c"]);
        assert!(argv.iter().any(|word| word == "features.apps=false"));
        assert!(!argv.iter().any(|word| word == "--model"));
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

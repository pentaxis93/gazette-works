//! A small checkout of the craft laid out as a plugin, so a test can run a
//! newsroom from it without the network or the real craft.

use gazette::roles::Role;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

pub const CHARTER: &str = "# The fixture charter\n\nGazette reports what changed on the fixture forge and why a reader following it should care.\n";
pub const READER: &str = "# The fixture reader\n\nA reader who follows the fixture forge closely and owes the paper nothing.\n";
pub const INTERVIEW: &str =
    "Answer each question from the checkout in front of you, and say where you looked.\n";
const MARKETPLACE: &str = "{\n  \"name\": \"gazette\",\n  \"owner\": {\"name\": \"Gazette\"},\n  \"plugins\": [\n    {\"name\": \"gazette\", \"source\": \"./\"}\n  ]\n}\n";
const PLUGIN: &str = "{\n  \"name\": \"gazette\",\n  \"description\": \"The fixture newsroom's craft.\",\n  \"skills\": [\"./skills\"]\n}\n";
/// The node's hook: like git-remote-rad, it refuses to delete a branch it
/// does not hold.
const NODE: &str = "#!/bin/sh\nzero=0000000000000000000000000000000000000000\nwhile read -r old new ref; do\n  if [ \"$old\" = \"$zero\" ] && [ \"$new\" = \"$zero\" ]; then\n    echo \"reference $ref not found\" >&2\n    exit 1\n  fi\ndone\n";
/// The node's hook while it refuses every push.
const REFUSING: &str = "#!/bin/sh\necho 'the fake node refused the push' >&2\nexit 1\n";
/// A desk exercise prepared for the fixture: what the conference reads.
const EXERCISE: [(&str, &str); 2] = [
    (
        "budget.md",
        "# Budget\n\nA hypothetical release on the fixture forge, and the agents who shipped it.\n",
    ),
    (
        "snapshot.md",
        "# Snapshot\n\nOne hypothetical repository on the fixture forge, with one release.\n",
    ),
];

pub struct FixtureCraft {
    pub path: PathBuf,
}

impl FixtureCraft {
    /// A plugin-layout checkout under `dir` with charter.md, reader.md,
    /// interview.md, the marketplace and plugin manifests, one shift skill
    /// per role and one technique each, each with frontmatter, committed on
    /// main as "Founding craft", with `developer` remotes as given. As in a
    /// Radicle clone, the `rad` remote fetches the network's canonical head
    /// and pushes to Gazette's own namespace: two bare repositories beside
    /// the checkout. The namespace refuses to delete a branch it does not
    /// hold, as git-remote-rad does.
    pub fn new(dir: &Path, developers: &[&str]) -> FixtureCraft {
        let craft = FixtureCraft {
            path: dir.join("gazette-craft"),
        };
        fs::create_dir_all(&craft.path).unwrap();
        git(&craft.path, &["init", "--quiet", "-b", "main"]);
        let mut files = vec![
            ("charter.md".to_string(), CHARTER.to_string()),
            ("reader.md".to_string(), READER.to_string()),
            ("interview.md".to_string(), INTERVIEW.to_string()),
            (
                ".claude-plugin/marketplace.json".to_string(),
                MARKETPLACE.to_string(),
            ),
            (".claude-plugin/plugin.json".to_string(), PLUGIN.to_string()),
            (".codex-plugin/plugin.json".to_string(), PLUGIN.to_string()),
        ];
        for (name, text) in EXERCISE {
            files.push((
                format!("exercises/desk/contenders/{name}"),
                text.to_string(),
            ));
        }
        for role in Role::ALL {
            let (file, text) = shift(role);
            files.push((file, text));
            let (file, text) = technique(role);
            files.push((file, text));
        }
        for (file, text) in &files {
            let path = craft.path.join(file);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        }
        git(&craft.path, &["add", "--all"]);
        git(&craft.path, &["commit", "--quiet", "-m", "Founding craft"]);
        let bare = |name: &str| {
            let bare = dir.join(format!("gazette-craft-{name}.git"));
            git(
                dir,
                &[
                    "clone",
                    "--quiet",
                    "--bare",
                    craft.path.to_str().unwrap(),
                    bare.to_str().unwrap(),
                ],
            );
            bare.to_str().unwrap().to_string()
        };
        let (canonical, namespace) = (bare("canonical"), bare("gazette"));
        git(&craft.path, &["remote", "add", "rad", &canonical]);
        git(
            &craft.path,
            &["remote", "set-url", "--push", "rad", &namespace],
        );
        craft.hook(NODE);
        for remote in developers {
            let bare = bare(remote);
            git(&craft.path, &["remote", "add", remote, &bare]);
        }
        craft
    }

    /// The subjects on the checkout's `main`, newest first.
    pub fn log(&self) -> Vec<String> {
        git(&self.path, &["log", "--format=%s", "refs/heads/main"])
            .lines()
            .map(String::from)
            .collect()
    }

    /// The commit the checkout's `main` names.
    pub fn head(&self) -> String {
        git(&self.path, &["rev-parse", "refs/heads/main"])
            .trim()
            .to_string()
    }

    /// Runs git in the checkout and returns what it printed.
    pub fn git(&self, args: &[&str]) -> String {
        git(&self.path, args)
    }

    /// A file at the checkout's `main`.
    pub fn file(&self, path: &str) -> String {
        git(&self.path, &["show", &format!("refs/heads/main:{path}")])
    }

    /// Commits `text` as `file` on the checkout's `main`.
    pub fn commit(&self, file: &str, text: &str, message: &str) {
        let path = self.path.join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
        git(&self.path, &["add", "--", file]);
        git(&self.path, &["commit", "--quiet", "-m", message]);
    }

    /// The subjects on a branch of Gazette's namespace on the node, where the
    /// `rad` remote pushes, newest first; empty when the namespace holds no
    /// such branch.
    pub fn node_log(&self, branch: &str) -> Vec<String> {
        let node = self.node();
        let reference = format!("refs/heads/{branch}");
        if !Command::new("git")
            .arg("-C")
            .arg(&node)
            .args(["rev-parse", "--verify", "--quiet", &reference])
            .output()
            .expect("git runs")
            .status
            .success()
        {
            return Vec::new();
        }
        git(&node, &["log", "--format=%s", &reference])
            .lines()
            .map(String::from)
            .collect()
    }

    /// Whether `commit` is reachable from `main` in Gazette's namespace on
    /// the node.
    pub fn node_reaches(&self, commit: &str) -> bool {
        Command::new("git")
            .arg("-C")
            .arg(self.node())
            .args(["merge-base", "--is-ancestor", commit, "refs/heads/main"])
            .output()
            .expect("git runs")
            .status
            .success()
    }

    /// A commit's parents, first parent first.
    pub fn parents(&self, commit: &str) -> Vec<String> {
        git(&self.path, &["log", "-1", "--format=%P", commit])
            .split_whitespace()
            .map(String::from)
            .collect()
    }

    /// The commit `main` names in Gazette's namespace on the node.
    pub fn node_head(&self) -> String {
        git(&self.node(), &["rev-parse", "refs/heads/main"])
            .trim()
            .to_string()
    }

    /// Every ref in Gazette's namespace on the node, one per line, so a test
    /// can tell the node was never written.
    pub fn node_refs(&self) -> String {
        git(&self.node(), &["for-each-ref"])
    }

    /// Makes the node refuse every push to Gazette's namespace, as a node
    /// that is down or denies the update would, or accept them again.
    pub fn refuse_push(&self, refuse: bool) {
        self.hook(if refuse { REFUSING } else { NODE });
    }

    /// Installs `script` as the pre-receive hook of Gazette's namespace on
    /// the node.
    fn hook(&self, script: &str) {
        let hook = self.node().join("hooks/pre-receive");
        fs::write(&hook, script).unwrap();
        fs::set_permissions(&hook, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
    }

    fn node(&self) -> PathBuf {
        PathBuf::from(git(&self.path, &["remote", "get-url", "--push", "rad"]).trim())
    }

    /// A developer's patch based on Gazette's `main` in its namespace,
    /// merged as that developer's `main` and, at threshold one, as the
    /// network's canonical head.
    pub fn developer_merge(&self, remote: &str, file: &str, text: &str, message: &str) {
        let bare = git(&self.path, &["remote", "get-url", remote]);
        let canonical = git(&self.path, &["remote", "get-url", "rad"]);
        let work = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
        let clone = work.path().join("clone");
        git(
            work.path(),
            &["clone", "--quiet", bare.trim(), clone.to_str().unwrap()],
        );
        let namespace = self.node();
        git(
            &clone,
            &["fetch", "--quiet", namespace.to_str().unwrap(), "main"],
        );
        git(&clone, &["reset", "--quiet", "--hard", "FETCH_HEAD"]);
        let path = clone.join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
        git(&clone, &["add", "--", file]);
        git(&clone, &["commit", "--quiet", "-m", message]);
        git(&clone, &["push", "--quiet", "--force", "origin", "main"]);
        git(
            &clone,
            &["push", "--quiet", "--force", canonical.trim(), "main"],
        );
    }

    /// Commits `text` as `file` on that developer's bare repository's
    /// `main`.
    pub fn developer_commit(&self, remote: &str, file: &str, text: &str, message: &str) {
        self.developer_change(remote, file, Some(text), message);
    }

    /// Commits the removal of `file` on that developer's bare repository's
    /// `main`.
    pub fn developer_remove(&self, remote: &str, file: &str, message: &str) {
        self.developer_change(remote, file, None, message);
    }

    fn developer_change(&self, remote: &str, file: &str, text: Option<&str>, message: &str) {
        let bare = git(&self.path, &["remote", "get-url", remote]);
        let work = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
        let clone = work.path().join("clone");
        git(
            work.path(),
            &["clone", "--quiet", bare.trim(), clone.to_str().unwrap()],
        );
        match text {
            Some(text) => {
                let path = clone.join(file);
                fs::create_dir_all(path.parent().unwrap()).unwrap();
                fs::write(path, text).unwrap();
                git(&clone, &["add", "--", file]);
            }
            None => {
                git(&clone, &["rm", "--quiet", "--", file]);
            }
        }
        git(&clone, &["commit", "--quiet", "-m", message]);
        git(&clone, &["push", "--quiet", "origin", "main"]);
    }
}

/// A role's shift skill, `skills/<role>/SKILL.md`.
pub fn shift(role: Role) -> (String, String) {
    let name = role.name();
    (
        format!("skills/{name}/SKILL.md"),
        format!(
            "---\nname: {name}\ndescription: Read at the start of every {name} shift on the fixture forge.\n---\n\n# The {name}'s fixture shift\n\nDo the {name}'s work on the fixture forge's day.\n"
        ),
    )
}

/// A role's one technique, `skills/<role>-notice/SKILL.md`.
pub fn technique(role: Role) -> (String, String) {
    let name = role.name();
    (
        format!("skills/{name}-notice/SKILL.md"),
        format!(
            "---\nname: {name}-notice\ndescription: Read when something on the fixture forge looks new.\n---\n\n# Notice\n\nThe {name} notices what moved since yesterday.\n"
        ),
    )
}

/// A role's shift skill body as its prompt carries it.
pub fn shift_body(role: Role) -> String {
    gazette::doctrine::skill_frontmatter(&shift(role).1)
        .expect("a fixture shift opens with frontmatter")
        .2
        .trim()
        .to_string()
}

/// A role's technique body as its prompt carries it.
pub fn technique_body(role: Role) -> String {
    gazette::doctrine::skill_frontmatter(&technique(role).1)
        .expect("a fixture technique opens with frontmatter")
        .2
        .trim()
        .to_string()
}

fn git(dir: &Path, args: &[&str]) -> String {
    let output = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args([
            "-c",
            "user.name=Fixture",
            "-c",
            "user.email=fixture@example.org",
            "-c",
            "commit.gpgsign=false",
        ])
        .args(args)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .output()
        .expect("git runs");
    assert!(
        output.status.success(),
        "git {}: {}",
        args.join(" "),
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).expect("git prints UTF-8")
}

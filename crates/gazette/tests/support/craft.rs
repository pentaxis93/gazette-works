//! A small checkout of the craft laid out as a plugin, so a test can run a
//! newsroom from it without the network or the real craft.

use gazette::roles::Role;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const CHARTER: &str = "# The fixture charter\n\nGazette reports what changed on the fixture forge and why a reader following it should care.\n";
const READER: &str = "# The fixture reader\n\nA reader who follows the fixture forge closely and owes the paper nothing.\n";
const INTERVIEW: &str =
    "Answer each question from the checkout in front of you, and say where you looked.\n";
const MARKETPLACE: &str = "{\n  \"name\": \"gazette\",\n  \"owner\": {\"name\": \"Gazette\"},\n  \"plugins\": [\n    {\"name\": \"gazette\", \"source\": \"./\"}\n  ]\n}\n";
const PLUGIN: &str = "{\n  \"name\": \"gazette\",\n  \"description\": \"The fixture newsroom's craft.\",\n  \"skills\": [\"./skills\"]\n}\n";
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
    /// main as "Founding craft" with a `rad` remote pointing at a bare
    /// repository beside it, and `developer` remotes as given.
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
        for remote in std::iter::once("rad").chain(developers.iter().copied()) {
            let bare = dir.join(format!("gazette-craft-{remote}.git"));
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
            git(
                &craft.path,
                &["remote", "add", remote, bare.to_str().unwrap()],
            );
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

    /// Commits on that developer's bare repository's `main`.
    pub fn developer_commit(&self, remote: &str, file: &str, text: &str, message: &str) {
        let bare = git(&self.path, &["remote", "get-url", remote]);
        let work = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
        let clone = work.path().join("clone");
        git(
            work.path(),
            &["clone", "--quiet", bare.trim(), clone.to_str().unwrap()],
        );
        let path = clone.join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
        git(&clone, &["add", "--", file]);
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

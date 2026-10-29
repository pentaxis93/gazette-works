//! The craft in Git: the reader page, each role's skills and the reader's
//! editor's memos in the newsroom's own repository. A configured checkout
//! of gazette-craft holds the charter, the interview brief and the desk's
//! exercises too; its memos live in the paper's record.

use crate::config::Config;
use crate::doctrine;
use crate::error::{Context, Error, Result};
use crate::git::{git, git_output, git_with};
use crate::handover;
use crate::ids::EditionDate;
use crate::paper::{Paper, Push};
use crate::roles::Role;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layout {
    /// The newsroom's private repository: skills/<role>/<name>/SKILL.md, a
    /// description line under the title.
    Nested,
    /// A checkout of gazette-craft: skills/<role>/SKILL.md is the shift and
    /// skills/<role>-<technique>/SKILL.md a technique, each opening with
    /// frontmatter.
    Plugin,
}

/// The plugin's name for a role's skill, which is also its directory under
/// `skills/`: the role for its shift skill, `<role>-<name>` for a technique.
pub fn plugin_name(role: Role, name: &str) -> String {
    match name {
        "shift" => role.name().to_string(),
        _ => format!("{}-{name}", role.name()),
    }
}

/// Creates the repository with one founding commit of the reader page and
/// every role's founding skills.
pub fn seed(craft: &Path) -> Result<()> {
    git(craft, &["init", "--quiet", "-b", "main"])?;
    fs::write(craft.join("reader.md"), doctrine::READER)
        .context(|| "cannot write the reader page".to_string())?;
    let mut files = vec!["reader.md".to_string()];
    for (role, name, text) in doctrine::SKILLS {
        let directory = format!("skills/{}/{name}", role.name());
        fs::create_dir_all(craft.join(&directory))
            .context(|| format!("cannot create {directory}"))?;
        let file = format!("{directory}/SKILL.md");
        fs::write(craft.join(&file), text).context(|| format!("cannot write {file}"))?;
        files.push(file);
    }
    let mut add = vec!["add", "--"];
    add.extend(files.iter().map(String::as_str));
    git(craft, &add)?;
    git(craft, &["commit", "--quiet", "-m", "Founding craft"])?;
    Ok(())
}

fn show(craft: &Path, commit: &str, file: &str) -> Result<String> {
    String::from_utf8(git(craft, &["show", &format!("{commit}:{file}")])?)
        .map_err(|_| Error::new(format!("the craft file {file} is not UTF-8")))
}

fn names(craft: &Path, args: &[&str]) -> Result<Vec<String>> {
    let listing = String::from_utf8(git(craft, args)?)
        .map_err(|_| Error::new("the craft file names are not UTF-8"))?;
    Ok(listing.split_terminator('\0').map(String::from).collect())
}

/// The craft a newsroom runs from: a configured checkout of gazette-craft,
/// or else the newsroom's own `craft/`.
#[derive(Clone, Debug)]
pub struct Craft {
    path: PathBuf,
    layout: Layout,
}

impl Craft {
    /// The checkout the configuration names, else the newsroom's craft/. A
    /// named checkout that is not a Git repository with a `main` branch,
    /// whose `.git` is not a directory inside it, or that has no `rad`
    /// remote is an error naming the path: the roles' confinement keeps only
    /// the checkout's own tree read-only, so metadata elsewhere would be
    /// theirs to write, and a checkout is a Radicle clone of gazette-craft,
    /// through whose `rad` remote the works reaches the network.
    pub fn open(config: &Config, newsroom_root: &Path) -> Result<Craft> {
        let Some(path) = &config.craft else {
            return Ok(Craft {
                path: newsroom_root.join("craft"),
                layout: Layout::Nested,
            });
        };
        let refuse = || {
            Error::new(format!(
                "the craft checkout {} is not a Git repository with a main branch",
                path.display()
            ))
        };
        let found = String::from_utf8(
            git(
                path,
                &[
                    "rev-parse",
                    "--show-toplevel",
                    "--absolute-git-dir",
                    "--git-common-dir",
                ],
            )
            .map_err(|_| refuse())?,
        )
        .map_err(|_| refuse())?;
        let canonical = |found: &str| fs::canonicalize(path.join(found)).ok();
        let mut found = found.lines().map(canonical);
        let (top, git_dir, common) = (found.next(), found.next(), found.next());
        let root = fs::canonicalize(path).ok();
        if root.is_none() || top.flatten() != root {
            return Err(refuse());
        }
        let own = root.map(|root| root.join(".git"));
        let is_directory = fs::symlink_metadata(path.join(".git")).is_ok_and(|meta| meta.is_dir());
        if !is_directory || git_dir.flatten() != own || common.flatten() != own {
            return Err(Error::new(format!(
                "the craft checkout {} keeps its Git metadata outside it; clone gazette-craft there with its own .git directory",
                path.display()
            )));
        }
        git(
            path,
            &[
                "rev-parse",
                "--verify",
                "--quiet",
                "refs/heads/main^{commit}",
            ],
        )
        .map_err(|_| refuse())?;
        if git(path, &["remote", "get-url", "rad"]).is_err() {
            return Err(Error::new(format!(
                "the craft checkout {} has no rad remote; clone gazette-craft there with rad clone",
                path.display()
            )));
        }
        Ok(Craft {
            path: path.clone(),
            layout: Layout::Plugin,
        })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn layout(&self) -> Layout {
        self.layout
    }

    /// The checkout's repository ID on the network, as `rad inspect`
    /// reports it, using the supplied command environment.
    pub fn rid(&self, config: &Config, env: &[(OsString, OsString)]) -> Result<String> {
        crate::paper::read_rid(
            crate::git::rad()
                .args(["inspect", "--rid"])
                .current_dir(&self.path)
                .envs(env.iter().map(|(key, value)| (key, value)))
                .env("RAD_HOME", &config.rad_home)
                .output(),
        )
    }

    /// Whether the craft is a configured checkout rather than the
    /// newsroom's own.
    pub fn is_checkout(&self) -> bool {
        self.layout == Layout::Plugin
    }

    /// The commit every read of this day uses: the recorded revision when
    /// the day has one, else the newsroom's own craft at `HEAD` and a
    /// checkout at refs/heads/main.
    pub fn at(&self, revision: Option<&str>) -> CraftAt<'_> {
        let default = match self.layout {
            Layout::Nested => "HEAD",
            Layout::Plugin => "refs/heads/main",
        };
        CraftAt {
            craft: self,
            commit: revision.unwrap_or(default).to_string(),
        }
    }

    /// The file holding a role's skill in this layout.
    fn skill_file(&self, role: Role, name: &str) -> String {
        match self.layout {
            Layout::Nested => format!("skills/{}/{name}/SKILL.md", role.name()),
            Layout::Plugin => format!("skills/{}/SKILL.md", plugin_name(role, name)),
        }
    }
}

/// The craft as one commit holds it.
pub struct CraftAt<'a> {
    craft: &'a Craft,
    commit: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Skill {
    pub name: String,
    pub description: String,
    pub path: PathBuf,
    pub text: String,
}

impl CraftAt<'_> {
    fn show(&self, file: &str) -> Result<String> {
        show(&self.craft.path, &self.commit, file)
    }

    fn names(&self, args: &[&str], directory: &str) -> Result<Vec<String>> {
        let mut args = args.to_vec();
        args.extend([self.commit.as_str(), directory]);
        names(&self.craft.path, &args)
    }

    /// The charter: the checkout's, or the founding copy the binary carries.
    pub fn charter(&self) -> Result<String> {
        match self.craft.layout {
            Layout::Nested => Ok(doctrine::CHARTER.to_string()),
            Layout::Plugin => self.show("charter.md"),
        }
    }

    /// The reader page.
    pub fn reader(&self) -> Result<String> {
        self.show("reader.md")
    }

    /// The interview brief: the checkout's, or the founding copy the binary
    /// carries.
    pub fn interview_brief(&self) -> Result<String> {
        match self.craft.layout {
            Layout::Nested => Ok(doctrine::INTERVIEW_BRIEF.to_string()),
            Layout::Plugin => self.show("interview.md"),
        }
    }

    /// A role's skills, the shift first, then the rest by name. A plugin
    /// skill enters the prompt without its frontmatter, which gives its
    /// description.
    pub fn skills(&self, role: Role) -> Result<Vec<Skill>> {
        let mut skills = Vec::new();
        match self.craft.layout {
            Layout::Nested => {
                let prefix = format!("skills/{}/", role.name());
                for directory in self.names(&["ls-tree", "-d", "-z", "--name-only"], &prefix)? {
                    let name = directory.trim_start_matches(&prefix).to_string();
                    let file = format!("{directory}/SKILL.md");
                    let text = self.show(&file)?;
                    skills.push(Skill {
                        name,
                        description: doctrine::skill_description(&text).to_string(),
                        path: self.craft.path.join(file),
                        text,
                    });
                }
            }
            Layout::Plugin => {
                let technique = format!("skills/{}-", role.name());
                for directory in self.names(&["ls-tree", "-d", "-z", "--name-only"], "skills/")? {
                    let name = if directory == format!("skills/{}", role.name()) {
                        "shift".to_string()
                    } else if let Some(name) = directory.strip_prefix(&technique) {
                        name.to_string()
                    } else {
                        continue;
                    };
                    let file = format!("{directory}/SKILL.md");
                    let text = self.show(&file)?;
                    let Some((_, description, body)) = doctrine::skill_frontmatter(&text) else {
                        return Err(Error::new(format!("{file} {}", frontmatter_problem(&text))));
                    };
                    skills.push(Skill {
                        name,
                        description,
                        path: self.craft.path.join(file),
                        text: body.to_string(),
                    });
                }
            }
        }
        skills.sort_by(|a, b| (a.name != "shift", &a.name).cmp(&(b.name != "shift", &b.name)));
        Ok(skills)
    }

    /// The latest memo dated before `date`.
    pub fn memo_before(&self, paper: &Paper, date: &EditionDate) -> Result<Option<String>> {
        if self.craft.layout == Layout::Nested {
            return self.nested_memo_before(date);
        }
        let latest = paper
            .paths_at("main", "editions/")?
            .into_iter()
            .filter_map(|file| {
                let stem = file.strip_prefix("editions/")?.strip_suffix("/memo.md")?;
                let dated: EditionDate = stem.parse().ok()?;
                (dated < *date).then_some((dated, file))
            })
            .max();
        let Some((_, file)) = latest else {
            return Ok(None);
        };
        paper
            .file_at("main", &file)?
            .map(|bytes| {
                String::from_utf8(bytes).context(|| format!("the record's {file} must be UTF-8"))
            })
            .transpose()
    }

    fn nested_memo_before(&self, date: &EditionDate) -> Result<Option<String>> {
        let latest = self
            .names(&["ls-tree", "-z", "--name-only"], "memos/")?
            .into_iter()
            .filter_map(|file| {
                let stem = file.strip_prefix("memos/")?.strip_suffix(".md")?;
                let dated: EditionDate = stem.parse().ok()?;
                (dated < *date).then_some((dated, file))
            })
            .max();
        latest.map(|(_, file)| self.show(&file)).transpose()
    }

    /// Writes the checkout's desk exercise `name` into `into` and returns
    /// that directory; the newsroom's own craft keeps no exercises.
    pub fn exercise(&self, name: &str, into: &Path) -> Result<Option<PathBuf>> {
        if self.craft.layout == Layout::Nested {
            return Ok(None);
        }
        let named = name.starts_with(|c: char| c.is_ascii_lowercase())
            && name
                .bytes()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-');
        let directory = format!("exercises/desk/{name}/");
        let files = if named {
            self.names(&["ls-tree", "-r", "-z", "--name-only"], &directory)?
        } else {
            Vec::new()
        };
        if files.is_empty() {
            return Err(Error::new(format!(
                "the craft has no desk exercise {name}; name one of exercises/desk/ in {}",
                self.craft.path.display()
            )));
        }
        for file in files {
            let bytes = git(
                &self.craft.path,
                &["show", &format!("{}:{file}", self.commit)],
            )?;
            let path = into.join(file.trim_start_matches(&directory));
            if let Some(parent) = path.parent() {
                fs::create_dir_all(parent)
                    .context(|| format!("cannot create {}", parent.display()))?;
            }
            fs::write(&path, bytes).context(|| format!("cannot write {}", path.display()))?;
        }
        Ok(Some(into.to_path_buf()))
    }
}

/// What keeps a plugin skill's frontmatter from naming and describing it.
fn frontmatter_problem(text: &str) -> &'static str {
    let mut lines = text.lines();
    if lines.next().map(str::trim_end) != Some("---") {
        return "does not open with frontmatter";
    }
    let described = lines
        .take_while(|line| line.trim_end() != "---")
        .filter_map(|line| line.strip_prefix("description:"))
        .any(|value| !value.trim().is_empty());
    if described {
        "needs frontmatter with name and description"
    } else {
        "has no description in its frontmatter"
    }
}

/// What the reader's editor files for the craft repository.
#[derive(Debug, Default)]
pub struct Proposals {
    pub memo: Option<(EditionDate, PathBuf)>,
    pub reader: Option<PathBuf>,
    pub skills: BTreeMap<(Role, String), PathBuf>,
}

/// The commit `main` names.
pub fn head(craft: &Craft) -> Result<String> {
    Ok(line(git(
        &craft.path,
        &["rev-parse", "--verify", "refs/heads/main"],
    )?))
}

/// The craft a day runs on, as the day's start left it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DayStart {
    /// The commit every craft read of the day uses.
    pub revision: String,
    /// Whether the node synced and every delegate's head was fetched.
    pub fetched: bool,
    /// What the start could not do, said for the day's result.
    pub note: Option<String>,
}

/// Heals the checkout, fetches every remote, fast-forwards main to the
/// newest developer head that descends from it, and returns the commit the
/// day runs on. A fetch that fails leaves main as it is and says so in
/// `note`. A head that does not descend from main waits for the memo shift.
pub fn prepare_day(craft: &Craft, config: &Config) -> Result<DayStart> {
    let path = &craft.path;
    let mut problems = heal(path);
    let fetched = fetch(path, config, &mut problems);
    // Heads from an incomplete fetch may be stale or missing a delegate, so
    // main moves only when every head arrived.
    if fetched && let Err(error) = fast_forward(path) {
        problems.push(format!("moving main forward failed: {error}"));
    }
    let revision = head(craft).map_err(|_| {
        Error::new(format!(
            "the craft checkout {} has no main branch",
            path.display()
        ))
    })?;
    let note = (!problems.is_empty()).then(|| {
        format!(
            "the day runs on the craft checkout's main at {revision}; {}",
            problems.join("; ")
        )
    });
    Ok(DayStart {
        revision,
        fetched,
        note,
    })
}

/// Ends any merge or rebase left in progress, checks `main` out and
/// discards every uncommitted change and untracked file. Returns what
/// failed. The forced checkout of `main` ends a merge; a rebase keeps its
/// state until it is aborted.
fn heal(path: &Path) -> Vec<String> {
    let git_dir = path.join(".git");
    if ["rebase-merge", "rebase-apply"]
        .iter()
        .any(|state| git_dir.join(state).exists())
        && git(path, &["rebase", "--abort"]).is_err()
    {
        // A rebase whose state cannot be read is dropped where it stands;
        // the checkout below resets the worktree.
        let _ = git(path, &["rebase", "--quit"]);
    }
    let mut problems = Vec::new();
    for args in [
        &[
            "checkout",
            "--quiet",
            "--force",
            "-B",
            "main",
            "refs/heads/main",
        ][..],
        &["clean", "--quiet", "-d", "-f", "-f", "-x"],
    ] {
        if let Err(error) = git(path, args) {
            problems.push(format!("healing the checkout failed: {error}"));
        }
    }
    problems
}

/// Syncs the node and fetches every remote, recording what failed. Returns
/// whether both succeeded.
fn fetch(path: &Path, config: &Config, problems: &mut Vec<String>) -> bool {
    let mut fetched = true;
    let sync = crate::git::rad()
        .args(["sync", "--fetch", "--timeout", "60s"])
        .current_dir(path)
        .env("RAD_HOME", &config.rad_home)
        .env("SSH_AUTH_SOCK", &config.agent)
        .output();
    let failure = match sync {
        Ok(output) if output.status.success() => None,
        Ok(output) => Some(String::from_utf8_lossy(&output.stderr).trim().to_string()),
        Err(error) => Some(format!("rad cannot be started: {error}")),
    };
    if let Some(failure) = failure {
        fetched = false;
        problems.push(format!("rad sync --fetch failed: {failure}"));
    }
    // A remote on the network is read through the node's storage under
    // Gazette's profile.
    let env = [
        ("RAD_HOME", config.rad_home.as_os_str()),
        ("SSH_AUTH_SOCK", config.agent.as_os_str()),
    ];
    if let Err(error) = git_with(path, &["fetch", "--all", "--prune", "--quiet"], &env, None) {
        fetched = false;
        problems.push(format!("fetching the delegates failed: {error}"));
    }
    fetched
}

/// Moves `main` to the developer head that descends from it and from every
/// other such head.
fn fast_forward(path: &Path) -> Result<()> {
    let main = line(git(path, &["rev-parse", "--verify", "refs/heads/main"])?);
    let mut heads = Vec::new();
    for found in developer_heads(path)? {
        if found != main && descends(path, &main, &found)? {
            heads.push(found);
        }
    }
    let Some(newest) = newest(path, &heads)? else {
        return Ok(());
    };
    git(path, &["update-ref", "refs/heads/main", &newest, &main])?;
    git(path, &["reset", "--hard", "--quiet", "refs/heads/main"])?;
    Ok(())
}

/// The distinct fetched `main` heads of the developers: every remote but
/// Gazette's own, `rad`.
fn developer_heads(path: &Path) -> Result<Vec<String>> {
    let remotes = String::from_utf8_lossy(&git(path, &["remote"])?).into_owned();
    let mut heads = Vec::new();
    for remote in remotes.lines().filter(|remote| *remote != "rad") {
        let reference = format!("refs/remotes/{remote}/main^{{commit}}");
        let Ok(found) = git(path, &["rev-parse", "--verify", "--quiet", &reference]) else {
            continue;
        };
        let found = line(found);
        if !heads.contains(&found) {
            heads.push(found);
        }
    }
    Ok(heads)
}

/// The head that descends from every other head, when one does.
fn newest(path: &Path, heads: &[String]) -> Result<Option<String>> {
    for candidate in heads {
        let mut above_all = true;
        for other in heads {
            above_all &= descends(path, other, candidate)?;
        }
        if above_all {
            return Ok(Some(candidate.clone()));
        }
    }
    Ok(None)
}

/// What the memo shift's push did with Gazette's `main`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub enum CraftPush {
    /// main pushed at this commit.
    Pushed { revision: String },
    /// Gazette's commits conflicted with the developers' tip: main pushed at
    /// `revision`, the merge the developers' side won, and Gazette's head
    /// from before it kept at `branch`.
    Unmerged { branch: String, revision: String },
    /// The developers' heads descend from none of each other; pushed on
    /// Gazette's line.
    Diverged { revision: String },
    /// The network refused the push; the commit stays on main.
    Refused { revision: String, reason: String },
}

/// The branch that keeps the revision of `date` the developers' side won
/// over in a conflict.
fn unmerged_branch(date: &EditionDate) -> String {
    format!("unmerged/{date}")
}

/// The subject of the signed merge of the developers' tip into Gazette's
/// `main`.
const MERGE: &str = "Merge the developers' craft";

/// Fetches every delegate's head, merges the developers' tip into `main`
/// when the developers moved, pushes `main` and announces it. `revision` is
/// Gazette's `main` as the memo shift left it; `main` only ever moves
/// forward from it, so every push fast-forwards Gazette's namespace. The
/// developers' tip is chosen among the heads `main` does not already hold.
/// A `main` with nothing the developers lack moves forward to their tip. A
/// merge that conflicts is made again with the developers' side winning
/// each conflicting hunk, and Gazette's head from before it is kept on
/// `unmerged/<date>`, pushed. A failed fetch, or a merge that fails for
/// another reason, such as histories with no common commit, leaves the
/// merge to a later memo shift: `main` stays at Gazette's own head, a
/// branch made for the merge is removed, and `main` is pushed as it stands.
/// What the push could not do is added to `problems`.
pub fn reconcile_and_push(
    craft: &Craft,
    paper: &Paper,
    config: &Config,
    date: &EditionDate,
    revision: &str,
    problems: &mut Vec<String>,
) -> Result<CraftPush> {
    let path = &craft.path;
    // A merge an interrupted push left in progress is ended first.
    git(path, &["reset", "--hard", "--quiet", "refs/heads/main"])?;
    let gazette = head(craft)?;
    if !descends(path, revision, &gazette)? {
        return Err(Error::new(format!(
            "main is at {gazette}, which does not descend from the memo shift's {revision}"
        )));
    }
    let push = |revision: String, landed: fn(String) -> CraftPush| match refused(paper.push("main"))
    {
        None => landed(revision),
        Some(reason) => CraftPush::Refused { revision, reason },
    };
    let pushed = |revision| CraftPush::Pushed { revision };
    let branch = unmerged_branch(date);
    let mut fetching = Vec::new();
    let tip = if fetch(path, config, &mut fetching) {
        // A head main already holds, such as one the day's start adopted,
        // has nothing to merge.
        let mut heads = Vec::new();
        for found in developer_heads(path)? {
            if !descends(path, &found, &gazette)? {
                heads.push(found);
            }
        }
        if heads.is_empty() {
            None
        } else {
            match newest(path, &heads)? {
                Some(tip) => Some(tip),
                None => {
                    let outcome = push(gazette, |revision| CraftPush::Diverged { revision });
                    announce(path, config, problems);
                    return Ok(outcome);
                }
            }
        }
    } else {
        problems.push(format!(
            "fetching failed, so the developers' craft is merged at a later memo shift: {}",
            fetching.join("; ")
        ));
        None
    };
    let merged = match tip {
        Some(tip) => match take(paper, path, &gazette, &tip, &branch) {
            Ok(()) => head(craft)?,
            Err(error) => {
                problems.push(format!(
                    "merging the developers' craft at {tip} failed, so it is merged at a later memo shift: {error}"
                ));
                git(path, &["reset", "--hard", "--quiet", &gazette])?;
                gazette
            }
        },
        None => gazette,
    };
    // A branch for this date holds a revision this day's merge did not keep,
    // also when an interrupted push made the merge.
    let outcome = if branch_exists(path, &branch)? {
        if let Some(reason) = refused(paper.push(&branch)) {
            problems.push(format!("pushing {branch} failed: {reason}"));
        }
        if let CraftPush::Refused { reason, .. } = push(merged.clone(), pushed) {
            problems.push(format!("pushing main at {merged} failed: {reason}"));
        }
        CraftPush::Unmerged {
            branch,
            revision: merged,
        }
    } else {
        push(merged, pushed)
    };
    announce(path, config, problems);
    Ok(outcome)
}

/// Takes the developers' `tip` into `main` at `gazette`: a fast-forward
/// when `main` holds nothing they lack, else a signed merge. A merge that
/// conflicts keeps `gazette` on `branch` and is made again with the
/// developers' side winning. A merge that fails removes the branch.
fn take(paper: &Paper, path: &Path, gazette: &str, tip: &str, branch: &str) -> Result<()> {
    if descends(path, gazette, tip)? {
        git(path, &["merge", "--quiet", "--ff-only", tip])?;
    } else if !merge(paper, path, tip, &[])? {
        // The branch exists before main moves, so a push interrupted after
        // the merge still finds it.
        git(path, &["branch", "--force", branch, gazette])?;
        if let Err(error) = merge_theirs(paper, path, gazette, tip) {
            let _ = git(path, &["branch", "--quiet", "-D", branch]);
            return Err(error);
        }
    }
    Ok(())
}

/// Merges `tip` into `main` at `gazette` with the developers' side winning
/// each conflicting hunk. A conflict no hunk resolves, such as a file one
/// side deleted, takes the developers' tree whole in a merge commit with
/// both parents.
fn merge_theirs(paper: &Paper, path: &Path, gazette: &str, tip: &str) -> Result<()> {
    if merge(paper, path, tip, &["-X", "theirs"])? {
        return Ok(());
    }
    let tree = line(git(path, &["rev-parse", &format!("{tip}^{{tree}}")])?);
    let commit = paper.commit_tree(&tree, &[gazette, tip], &format!("{MERGE}\n"))?;
    git(path, &["update-ref", "refs/heads/main", &commit, gazette])?;
    git(path, &["reset", "--hard", "--quiet", "refs/heads/main"])?;
    Ok(())
}

/// Merges `tip` into `main` with `options`, in a commit signed with
/// Gazette's key. Returns whether it merged; one that conflicts is ended,
/// leaving `main` where it was.
fn merge(paper: &Paper, path: &Path, tip: &str, options: &[&str]) -> Result<bool> {
    let mut args = vec!["merge", "--quiet", "--no-ff", "--no-edit", "--gpg-sign"];
    args.extend_from_slice(options);
    args.extend(["-m", MERGE, tip]);
    let merged = paper.git_signed(&args)?;
    if merged.status.success() {
        return Ok(true);
    }
    let conflicted = git(path, &["rev-parse", "--verify", "--quiet", "MERGE_HEAD"]).is_ok();
    if !conflicted {
        return Err(Error::new(format!(
            "git merge {tip} in {}: {}",
            path.display(),
            String::from_utf8_lossy(&merged.stderr).trim()
        )));
    }
    git(path, &["merge", "--abort"])?;
    Ok(false)
}

fn branch_exists(path: &Path, branch: &str) -> Result<bool> {
    let reference = format!("refs/heads/{branch}");
    Ok(!git(path, &["for-each-ref", &reference])?.is_empty())
}

/// Why a push did not land, when it did not.
fn refused(push: Result<Push>) -> Option<String> {
    match push {
        Ok(Push::Pushed) => None,
        Ok(Push::Rejected(reason)) => Some(reason),
        Err(error) => Some(error.to_string()),
    }
}

/// Announces the checkout's refs to the network.
fn announce(path: &Path, config: &Config, problems: &mut Vec<String>) {
    let sync = crate::git::rad()
        .args(["sync", "--announce", "--timeout", "60s"])
        .current_dir(path)
        .env("RAD_HOME", &config.rad_home)
        .env("SSH_AUTH_SOCK", &config.agent)
        .output();
    match sync {
        Ok(output) if output.status.success() => {}
        Ok(output) => problems.push(format!(
            "rad sync --announce failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        )),
        Err(error) => problems.push(format!("rad cannot be started: {error}")),
    }
}

/// The newest revision of the craft a merge did not keep: its branch and
/// the diff from `main` to it in the files Gazette's own commits on it
/// changed, those the developers' heads do not hold.
pub fn unmerged_revision(craft: &Craft) -> Result<Option<(String, String)>> {
    if craft.layout == Layout::Nested {
        return Ok(None);
    }
    let path = &craft.path;
    // Ref names hold no newline, and the dates in them sort as they fall.
    let branches = line(git(
        path,
        &[
            "for-each-ref",
            "--format=%(refname:lstrip=2)",
            "--sort=-refname",
            "refs/heads/unmerged/",
        ],
    )?);
    let Some(branch) = branches.lines().next().map(String::from) else {
        return Ok(None);
    };
    let reference = format!("refs/heads/{branch}");
    let mut log = vec![
        "log",
        "--no-merges",
        "--format=",
        "--name-only",
        "-z",
        reference.as_str(),
        "--not",
    ];
    let heads = developer_heads(path)?;
    log.extend(heads.iter().map(String::as_str));
    let changed: BTreeSet<String> = names(path, &log)?
        .into_iter()
        .map(|name| name.trim_start_matches('\n').to_string())
        .filter(|name| !name.is_empty())
        .collect();
    if changed.is_empty() {
        return Ok(Some((branch, String::new())));
    }
    let mut diff = vec![
        "diff",
        "--no-color",
        "--no-ext-diff",
        "refs/heads/main",
        reference.as_str(),
        "--",
    ];
    let pathspecs: Vec<String> = changed
        .iter()
        .map(|file| format!(":(literal){file}"))
        .collect();
    diff.extend(pathspecs.iter().map(String::as_str));
    let diff = git(path, &diff)?;
    Ok(Some((branch, String::from_utf8_lossy(&diff).into_owned())))
}

/// Deletes an unmerged revision's branch on the node, where the node holds
/// it, then in the checkout, so a deletion the node refused is tried again
/// after the next shift.
pub fn drop_unmerged(craft: &Craft, paper: &Paper, branch: &str) -> Result<()> {
    paper.delete(branch)?;
    if branch_exists(&craft.path, branch)? {
        git(&craft.path, &["branch", "--quiet", "-D", branch])?;
    }
    Ok(())
}

/// Whether `commit` is `ancestor` or descends from it.
fn descends(path: &Path, ancestor: &str, commit: &str) -> Result<bool> {
    let output = git_output(
        path,
        &["merge-base", "--is-ancestor", ancestor, commit],
        &[],
        None,
    )?;
    match output.status.code() {
        Some(0) => Ok(true),
        Some(1) => Ok(false),
        _ => Err(Error::new(format!(
            "git merge-base --is-ancestor {ancestor} {commit} in {}: {}",
            path.display(),
            String::from_utf8_lossy(&output.stderr).trim()
        ))),
    }
}

/// Restores the craft repository to `main` at `base`, checked out with a
/// clean worktree, and reports whether there was anything to discard: a
/// commit after `base`, another branch checked out, an uncommitted change or
/// an untracked file.
pub(crate) fn restore(craft: &Craft, base: &str) -> Result<bool> {
    let checked_out = git(&craft.path, &["symbolic-ref", "--quiet", "HEAD"])
        .map(line)
        .unwrap_or_default();
    let at_base = checked_out == "refs/heads/main"
        && head(craft)? == base
        && git(&craft.path, &["status", "--porcelain", "--ignored"])?.is_empty();
    if at_base {
        return Ok(false);
    }
    git(
        &craft.path,
        &["checkout", "--quiet", "--force", "-B", "main", base],
    )?;
    git(&craft.path, &["clean", "--quiet", "-d", "-f", "-f", "-x"])?;
    Ok(true)
}

/// Refuses uncommitted changes to the craft worktree.
pub(crate) fn require_clean(craft: &Craft) -> Result<()> {
    if !git(&craft.path, &["status", "--porcelain"])?.is_empty() {
        return Err(Error::new(
            "the craft worktree has uncommitted changes; its committed HEAD stays authoritative",
        ));
    }
    Ok(())
}

/// Commits the memo, the reader page and the skill files at `HEAD` as one
/// commit, or rematerializes them when `HEAD` already holds every proposal.
/// A skill filed as `skills/<role>/<name>/SKILL.md` is committed at the
/// craft layout's path for it. A checkout's commit is signed through
/// Gazette's agent by `paper`, its clone; the newsroom's own craft commits
/// unsigned. Git's ref update is the authority: the commit lands only if
/// `main` still names the parent it was built on.
pub fn apply(craft: &Craft, paper: Option<&Paper>, proposals: &Proposals) -> Result<bool> {
    match (craft.layout, paper) {
        (Layout::Nested, _) => commit_proposals(craft, proposals, |tree, parent, message| {
            Ok(line(git(
                &craft.path,
                &["commit-tree", tree, "-p", parent, "-m", message],
            )?))
        }),
        (Layout::Plugin, Some(paper)) => {
            commit_proposals(craft, proposals, |tree, parent, message| {
                paper.commit_tree(tree, &[parent], &format!("{message}\n"))
            })
        }
        (Layout::Plugin, None) => Err(Error::new(
            "a revision of the craft checkout is signed through Gazette's clone of it, and none is open",
        )),
    }
}

/// `apply` with the commit of a tree on a parent made by `commit_tree`.
fn commit_proposals(
    craft: &Craft,
    proposals: &Proposals,
    commit_tree: impl FnOnce(&str, &str, &str) -> Result<String>,
) -> Result<bool> {
    let repository = &craft.path;
    let mut contents = BTreeMap::new();
    if let Some((date, path)) = &proposals.memo {
        let text = handover::prose(path, "the memo").map_err(Error::new)?;
        contents.insert(format!("memos/{date}.md"), text.into_bytes());
    }
    if let Some(path) = &proposals.reader {
        let text = handover::prose(path, "the reader page").map_err(Error::new)?;
        contents.insert("reader.md".to_string(), text.into_bytes());
    }
    for ((role, name), path) in &proposals.skills {
        let file = craft.skill_file(*role, name);
        let text = handover::prose(path, &file).map_err(Error::new)?;
        contents.insert(file, text.into_bytes());
    }
    if contents.is_empty() {
        return Ok(false);
    }
    let files = names(repository, &["ls-tree", "-r", "-z", "--name-only", "HEAD"])?;
    let files: BTreeSet<&str> = files.iter().map(String::as_str).collect();
    let mut at_head = true;
    for (file, bytes) in &contents {
        at_head &= files.contains(file.as_str())
            && git(repository, &["show", &format!("HEAD:{file}")])? == *bytes;
    }
    if at_head {
        materialize(repository, contents.keys().cloned())?;
        return Ok(false);
    }
    require_clean(craft)?;
    let parent = line(git(repository, &["rev-parse", "HEAD"])?);
    let index = tempfile::tempdir().context(|| "cannot create a private index".to_string())?;
    let index_file = index.path().join("index");
    let env = [("GIT_INDEX_FILE", index_file.as_os_str())];
    git_with(repository, &["read-tree", "HEAD"], &env, None)?;
    for (file, bytes) in &contents {
        let blob = line(git_with(
            repository,
            &["hash-object", "-w", "--stdin"],
            &[],
            Some(bytes),
        )?);
        let entry = format!("100644,{blob},{file}");
        git_with(
            repository,
            &["update-index", "--add", "--cacheinfo", &entry],
            &env,
            None,
        )?;
    }
    let tree = line(git_with(repository, &["write-tree"], &env, None)?);
    let commit = commit_tree(&tree, &parent, &message(craft, proposals, &files))?;
    git(
        repository,
        &["update-ref", "refs/heads/main", &commit, &parent],
    )?;
    materialize(repository, contents.keys().cloned())?;
    Ok(true)
}

fn line(bytes: Vec<u8>) -> String {
    String::from_utf8_lossy(&bytes).trim().to_string()
}

/// One plain line for the commit: the memo alone, one skill with or without
/// the memo, the reader page alone, or newsroom craft for anything else.
fn message(craft: &Craft, proposals: &Proposals, files: &BTreeSet<&str>) -> String {
    let skill = match (proposals.skills.len(), proposals.skills.keys().next()) {
        (1, Some(only)) => Some(only),
        _ => None,
    };
    match (&proposals.memo, &proposals.reader, skill) {
        (Some((date, _)), None, None) if proposals.skills.is_empty() => {
            format!("File the memo for {date}")
        }
        (_, None, Some((role, name))) => {
            let file = craft.skill_file(*role, name);
            let action = if files.contains(file.as_str()) {
                "Revise"
            } else {
                "Add"
            };
            format!("{action} {} {name} skill", role.possessive())
        }
        (None, Some(_), None) if proposals.skills.is_empty() => "Revise the reader page".into(),
        _ => "Revise newsroom craft".into(),
    }
}

/// Writes each file from `HEAD` and refreshes the index.
fn materialize(craft: &Path, files: impl Iterator<Item = String>) -> Result<()> {
    for file in files {
        let bytes = git(craft, &["show", &format!("HEAD:{file}")])?;
        let store = crate::store::Store::new(craft);
        store.replace(&crate::store::Ref::new(file)?, &bytes)?;
    }
    git(craft, &["read-tree", "HEAD"])?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn newsroom() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir(dir.path().join("craft")).unwrap();
        seed(&dir.path().join("craft")).unwrap();
        dir
    }

    fn log(root: &Path) -> Vec<String> {
        let bytes = git(&root.join("craft"), &["log", "--format=%s"]).unwrap();
        String::from_utf8(bytes)
            .unwrap()
            .lines()
            .map(String::from)
            .collect()
    }

    fn nested(root: &Path) -> Craft {
        Craft {
            path: root.join("craft"),
            layout: Layout::Nested,
        }
    }

    fn skills(root: &Path, role: Role) -> Result<Vec<Skill>> {
        nested(root).at(None).skills(role)
    }

    fn reader(root: &Path) -> Result<String> {
        nested(root).at(None).reader()
    }

    fn memo_before(root: &Path, date: &EditionDate) -> Result<Option<String>> {
        nested(root).at(None).nested_memo_before(date)
    }

    fn apply(root: &Path, proposals: &Proposals) -> Result<bool> {
        super::apply(&nested(root), None, proposals)
    }

    /// Commits a checkout's proposals unsigned, as a test without Gazette's
    /// agent can.
    fn apply_unsigned(craft: &Craft, proposals: &Proposals) -> Result<bool> {
        commit_proposals(craft, proposals, |tree, parent, message| {
            Ok(line(git(
                craft.path(),
                &["commit-tree", tree, "-p", parent, "-m", message],
            )?))
        })
    }

    fn configured(craft: Option<PathBuf>) -> Config {
        Config {
            seed_url: "https://seed.example.invalid".into(),
            node_id: "z6Mkseed".into(),
            site_url: "https://site.example.invalid".into(),
            rad_home: "/radicle".into(),
            public_key: "did:key:z6Mkgazette".into(),
            alias: "Gazette".into(),
            newsroom: "/newsroom".into(),
            public_base_url: "https://gazette.example.invalid".into(),
            record: "/record".into(),
            agent: "/agent/sock".into(),
            trial: false,
            craft,
        }
    }

    /// A checkout laid out as a plugin: the charter, the reader page, the
    /// interview brief, a desk exercise and the observer's and desk's skills.
    fn checkout() -> (tempfile::TempDir, Craft) {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("gazette-craft");
        let files = [
            ("charter.md", "# Charter\n\nA checkout's charter.\n"),
            ("reader.md", "# The reader\n\nA checkout's reader.\n"),
            ("interview.md", "Answer from the checkout.\n"),
            ("exercises/desk/quiet/budget.md", "A quiet budget.\n"),
            ("exercises/desk/quiet/sources/note.md", "A note.\n"),
            (
                "skills/observer/SKILL.md",
                "---\nname: observer\ndescription: Read at the start of the shift.\n---\n\n# Shift\n\nWalk the forge.\n",
            ),
            (
                "skills/observer-walk/SKILL.md",
                "---\nname: observer-walk\ndescription: Read when walking.\n---\n\n# Walk\n\nWalk slowly.\n",
            ),
            (
                "skills/observer-count/SKILL.md",
                "---\nname: observer-count\ndescription: Read when counting.\n---\n\n# Count\n\nCount twice.\n",
            ),
            (
                "skills/desk/SKILL.md",
                "---\nname: desk\ndescription: Read at the start of the desk's shift.\n---\n\n# Desk\n\nChoose.\n",
            ),
        ];
        for (file, text) in files {
            let file = path.join(file);
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(file, text).unwrap();
        }
        git(&path, &["init", "--quiet", "-b", "main"]).unwrap();
        git(&path, &["add", "--all"]).unwrap();
        git(&path, &["commit", "--quiet", "-m", "Founding craft"]).unwrap();
        git(&path, &["remote", "add", "rad", "rad://zFixtureCraft"]).unwrap();
        let craft = Craft::open(&configured(Some(path)), Path::new("/newsroom")).unwrap();
        (dir, craft)
    }

    fn commit(craft: &Craft, file: &str, text: &str) -> String {
        let path = craft.path().join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
        git(craft.path(), &["add", "--", file]).unwrap();
        git(
            craft.path(),
            &["commit", "--quiet", "-m", "Change the craft"],
        )
        .unwrap();
        head(craft).unwrap()
    }

    #[test]
    fn without_a_configured_checkout_the_newsroom_keeps_its_own_craft() {
        let craft = Craft::open(&configured(None), Path::new("/newsroom")).unwrap();
        assert_eq!(craft.path(), Path::new("/newsroom/craft"));
        assert_eq!(craft.layout(), Layout::Nested);
        assert!(!craft.is_checkout());
        let root = newsroom();
        let at = nested(root.path());
        let at = at.at(None);
        assert_eq!(at.charter().unwrap(), doctrine::CHARTER);
        assert_eq!(at.interview_brief().unwrap(), doctrine::INTERVIEW_BRIEF);
        assert_eq!(at.exercise("quiet", root.path()).unwrap(), None);
    }

    #[test]
    fn a_configured_checkout_that_is_no_repository_with_main_is_refused_by_its_path() {
        let dir = tempfile::tempdir().unwrap();
        let plain = dir.path().join("plain");
        fs::create_dir(&plain).unwrap();
        let unborn = dir.path().join("unborn");
        fs::create_dir(&unborn).unwrap();
        git(&unborn, &["init", "--quiet", "-b", "main"]).unwrap();
        let (_held, craft) = checkout();
        let inner = craft.path().join("skills");
        for path in [dir.path().join("absent"), plain, unborn, inner] {
            let error = Craft::open(&configured(Some(path.clone())), Path::new("/newsroom"))
                .unwrap_err()
                .to_string();
            assert_eq!(
                error,
                format!(
                    "the craft checkout {} is not a Git repository with a main branch",
                    path.display()
                )
            );
        }
        assert!(craft.is_checkout());
        assert_eq!(craft.layout(), Layout::Plugin);
    }

    #[test]
    fn a_checkout_supplies_the_charter_reader_brief_and_skills_without_frontmatter() {
        let (_dir, craft) = checkout();
        let at = craft.at(None);
        assert_eq!(
            at.charter().unwrap(),
            "# Charter\n\nA checkout's charter.\n"
        );
        assert_eq!(
            at.reader().unwrap(),
            "# The reader\n\nA checkout's reader.\n"
        );
        assert_eq!(at.interview_brief().unwrap(), "Answer from the checkout.\n");
        let found = at.skills(Role::Observer).unwrap();
        assert_eq!(
            found
                .iter()
                .map(|skill| (
                    skill.name.as_str(),
                    skill.description.as_str(),
                    skill.text.as_str()
                ))
                .collect::<Vec<_>>(),
            [
                (
                    "shift",
                    "Read at the start of the shift.",
                    "\n# Shift\n\nWalk the forge.\n"
                ),
                (
                    "count",
                    "Read when counting.",
                    "\n# Count\n\nCount twice.\n"
                ),
                ("walk", "Read when walking.", "\n# Walk\n\nWalk slowly.\n"),
            ]
        );
        assert_eq!(found[0].path, craft.path().join("skills/observer/SKILL.md"));
        assert_eq!(
            found[2].path,
            craft.path().join("skills/observer-walk/SKILL.md")
        );
        assert_eq!(at.skills(Role::Desk).unwrap().len(), 1);
        assert!(at.skills(Role::Writer).unwrap().is_empty());
    }

    #[test]
    fn the_newsrooms_own_craft_is_read_at_head_and_a_checkout_at_main() {
        let root = newsroom();
        let craft = root.path().join("craft");
        git(&craft, &["checkout", "--quiet", "-b", "elsewhere"]).unwrap();
        fs::write(craft.join("reader.md"), "# The reader\n\nAt HEAD.\n").unwrap();
        git(&craft, &["commit", "--quiet", "--all", "-m", "Move HEAD"]).unwrap();
        assert_eq!(reader(root.path()).unwrap(), "# The reader\n\nAt HEAD.\n");
        assert_eq!(
            nested(root.path())
                .at(Some("refs/heads/main"))
                .reader()
                .unwrap(),
            doctrine::READER
        );

        let (_dir, checkout) = checkout();
        git(checkout.path(), &["checkout", "--quiet", "-b", "elsewhere"]).unwrap();
        commit(&checkout, "reader.md", "# The reader\n\nAt HEAD.\n");
        assert_eq!(
            checkout.at(None).reader().unwrap(),
            "# The reader\n\nA checkout's reader.\n"
        );
    }

    #[test]
    fn a_checkout_whose_git_metadata_lies_outside_it_is_refused_by_its_path() {
        let (dir, craft) = checkout();
        let linked = dir.path().join("linked");
        git(
            craft.path(),
            &[
                "worktree",
                "add",
                "--quiet",
                "-b",
                "linked",
                linked.to_str().unwrap(),
            ],
        )
        .unwrap();
        let separate = dir.path().join("separate");
        fs::create_dir(&separate).unwrap();
        git(
            &separate,
            &[
                "init",
                "--quiet",
                "-b",
                "main",
                "--separate-git-dir",
                dir.path().join("separate.git").to_str().unwrap(),
            ],
        )
        .unwrap();
        fs::write(separate.join("reader.md"), "A reader.\n").unwrap();
        git(&separate, &["add", "reader.md"]).unwrap();
        git(&separate, &["commit", "--quiet", "-m", "Founding craft"]).unwrap();
        for path in [linked, separate] {
            let error = Craft::open(&configured(Some(path.clone())), Path::new("/newsroom"))
                .unwrap_err()
                .to_string();
            assert_eq!(
                error,
                format!(
                    "the craft checkout {} keeps its Git metadata outside it; clone gazette-craft there with its own .git directory",
                    path.display()
                )
            );
        }
    }

    #[test]
    fn a_checkout_without_a_rad_remote_is_refused_by_its_path() {
        let (dir, craft) = checkout();
        let plain = dir.path().join("plain");
        git(
            dir.path(),
            &[
                "clone",
                "--quiet",
                craft.path().to_str().unwrap(),
                plain.to_str().unwrap(),
            ],
        )
        .unwrap();
        let error = Craft::open(&configured(Some(plain.clone())), Path::new("/newsroom"))
            .unwrap_err()
            .to_string();
        assert_eq!(
            error,
            format!(
                "the craft checkout {} has no rad remote; clone gazette-craft there with rad clone",
                plain.display()
            )
        );
    }

    #[test]
    fn every_read_uses_the_commit_the_day_names() {
        let (_dir, craft) = checkout();
        let founding = head(&craft).unwrap();
        fs::write(craft.path().join("reader.md"), "Uncommitted.\n").unwrap();
        assert_eq!(
            craft.at(None).reader().unwrap(),
            "# The reader\n\nA checkout's reader.\n"
        );
        let later = commit(&craft, "reader.md", "# The reader\n\nLater.\n");
        assert_eq!(craft.at(None).reader().unwrap(), "# The reader\n\nLater.\n");
        assert_eq!(
            craft.at(Some(&later)).reader().unwrap(),
            "# The reader\n\nLater.\n"
        );
        assert_eq!(
            craft.at(Some(&founding)).reader().unwrap(),
            "# The reader\n\nA checkout's reader.\n"
        );
    }

    #[test]
    fn a_checkout_skill_without_frontmatter_naming_and_describing_it_is_refused() {
        for (text, problem) in [
            ("# Walk\n\nWalk slowly.\n", "does not open with frontmatter"),
            (
                "---\nname: observer-walk\n---\n\nWalk slowly.\n",
                "has no description in its frontmatter",
            ),
            (
                "---\nname: observer-walk\ndescription: \n---\n\nWalk slowly.\n",
                "has no description in its frontmatter",
            ),
            (
                "---\ndescription: Read when walking.\n---\n\nWalk slowly.\n",
                "needs frontmatter with name and description",
            ),
        ] {
            let (_dir, craft) = checkout();
            commit(&craft, "skills/observer-walk/SKILL.md", text);
            let error = craft
                .at(None)
                .skills(Role::Observer)
                .unwrap_err()
                .to_string();
            assert_eq!(error, format!("skills/observer-walk/SKILL.md {problem}"));
            assert!(craft.at(None).skills(Role::Desk).is_ok());
        }
    }

    #[test]
    fn a_checkout_writes_out_a_desk_exercise_it_names() {
        let (dir, craft) = checkout();
        let into = dir.path().join("out/exercise");
        assert_eq!(
            craft.at(None).exercise("quiet", &into).unwrap(),
            Some(into.clone())
        );
        assert_eq!(
            fs::read_to_string(into.join("budget.md")).unwrap(),
            "A quiet budget.\n"
        );
        assert_eq!(
            fs::read_to_string(into.join("sources/note.md")).unwrap(),
            "A note.\n"
        );
        for name in ["absent", "../quiet", "Quiet", ""] {
            let error = craft
                .at(None)
                .exercise(name, &dir.path().join("other"))
                .unwrap_err()
                .to_string();
            assert!(
                error.starts_with(&format!("the craft has no desk exercise {name};")),
                "{error}"
            );
        }
        assert!(!dir.path().join("other").exists());
    }

    #[test]
    fn a_skill_filed_for_a_checkout_is_committed_at_its_plugin_path() {
        for (name, file, message) in [
            (
                "shift",
                "skills/observer/SKILL.md",
                "Revise the observer's shift skill",
            ),
            (
                "walk",
                "skills/observer-walk/SKILL.md",
                "Revise the observer's walk skill",
            ),
            (
                "newsrack",
                "skills/observer-newsrack/SKILL.md",
                "Add the observer's newsrack skill",
            ),
        ] {
            let (dir, craft) = checkout();
            let text =
                format!("---\nname: observer-{name}\ndescription: Learned.\n---\n\nA lesson.\n");
            let proposals = Proposals {
                skills: one_skill(dir.path(), Role::Observer, name, &text),
                ..Proposals::default()
            };
            assert!(apply_unsigned(&craft, &proposals).unwrap());
            assert!(
                super::apply(&craft, None, &proposals)
                    .unwrap_err()
                    .to_string()
                    .contains("signed through Gazette's clone")
            );
            assert_eq!(fs::read_to_string(craft.path().join(file)).unwrap(), text);
            assert!(
                !craft
                    .path()
                    .join(format!("skills/observer/{name}"))
                    .exists()
            );
            let subjects =
                String::from_utf8(git(craft.path(), &["log", "--format=%s"]).unwrap()).unwrap();
            assert_eq!(
                subjects.lines().collect::<Vec<_>>(),
                [message, "Founding craft"]
            );
            let learned = craft.at(None).skills(Role::Observer).unwrap();
            let learned = learned.iter().find(|skill| skill.name == name).unwrap();
            assert_eq!(learned.text, "\nA lesson.\n");
        }
    }

    fn proposal(dir: &Path, name: &str, text: &str) -> PathBuf {
        let path = dir.join(name);
        fs::write(&path, text).unwrap();
        path
    }

    fn date(value: &str) -> EditionDate {
        value.parse().unwrap()
    }

    fn one_skill(
        root: &Path,
        role: Role,
        name: &str,
        text: &str,
    ) -> BTreeMap<(Role, String), PathBuf> {
        BTreeMap::from([((role, name.to_string()), proposal(root, "skill.md", text))])
    }

    #[test]
    fn founding_commits_the_reader_page_and_every_roles_skills_with_the_shift_first() {
        let root = newsroom();
        let mut count = 0;
        for role in Role::ALL {
            let skills = skills(root.path(), role).unwrap();
            assert_eq!(skills[0].name, "shift", "{}", role.name());
            for (skill, (owner, name, text)) in skills.iter().zip(
                doctrine::SKILLS
                    .iter()
                    .filter(|(owner, _, _)| *owner == role),
            ) {
                assert_eq!(
                    (role, skill.name.as_str(), skill.text.as_str()),
                    (*owner, *name, *text)
                );
                assert_eq!(skill.description, doctrine::skill_description(text));
                assert!(
                    skill
                        .path
                        .ends_with(format!("craft/skills/{}/{name}/SKILL.md", role.name()))
                );
            }
            count += skills.len();
        }
        assert_eq!(count, doctrine::SKILLS.len());
        assert_eq!(
            skills(root.path(), Role::Observer).unwrap()[0].name,
            "shift"
        );
        assert_eq!(reader(root.path()).unwrap(), doctrine::READER);
        assert_eq!(log(root.path()), ["Founding craft"]);
        assert!(
            git(&root.path().join("craft"), &["status", "--porcelain"])
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn yesterdays_memo_is_the_latest_dated_before_today() {
        let root = newsroom();
        assert_eq!(memo_before(root.path(), &date("2026-10-15")).unwrap(), None);
        for (day, text) in [
            ("2026-10-13", "Monday's memo.\n"),
            ("2026-10-14", "Tuesday's memo.\n"),
            ("2026-10-15", "Wednesday's memo.\n"),
        ] {
            let proposals = Proposals {
                memo: Some((date(day), proposal(root.path(), "memo.md", text))),
                ..Proposals::default()
            };
            assert!(apply(root.path(), &proposals).unwrap());
        }
        assert_eq!(
            memo_before(root.path(), &date("2026-10-15")).unwrap(),
            Some("Tuesday's memo.\n".to_string())
        );
        assert_eq!(
            memo_before(root.path(), &date("2026-10-20")).unwrap(),
            Some("Wednesday's memo.\n".to_string())
        );
        assert_eq!(memo_before(root.path(), &date("2026-10-13")).unwrap(), None);
    }

    #[test]
    fn a_memo_a_reader_page_and_a_skill_make_one_commit_with_a_plain_message() {
        let cases = [
            ("File the memo for 2026-10-15", true, false, None),
            (
                "Revise the observer's walk-the-beat skill",
                true,
                false,
                Some((Role::Observer, "walk-the-beat")),
            ),
            (
                "Add the desk's newsrack skill",
                false,
                false,
                Some((Role::Desk, "newsrack")),
            ),
            (
                "Revise the reader's editor's shift skill",
                false,
                false,
                Some((Role::ReadersEditor, "shift")),
            ),
            ("Revise the reader page", false, true, None),
            (
                "Revise newsroom craft",
                true,
                true,
                Some((Role::Writer, "write-tight")),
            ),
        ];
        for (message, memo, reader_page, skill) in cases {
            let root = newsroom();
            let dir = root.path();
            let proposals = Proposals {
                memo: memo.then(|| (date("2026-10-15"), proposal(dir, "memo.md", "A memo.\n"))),
                reader: reader_page
                    .then(|| proposal(dir, "reader.md", "# The reader\n\nA learned reader.\n")),
                skills: skill
                    .map(|(role, name)| one_skill(dir, role, name, "# Technique\n\nLearned.\n"))
                    .unwrap_or_default(),
            };
            assert!(apply(dir, &proposals).unwrap(), "{message}");
            assert_eq!(log(dir), [message, "Founding craft"]);
            assert!(!apply(dir, &proposals).unwrap(), "{message}");
            assert_eq!(log(dir).len(), 2, "{message}");
            if reader_page {
                assert_eq!(reader(dir).unwrap(), "# The reader\n\nA learned reader.\n");
            }
            if memo {
                assert_eq!(
                    memo_before(dir, &date("2026-10-16")).unwrap().as_deref(),
                    Some("A memo.\n")
                );
            }
        }
        let root = newsroom();
        let dir = root.path();
        let mut skills = one_skill(dir, Role::Writer, "write-tight", "# Tight\n\nLearned.\n");
        skills.insert(
            (Role::Desk, "newsrack".into()),
            proposal(dir, "other.md", "# Newsrack\n\nLearned.\n"),
        );
        let two = Proposals {
            skills,
            ..Proposals::default()
        };
        assert!(apply(dir, &two).unwrap());
        assert_eq!(log(dir), ["Revise newsroom craft", "Founding craft"]);
    }

    #[test]
    fn skills_are_revised_or_added_and_rematerialized_without_another_commit() {
        for (name, message) in [
            ("walk-the-beat", "Revise the observer's walk-the-beat skill"),
            ("newsrack", "Add the observer's newsrack skill"),
        ] {
            let root = newsroom();
            let replacement = "# Technique\n\nA learned technique.\n";
            let proposals = Proposals {
                skills: one_skill(root.path(), Role::Observer, name, replacement),
                ..Proposals::default()
            };
            assert!(apply(root.path(), &proposals).unwrap());
            assert_eq!(log(root.path()), [message, "Founding craft"]);
            let file = root
                .path()
                .join(format!("craft/skills/observer/{name}/SKILL.md"));
            assert_eq!(fs::read_to_string(&file).unwrap(), replacement);
            fs::remove_file(&file).unwrap();
            assert!(!apply(root.path(), &proposals).unwrap());
            assert_eq!(fs::read_to_string(file).unwrap(), replacement);
            assert_eq!(log(root.path()).len(), 2);
            assert!(
                git(&root.path().join("craft"), &["status", "--porcelain"])
                    .unwrap()
                    .is_empty()
            );
            let found = skills(root.path(), Role::Observer).unwrap();
            assert_eq!(found[0].name, "shift");
            let learned = found.iter().find(|skill| skill.name == name).unwrap();
            assert_eq!(learned.description, "A learned technique.");
        }
    }

    #[test]
    fn skills_are_listed_from_committed_head_with_the_shift_first() {
        let root = newsroom();
        let craft = root.path().join("craft");
        fs::create_dir_all(craft.join("skills/writer/archive")).unwrap();
        fs::write(
            craft.join("skills/writer/archive/SKILL.md"),
            "# Archive\n\n  Follow the record.  \n\nRead the history.\n",
        )
        .unwrap();
        git(&craft, &["add", "skills/writer/archive/SKILL.md"]).unwrap();
        git(
            &craft,
            &["commit", "--quiet", "-m", "Keep the archive technique"],
        )
        .unwrap();
        fs::write(
            craft.join("skills/writer/archive/SKILL.md"),
            "Uncommitted text.",
        )
        .unwrap();
        fs::create_dir_all(craft.join("skills/writer/uncommitted")).unwrap();
        fs::write(
            craft.join("skills/writer/uncommitted/SKILL.md"),
            "Uncommitted skill.",
        )
        .unwrap();

        let found = skills(root.path(), Role::Writer).unwrap();
        assert_eq!(
            found
                .iter()
                .map(|skill| skill.name.as_str())
                .collect::<Vec<_>>(),
            [
                "shift",
                "archive",
                "say-what-it-is",
                "use-the-page",
                "write-a-brief",
                "write-tight"
            ]
        );
        assert_eq!(found[1].description, "Follow the record.");
        assert_eq!(found[1].path, craft.join("skills/writer/archive/SKILL.md"));
        assert!(found[1].text.contains("Read the history."));
    }

    #[test]
    fn skill_names_preserve_characters_git_quotes() {
        let root = newsroom();
        let craft = root.path().join("craft");
        git(&craft, &["config", "core.quotePath", "true"]).unwrap();
        for name in ["résumé", "line\nbreak"] {
            let directory = craft.join("skills/standards").join(name);
            fs::create_dir_all(&directory).unwrap();
            fs::write(
                directory.join("SKILL.md"),
                "# Technique\n\nRead the record.\n",
            )
            .unwrap();
        }
        git(&craft, &["add", "skills"]).unwrap();
        git(
            &craft,
            &["commit", "--quiet", "-m", "Keep checking techniques"],
        )
        .unwrap();

        let found = skills(root.path(), Role::Standards).unwrap();
        assert_eq!(
            found
                .iter()
                .map(|skill| skill.name.as_str())
                .collect::<Vec<_>>(),
            ["shift", "check-the-facts", "line\nbreak", "résumé"]
        );
        for skill in &found[2..] {
            assert_eq!(skill.description, "Read the record.");
            assert_eq!(
                skill.path,
                craft
                    .join("skills/standards")
                    .join(&skill.name)
                    .join("SKILL.md")
            );
        }
    }

    #[test]
    fn a_role_without_skills_has_an_empty_listing() {
        let root = newsroom();
        let craft = root.path().join("craft");
        git(&craft, &["rm", "-r", "--quiet", "skills/writer"]).unwrap();
        git(
            &craft,
            &["commit", "--quiet", "-m", "Keep no writer skills"],
        )
        .unwrap();
        assert!(skills(root.path(), Role::Writer).unwrap().is_empty());
        assert!(!skills(root.path(), Role::Desk).unwrap().is_empty());
    }

    #[test]
    fn materialize_restores_skill_files_from_head() {
        let root = newsroom();
        let craft = root.path().join("craft");
        fs::remove_dir_all(craft.join("skills")).unwrap();
        materialize(
            &craft,
            ["skills/observer/shift/SKILL.md".to_string()].into_iter(),
        )
        .unwrap();
        assert_eq!(
            fs::read_to_string(craft.join("skills/observer/shift/SKILL.md")).unwrap(),
            doctrine::SKILLS[0].2
        );
    }

    #[test]
    fn a_dirty_worktree_keeps_committed_head_authoritative() {
        let root = newsroom();
        fs::write(root.path().join("craft/reader.md"), "edited by hand\n").unwrap();
        let proposals = Proposals {
            skills: one_skill(
                root.path(),
                Role::Writer,
                "write-tight",
                "# W\n\nLearned.\n",
            ),
            ..Proposals::default()
        };
        let error = apply(root.path(), &proposals).unwrap_err().to_string();
        assert!(error.contains("uncommitted"), "{error}");
        assert_eq!(log(root.path()).len(), 1);
    }

    #[test]
    fn a_proposal_that_is_not_prose_is_refused() {
        let root = newsroom();
        let path = root.path().join("bad.md");
        fs::write(&path, [0xff, 0xfe]).unwrap();
        let proposals = Proposals {
            reader: Some(path),
            ..Proposals::default()
        };
        assert!(
            apply(root.path(), &proposals)
                .unwrap_err()
                .to_string()
                .contains("UTF-8")
        );
        assert!(!apply(root.path(), &Proposals::default()).unwrap());
    }
}

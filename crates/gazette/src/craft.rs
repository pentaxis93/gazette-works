//! The craft in Git: a checkout of gazette-craft holding the charter, the
//! reader page, the interview brief, each role's skills and the desk's
//! exercises. The reader's editor's memos live in the paper's record.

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

/// The plugin's name for a role's skill, which is also its directory under
/// `skills/`: the role for its shift skill, `<role>-<name>` for a technique.
pub fn plugin_name(role: Role, name: &str) -> String {
    match name {
        "shift" => role.name().to_string(),
        _ => format!("{}-{name}", role.name()),
    }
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

/// The checkout of gazette-craft a newsroom runs from.
#[derive(Clone, Debug)]
pub struct Craft {
    path: PathBuf,
}

impl Craft {
    /// The checkout the configuration names. One that is not a Git
    /// repository with a `main` branch, whose `.git` is not a directory
    /// inside it, or that has no `rad` remote is an error naming the path:
    /// the roles' confinement keeps only the checkout's own tree read-only,
    /// so metadata elsewhere would be theirs to write, and a checkout is a
    /// Radicle clone of gazette-craft, through whose `rad` remote the works
    /// reaches the network.
    pub fn open(config: &Config) -> Result<Craft> {
        let path = &config.craft;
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
        Ok(Craft { path: path.clone() })
    }

    pub fn path(&self) -> &Path {
        &self.path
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

    /// The commit every read of this day uses: the recorded revision when
    /// the day has one, else the checkout's `main`.
    pub fn at(&self, revision: Option<&str>) -> CraftAt<'_> {
        CraftAt {
            craft: self,
            commit: revision.unwrap_or("refs/heads/main").to_string(),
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

    /// The charter.
    pub fn charter(&self) -> Result<String> {
        self.show("charter.md")
    }

    /// The reader page.
    pub fn reader(&self) -> Result<String> {
        self.show("reader.md")
    }

    /// The interview brief.
    pub fn interview_brief(&self) -> Result<String> {
        self.show("interview.md")
    }

    /// A role's skills, the shift first, then the rest by name. A skill
    /// enters the prompt without its frontmatter, which gives its
    /// description.
    pub fn skills(&self, role: Role) -> Result<Vec<Skill>> {
        let mut skills = Vec::new();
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
        skills.sort_by(|a, b| (a.name != "shift", &a.name).cmp(&(b.name != "shift", &b.name)));
        Ok(skills)
    }

    /// The latest memo the record holds dated before `date`.
    pub fn memo_before(&self, paper: &Paper, date: &EditionDate) -> Result<Option<String>> {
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

    /// Writes the desk exercise `name` into `into` and returns that
    /// directory.
    pub fn exercise(&self, name: &str, into: &Path) -> Result<PathBuf> {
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
        Ok(into.to_path_buf())
    }
}

/// What keeps a skill's frontmatter from naming and describing it.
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

/// What the reader's editor files for the craft.
#[derive(Debug, Default)]
pub struct Proposals {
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
/// `note`. A head that does not descend from main waits for the memo shift,
/// so that a merge's conflict never stands before the day's edition.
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

/// Where the memo shift left Gazette's `main`, and what of it reached the
/// network.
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
    /// A trial's main at this commit, left in its checkout; `branch` keeps
    /// Gazette's head from before a conflict's merge.
    Kept {
        revision: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        branch: Option<String>,
    },
}

/// The branch that keeps the revision of `date` the developers' side won
/// over in a conflict.
fn unmerged_branch(date: &EditionDate) -> String {
    format!("unmerged/{date}")
}

/// The subject of the signed merge of the developers' tip into Gazette's
/// `main`.
const MERGE: &str = "Merge the developers' craft";

/// Where the memo shift's reconciliation left Gazette's `main`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Reconciled {
    /// main at this commit, holding every developer head it could take.
    Main { revision: String },
    /// A conflict's merge the developers' side won; Gazette's head from
    /// before it kept at `branch`.
    Unmerged { branch: String, revision: String },
    /// The developers' heads descend from none of each other; main on
    /// Gazette's line.
    Diverged { revision: String },
}

impl Reconciled {
    /// The outcome of a trial, which keeps `main` in its checkout.
    pub fn kept(self) -> CraftPush {
        match self {
            Reconciled::Main { revision } | Reconciled::Diverged { revision } => CraftPush::Kept {
                revision,
                branch: None,
            },
            Reconciled::Unmerged { branch, revision } => CraftPush::Kept {
                revision,
                branch: Some(branch),
            },
        }
    }
}

/// Fetches every delegate's head and merges the developers' tip into `main`
/// when the developers moved, in the checkout alone. `revision` is
/// Gazette's `main` as the memo shift left it; `main` only ever moves
/// forward from it. The developers' tip is chosen among the heads `main`
/// does not already hold. A `main` with nothing the developers lack moves
/// forward to their tip. A merge that conflicts is made again with the
/// developers' side winning each conflicting hunk, and Gazette's head from
/// before it is kept on `unmerged/<date>`. A failed fetch, or a merge that
/// fails for another reason, such as histories with no common commit,
/// leaves the merge to a later memo shift: `main` stays at Gazette's own
/// head and a branch made for the merge is removed. What the reconciliation
/// could not do is added to `problems`.
pub fn reconcile(
    craft: &Craft,
    paper: &Paper,
    config: &Config,
    date: &EditionDate,
    revision: &str,
    problems: &mut Vec<String>,
) -> Result<Reconciled> {
    let path = &craft.path;
    // A merge an interrupted memo shift left in progress is ended first.
    git(path, &["reset", "--hard", "--quiet", "refs/heads/main"])?;
    let gazette = head(craft)?;
    if !descends(path, revision, &gazette)? {
        return Err(Error::new(format!(
            "main is at {gazette}, which does not descend from the memo shift's {revision}"
        )));
    }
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
                None => return Ok(Reconciled::Diverged { revision: gazette }),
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
    // also when an interrupted memo shift made the merge.
    Ok(if branch_exists(path, &branch)? {
        Reconciled::Unmerged {
            branch,
            revision: merged,
        }
    } else {
        Reconciled::Main { revision: merged }
    })
}

/// Pushes `main` as the reconciliation left it, after any `unmerged/<date>`
/// branch, and announces the checkout to the network. `main` only ever
/// moves forward, so every push fast-forwards Gazette's namespace. What the
/// push could not do is added to `problems`.
pub fn publish(
    craft: &Craft,
    paper: &Paper,
    config: &Config,
    reconciled: Reconciled,
    problems: &mut Vec<String>,
) -> CraftPush {
    let push = |revision: String, landed: fn(String) -> CraftPush| match refused(paper.push("main"))
    {
        None => landed(revision),
        Some(reason) => CraftPush::Refused { revision, reason },
    };
    let outcome = match reconciled {
        Reconciled::Main { revision } => push(revision, |revision| CraftPush::Pushed { revision }),
        Reconciled::Diverged { revision } => {
            push(revision, |revision| CraftPush::Diverged { revision })
        }
        Reconciled::Unmerged { branch, revision } => {
            if let Some(reason) = refused(paper.push(&branch)) {
                problems.push(format!("pushing {branch} failed: {reason}"));
            }
            if let Some(reason) = refused(paper.push("main")) {
                problems.push(format!("pushing main at {revision} failed: {reason}"));
            }
            CraftPush::Unmerged { branch, revision }
        }
    };
    announce(&craft.path, config, problems);
    outcome
}

/// Takes the developers' `tip` into `main` at `gazette`: a fast-forward
/// when `main` holds nothing they lack, else a signed merge. A merge that
/// conflicts keeps `gazette` on `branch` and is made again with the
/// developers' side winning. A merge that fails removes the branch.
fn take(paper: &Paper, path: &Path, gazette: &str, tip: &str, branch: &str) -> Result<()> {
    if descends(path, gazette, tip)? {
        git(path, &["merge", "--quiet", "--ff-only", tip])?;
    } else if !merge(paper, path, tip, &[])? {
        // The branch exists before main moves, so a memo shift interrupted
        // after the merge still finds it.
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

/// Deletes an unmerged revision's branch in the checkout.
pub fn drop_unmerged(craft: &Craft, branch: &str) -> Result<()> {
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

/// Commits the reader page and the skill files at `HEAD` as one commit, or
/// rematerializes them when `HEAD` already holds every proposal. A skill
/// filed as `skills/<role>/<name>/SKILL.md` is committed at the plugin's
/// path for it. The commit is signed through Gazette's agent by `paper`,
/// the checkout's clone. Git's ref update is the authority: the commit
/// lands only if `main` still names the parent it was built on.
pub fn apply(craft: &Craft, paper: &Paper, proposals: &Proposals) -> Result<bool> {
    commit_proposals(craft, proposals, |tree, parent, message| {
        paper.commit_tree(tree, &[parent], &format!("{message}\n"))
    })
}

/// `apply` with the commit of a tree on a parent made by `commit_tree`.
fn commit_proposals(
    craft: &Craft,
    proposals: &Proposals,
    commit_tree: impl FnOnce(&str, &str, &str) -> Result<String>,
) -> Result<bool> {
    let repository = &craft.path;
    let mut contents = BTreeMap::new();
    if let Some(path) = &proposals.reader {
        let text = handover::prose(path, "the reader page").map_err(Error::new)?;
        contents.insert("reader.md".to_string(), text.into_bytes());
    }
    for ((role, name), path) in &proposals.skills {
        let file = skill_file(*role, name);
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
    let commit = commit_tree(&tree, &parent, &message(proposals, &files))?;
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

/// The file holding a role's skill: `skills/<role>/SKILL.md` for the shift,
/// `skills/<role>-<name>/SKILL.md` for a technique.
fn skill_file(role: Role, name: &str) -> String {
    format!("skills/{}/SKILL.md", plugin_name(role, name))
}

/// One plain line for the commit: one skill, the reader page alone, or
/// newsroom craft for anything else.
fn message(proposals: &Proposals, files: &BTreeSet<&str>) -> String {
    let skill = match (proposals.skills.len(), proposals.skills.keys().next()) {
        (1, Some(only)) => Some(only),
        _ => None,
    };
    match (&proposals.reader, skill) {
        (None, Some((role, name))) => {
            let action = if files.contains(skill_file(*role, name).as_str()) {
                "Revise"
            } else {
                "Add"
            };
            format!("{action} {} {name} skill", role.possessive())
        }
        (Some(_), None) if proposals.skills.is_empty() => "Revise the reader page".into(),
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

    #[test]
    fn a_kept_outcome_reads_back_as_written_with_and_without_a_branch() {
        let plain = r#"{"kept":{"revision":"abc"}}"#;
        let kept: CraftPush = serde_json::from_str(plain).unwrap();
        assert_eq!(
            kept,
            CraftPush::Kept {
                revision: "abc".into(),
                branch: None
            }
        );
        assert_eq!(serde_json::to_string(&kept).unwrap(), plain);
        let branched = r#"{"kept":{"revision":"abc","branch":"unmerged/2026-10-15"}}"#;
        let kept: CraftPush = serde_json::from_str(branched).unwrap();
        assert_eq!(serde_json::to_string(&kept).unwrap(), branched);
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

    fn configured(craft: PathBuf) -> Config {
        Config {
            seed: crate::observe::SeedIdentity {
                base_url: "https://seed.example.invalid".into(),
                node_id: "z6Mkseed".into(),
            },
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
        let craft = Craft::open(&configured(path)).unwrap();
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
            let error = Craft::open(&configured(path.clone()))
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
    fn the_copy_desks_skills_are_its_own_and_none_of_the_desks() {
        let (_dir, craft) = checkout();
        for (plugin, file) in [
            ("desk-finish", "skills/desk-finish/SKILL.md"),
            ("copy-desk", "skills/copy-desk/SKILL.md"),
            ("copy-desk-link", "skills/copy-desk-link/SKILL.md"),
        ] {
            commit(
                &craft,
                file,
                &format!("---\nname: {plugin}\ndescription: Read it.\n---\n\n# Skill\n\nDo it.\n"),
            );
        }
        let at = craft.at(None);
        let names = |role| {
            at.skills(role)
                .unwrap()
                .into_iter()
                .map(|skill| skill.name)
                .collect::<Vec<_>>()
        };
        assert_eq!(names(Role::CopyDesk), ["shift", "link"]);
        let desk = names(Role::Desk);
        assert!(desk.contains(&"finish".to_string()), "{desk:?}");
        assert!(
            !desk
                .iter()
                .any(|name| name.contains("link") || name.contains("copy")),
            "{desk:?}"
        );
    }

    #[test]
    fn checkout_skill_names_preserve_characters_git_quotes() {
        let (_dir, craft) = checkout();
        git(craft.path(), &["config", "core.quotePath", "true"]).unwrap();
        for (name, plugin) in [
            ("résumé", "standards-résumé"),
            ("line\nbreak", "standards-line-break"),
        ] {
            commit(
                &craft,
                &format!("skills/standards-{name}/SKILL.md"),
                &format!(
                    "---\nname: {plugin}\ndescription: Read the record.\n---\n\n# Technique\n\nRead the record.\n"
                ),
            );
        }

        let found = craft.at(None).skills(Role::Standards).unwrap();
        assert_eq!(
            found
                .iter()
                .map(|skill| skill.name.as_str())
                .collect::<Vec<_>>(),
            ["line\nbreak", "résumé"]
        );
        for skill in found {
            assert_eq!(skill.description, "Read the record.");
            assert_eq!(
                skill.path,
                craft
                    .path()
                    .join(format!("skills/standards-{}/SKILL.md", skill.name))
            );
        }
    }

    #[test]
    fn a_checkout_is_read_at_main_wherever_its_head_is() {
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
            let error = Craft::open(&configured(path.clone()))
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
        let error = Craft::open(&configured(plain.clone()))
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
        assert_eq!(craft.at(None).exercise("quiet", &into).unwrap(), into);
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

    fn one_skill(
        root: &Path,
        role: Role,
        name: &str,
        text: &str,
    ) -> BTreeMap<(Role, String), PathBuf> {
        BTreeMap::from([((role, name.to_string()), proposal(root, "skill.md", text))])
    }

    fn log(craft: &Craft) -> Vec<String> {
        String::from_utf8(git(craft.path(), &["log", "--format=%s"]).unwrap())
            .unwrap()
            .lines()
            .map(String::from)
            .collect()
    }

    #[test]
    fn a_reader_page_and_skills_make_one_commit_with_a_plain_message() {
        let cases = [
            (
                "Revise the observer's walk skill",
                false,
                vec![(Role::Observer, "walk")],
            ),
            (
                "Add the desk's newsrack skill",
                false,
                vec![(Role::Desk, "newsrack")],
            ),
            ("Revise the reader page", true, vec![]),
            (
                "Revise newsroom craft",
                true,
                vec![(Role::Observer, "walk")],
            ),
            (
                "Revise newsroom craft",
                false,
                vec![(Role::Observer, "walk"), (Role::Desk, "newsrack")],
            ),
        ];
        for (message, reader_page, skills) in cases {
            let (dir, craft) = checkout();
            let mut filed = BTreeMap::new();
            for (role, name) in skills {
                let text = format!(
                    "---\nname: {}\ndescription: Learned.\n---\n\nA lesson.\n",
                    plugin_name(role, name)
                );
                filed.insert(
                    (role, name.to_string()),
                    proposal(dir.path(), &format!("{name}.md"), &text),
                );
            }
            let proposals = Proposals {
                reader: reader_page.then(|| {
                    proposal(
                        dir.path(),
                        "reader.md",
                        "# The reader\n\nA learned reader.\n",
                    )
                }),
                skills: filed,
            };
            assert!(apply_unsigned(&craft, &proposals).unwrap(), "{message}");
            assert_eq!(log(&craft), [message, "Founding craft"]);
            let revision = head(&craft).unwrap();
            let mut removed = Vec::new();
            if let Some(reader) = &proposals.reader {
                removed.push((craft.path().join("reader.md"), fs::read(reader).unwrap()));
            }
            for ((role, name), path) in &proposals.skills {
                removed.push((
                    craft.path().join(skill_file(*role, name)),
                    fs::read(path).unwrap(),
                ));
            }
            for (path, _) in &removed {
                fs::remove_file(path).unwrap();
            }
            assert!(!apply_unsigned(&craft, &proposals).unwrap(), "{message}");
            for (path, expected) in removed {
                assert_eq!(fs::read(path).unwrap(), expected, "{message}");
            }
            assert_eq!(head(&craft).unwrap(), revision, "{message}");
            assert_eq!(log(&craft).len(), 2, "{message}");
            if reader_page {
                assert_eq!(
                    craft.at(None).reader().unwrap(),
                    "# The reader\n\nA learned reader.\n"
                );
            }
        }
    }

    #[test]
    fn a_dirty_checkout_keeps_its_committed_main_authoritative() {
        let (dir, craft) = checkout();
        fs::write(craft.path().join("reader.md"), "edited by hand\n").unwrap();
        let proposals = Proposals {
            skills: one_skill(
                dir.path(),
                Role::Observer,
                "walk",
                "---\nname: observer-walk\ndescription: Learned.\n---\n\nA lesson.\n",
            ),
            ..Proposals::default()
        };
        let error = apply_unsigned(&craft, &proposals).unwrap_err().to_string();
        assert!(error.contains("uncommitted"), "{error}");
        assert_eq!(log(&craft), ["Founding craft"]);
    }

    #[test]
    fn a_proposal_that_is_not_prose_is_refused() {
        let (dir, craft) = checkout();
        let path = dir.path().join("bad.md");
        fs::write(&path, [0xff, 0xfe]).unwrap();
        let proposals = Proposals {
            reader: Some(path),
            ..Proposals::default()
        };
        assert!(
            apply_unsigned(&craft, &proposals)
                .unwrap_err()
                .to_string()
                .contains("UTF-8")
        );
        assert!(!apply_unsigned(&craft, &Proposals::default()).unwrap());
    }
}

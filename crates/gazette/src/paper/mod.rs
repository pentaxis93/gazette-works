//! The paper's clone: signed whole-tree commits, their verification against
//! Gazette's key, and pushes. The same signing and pushes serve any of
//! Gazette's clones, the craft checkout among them.

pub mod export;
pub mod import;
pub mod records;

use crate::config::Config;
use crate::error::{Context, Error, Result};
use crate::git::{git_output, git_with};
use std::collections::BTreeMap;
use std::ffi::{OsStr, OsString};
use std::fs;
use std::path::{Path, PathBuf};

pub type Tree = BTreeMap<String, Vec<u8>>;

/// A way of running git: `git_with` or `git_output`.
type Git<T> = fn(&Path, &[&str], &[(&str, &OsStr)], Option<&[u8]>) -> Result<T>;

pub struct Paper {
    path: PathBuf,
    rad_home: PathBuf,
    agent: PathBuf,
    key: String,
    env: Vec<(OsString, OsString)>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Push {
    /// The node holds the branch at the clone's tip.
    Pushed,
    /// Git refused the update because the node's branch is not an ancestor
    /// of the clone's, with git's reason, such as `non-fast-forward`.
    Rejected(String),
}

#[derive(Debug, PartialEq, Eq)]
pub enum Committed {
    /// A new commit, or the tip adopted as the works' own commit of it.
    At(String),
    /// The branch tip differs from the expected parent and the requested commit.
    Moved { tip: Option<String> },
}

impl Paper {
    pub fn open(config: &Config) -> Result<Self> {
        Self::open_with(config, Vec::new())
    }

    pub fn open_with(config: &Config, env: Vec<(OsString, OsString)>) -> Result<Self> {
        Self::open_at_with(&config.record, config, env)
    }

    /// Gazette's clone at `path`, signing and pushing under Gazette's
    /// identity as the record does.
    pub fn open_at(path: &Path, config: &Config) -> Result<Self> {
        Self::open_at_with(path, config, Vec::new())
    }

    fn open_at_with(path: &Path, config: &Config, env: Vec<(OsString, OsString)>) -> Result<Self> {
        let paper = Self::open_clone_with(path, config, env)?;
        paper
            .git(&["remote", "get-url", "rad"])
            .context(|| format!("the paper {} needs a rad remote", paper.path.display()))?;
        Ok(paper)
    }

    fn open_clone_with(
        path: &Path,
        config: &Config,
        env: Vec<(OsString, OsString)>,
    ) -> Result<Self> {
        let paper = Self::identity(path, config, env)?;
        let root = paper.text(&["rev-parse", "--show-toplevel"])?;
        let root = fs::canonicalize(root).context(|| "the paper's root cannot be read".into())?;
        let path = fs::canonicalize(&paper.path)
            .context(|| format!("the paper {} cannot be read", paper.path.display()))?;
        if root != path {
            return Err(Error::new(format!(
                "the paper {} must be a Git repository root",
                paper.path.display()
            )));
        }
        Ok(paper)
    }

    pub fn create(config: &Config) -> Result<Self> {
        Self::create_with(config, Vec::new())
    }

    pub fn create_with(config: &Config, env: Vec<(OsString, OsString)>) -> Result<Self> {
        let paper = Self::identity(&config.record, config, env)?;
        if paper.path.exists() {
            let mut entries = fs::read_dir(&paper.path)
                .context(|| format!("the paper {} must be vacant", paper.path.display()))?;
            if entries.next().is_some() {
                return Err(Error::new(format!(
                    "the paper {} must be vacant",
                    paper.path.display()
                )));
            }
        } else {
            fs::create_dir_all(&paper.path)
                .context(|| format!("the paper {} cannot be created", paper.path.display()))?;
        }
        paper.git(&["init", "-b", "main"])?;
        Ok(paper)
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn key(&self) -> &str {
        &self.key
    }

    /// The environment applied to the paper's Git and Radicle commands.
    pub(crate) fn env(&self) -> &[(OsString, OsString)] {
        &self.env
    }

    /// Where the paper pushes: the URL of its `rad` remote.
    pub fn remote(&self) -> Result<String> {
        self.text(&["remote", "get-url", "rad"])
    }

    /// The repository's ID on the network, as `rad inspect` reports it.
    pub fn rid(&self) -> Result<String> {
        let output = crate::git::rad()
            .args(["inspect", "--rid"])
            .current_dir(&self.path)
            .envs(self.env.iter().map(|(key, value)| (key, value)))
            .env("RAD_HOME", &self.rad_home)
            .env("SSH_AUTH_SOCK", &self.agent)
            .output();
        read_rid(output)
    }

    pub fn tip(&self, branch: &str) -> Result<Option<String>> {
        let reference = self.reference(branch)?;
        let refs = self.text(&[
            "for-each-ref",
            "--format=%(refname) %(objectname)",
            &reference,
        ])?;
        Ok(refs.lines().find_map(|line| {
            let (name, sha) = line.split_once(' ')?;
            (name == reference).then(|| sha.to_string())
        }))
    }

    /// A file on a branch, or none when the branch or file is absent.
    pub fn file_at(&self, branch: &str, path: &str) -> Result<Option<Vec<u8>>> {
        if !self.paths_at(branch, path)?.iter().any(|file| file == path) {
            return Ok(None);
        }
        let reference = self.reference(branch)?;
        self.git(&["show", &format!("{reference}:{path}")])
            .map(Some)
    }

    /// File paths under a directory or at a file on a branch.
    pub(crate) fn paths_at(&self, branch: &str, path: &str) -> Result<Vec<String>> {
        if self.tip(branch)?.is_none() {
            return Ok(Vec::new());
        }
        let reference = self.reference(branch)?;
        let listing = self.git(&[
            "ls-tree",
            "-rz",
            "--name-only",
            "--full-tree",
            &reference,
            "--",
            &format!(":(literal){path}"),
        ])?;
        let listing =
            String::from_utf8(listing).context(|| "the paper's file paths must be UTF-8".into())?;
        Ok(listing.split_terminator('\0').map(String::from).collect())
    }

    pub fn has_commit(&self, sha: &str) -> Result<bool> {
        if sha.contains(['\n', '\r', '\0']) {
            return Err(Error::new("a commit name must be one line"));
        }
        let input = format!("{sha}\n");
        let output = self.git_env(
            &["cat-file", "--batch-check=%(objecttype)"],
            &[],
            Some(input.as_bytes()),
        )?;
        Ok(output == b"commit\n")
    }

    pub fn parent_of(&self, sha: &str) -> Result<Option<String>> {
        let parents = self.text(&["log", "-1", "--format=%P", sha, "--"])?;
        Ok(parents.split_whitespace().next().map(String::from))
    }

    /// Every file of a commit, keyed by path, read by one `git cat-file`.
    pub fn files(&self, commit: &str) -> Result<Tree> {
        let entries = self.git(&["ls-tree", "-rz", "--full-tree", commit])?;
        let mut paths = Vec::new();
        let mut objects = Vec::new();
        for entry in entries.split(|byte| *byte == 0).filter(|e| !e.is_empty()) {
            let entry = std::str::from_utf8(entry)
                .context(|| "the paper's file paths must be UTF-8".into())?;
            let (metadata, path) = entry
                .split_once('\t')
                .ok_or_else(|| Error::new("git ls-tree returned an unreadable entry"))?;
            let mut fields = metadata.split_whitespace();
            let _mode = fields.next();
            if fields.next() != Some("blob") {
                return Err(Error::new(format!("the paper's {path} must be a file")));
            }
            let sha = fields
                .next()
                .ok_or_else(|| Error::new("git ls-tree returned a file without an object"))?;
            paths.push(path.to_string());
            objects.extend_from_slice(format!("{sha}\n").as_bytes());
        }
        let output = self.git_env(&["cat-file", "--batch"], &[], Some(&objects))?;
        let mut rest = output.as_slice();
        let mut tree = Tree::new();
        for path in paths {
            // Each object arrives as `<sha> blob <size>\n<contents>\n`.
            let unreadable = || Error::new(format!("git cat-file returned an unreadable {path}"));
            let end = rest
                .iter()
                .position(|byte| *byte == b'\n')
                .ok_or_else(unreadable)?;
            let size = std::str::from_utf8(&rest[..end])
                .ok()
                .and_then(|header| header.split_once(" blob "))
                .and_then(|(_, size)| size.parse::<usize>().ok())
                .ok_or_else(unreadable)?;
            let contents = rest.get(end + 1..end + 1 + size).ok_or_else(unreadable)?;
            if rest.get(end + 1 + size) != Some(&b'\n') {
                return Err(unreadable());
            }
            tree.insert(path, contents.to_vec());
            rest = &rest[end + size + 2..];
        }
        Ok(tree)
    }

    /// Commits the whole tree on the expected parent, adopting the tip when a
    /// delivery repeats: a tip on `parent` with the message's subject that
    /// holds this tree or verifies as Gazette's. The ref moves only while it
    /// equals `parent`.
    pub fn commit(
        &self,
        branch: &str,
        parent: Option<&str>,
        tree: &Tree,
        message: &str,
    ) -> Result<Committed> {
        for name in tree.keys() {
            if name.contains('\0')
                || name
                    .split('/')
                    .any(|part| matches!(part, "" | "." | ".." | ".git"))
            {
                return Err(Error::new(format!(
                    "the paper's path {name:?} must be a normal relative file path"
                )));
            }
            for (separator, _) in name.match_indices('/') {
                let directory = &name[..separator];
                if tree.contains_key(directory) {
                    return Err(Error::new(format!(
                        "the paper's path {name:?} uses file {directory:?} as a directory"
                    )));
                }
            }
        }
        let reference = self.reference(branch)?;
        let temporary = tempfile::tempdir().context(|| "the paper's private index".into())?;
        let index = temporary.path().join("index");
        let env = [("GIT_INDEX_FILE", index.as_os_str())];
        self.git_env(&["read-tree", "--empty"], &env, None)?;
        // One `git fast-import` writes every blob as given, with no filter,
        // and names each one as it is written.
        let mut stream = b"feature done\n".to_vec();
        for (mark, contents) in tree.values().enumerate() {
            let mark = mark + 1;
            stream.extend_from_slice(
                format!("blob\nmark :{mark}\ndata {}\n", contents.len()).as_bytes(),
            );
            stream.extend_from_slice(contents);
            stream.extend_from_slice(format!("\nget-mark :{mark}\n").as_bytes());
        }
        stream.extend_from_slice(b"done\n");
        let blobs =
            String::from_utf8(self.git_env(&["fast-import", "--quiet"], &env, Some(&stream))?)
                .context(|| "git fast-import returned unreadable object ids".into())?;
        let blobs: Vec<_> = blobs.lines().collect();
        if blobs.len() != tree.len() {
            return Err(Error::new(format!(
                "git fast-import named {} of the paper's {} files",
                blobs.len(),
                tree.len()
            )));
        }
        let mut entries = Vec::new();
        for (name, blob) in tree.keys().zip(blobs) {
            entries.extend_from_slice(format!("100644 {blob}\t{name}\0").as_bytes());
        }
        self.git_env(
            &["update-index", "-z", "--index-info"],
            &env,
            Some(&entries),
        )?;
        let tree_id = String::from_utf8(self.git_env(&["write-tree"], &env, None)?)
            .context(|| "git write-tree returned an unreadable object id".into())?;
        let tree_id = tree_id.trim();
        let tip = self.tip(branch)?;
        if tip.as_deref() != parent {
            return self.adopt(tip, parent, tree_id, message);
        }
        let sha = self.commit_tree(tree_id, parent.as_slice(), message)?;
        let expected = parent.unwrap_or("0000000000000000000000000000000000000000");
        if let Err(error) = self.git(&["update-ref", &reference, &sha, expected]) {
            let tip = self.tip(branch)?;
            if tip.as_deref() == parent {
                return Err(error);
            }
            return self.adopt(tip, parent, tree_id, message);
        }
        Ok(Committed::At(sha))
    }

    /// A commit of `tree` on `parents`, signed with Gazette's key; no branch
    /// moves.
    pub(crate) fn commit_tree(
        &self,
        tree: &str,
        parents: &[&str],
        message: &str,
    ) -> Result<String> {
        let mut args = vec!["commit-tree", "-S", tree];
        for parent in parents {
            args.extend(["-p", parent]);
        }
        let sha = self
            .git_env(&args, &[], Some(message.as_bytes()))
            .context(|| format!("signing the paper with agent {}", self.agent.display()))?;
        let sha = String::from_utf8(sha)
            .context(|| "git commit-tree returned an unreadable object id".into())?;
        Ok(sha.trim().to_string())
    }

    /// Pushes the branch to the node. A push git rejects because the node's
    /// branch has moved away from the clone's is `Push::Rejected`; any other
    /// failure, the node's own refusal included, is an error.
    pub fn push(&self, branch: &str) -> Result<Push> {
        let reference = self.reference(branch)?;
        let refspec = format!("{reference}:{reference}");
        let args = ["push", "--porcelain", "rad", &refspec];
        let output = self.run(&args, &[], None, git_output)?;
        if output.status.success() {
            return Ok(Push::Pushed);
        }
        // `--porcelain` reports a refused ref as `!\t<refspec>\t<summary>`.
        let stdout = String::from_utf8_lossy(&output.stdout);
        let refused: Vec<_> = stdout
            .lines()
            .filter_map(|line| line.strip_prefix(&format!("!\t{refspec}\t")))
            .collect();
        if let Some(reason) = refused
            .iter()
            .find_map(|summary| summary.strip_prefix("[rejected] "))
        {
            return Ok(Push::Rejected(
                reason.trim_start_matches('(').trim_end_matches(')').into(),
            ));
        }
        Err(Error::new(format!(
            "git {} in {}: {}",
            args.join(" "),
            self.path.display(),
            [String::from_utf8_lossy(&output.stderr).trim()]
                .into_iter()
                .chain(refused)
                .collect::<Vec<_>>()
                .join("\n")
        )))
    }

    /// Deletes the branch on the node. A branch the node does not hold is
    /// already deleted.
    pub fn delete(&self, branch: &str) -> Result<()> {
        let reference = self.reference(branch)?;
        if !self.holds(&reference)? {
            return Ok(());
        }
        self.git(&["push", "--quiet", "rad", &format!(":{reference}")])?;
        Ok(())
    }

    /// Whether the node holds `reference` in Gazette's namespace, which the
    /// `rad` remote's push URL names.
    fn holds(&self, reference: &str) -> Result<bool> {
        let url = String::from_utf8(self.git(&["remote", "get-url", "--push", "rad"])?)
            .context(|| "the rad remote's push URL is not UTF-8".into())?;
        let args = ["ls-remote", "--exit-code", url.trim(), reference];
        let output = self.run(&args, &[], None, git_output)?;
        match output.status.code() {
            Some(0) => Ok(true),
            Some(2) => Ok(false),
            _ => Err(Error::new(format!(
                "git {} in {}: {}",
                args.join(" "),
                self.path.display(),
                String::from_utf8_lossy(&output.stderr).trim()
            ))),
        }
    }

    /// Runs git in the clone with Gazette's signing key and agent, and
    /// returns its output whatever its exit status.
    pub(crate) fn git_signed(&self, args: &[&str]) -> Result<std::process::Output> {
        self.run(args, &[], None, git_output)
    }

    /// Verifies the commit's signature against Gazette's key.
    pub fn verify(&self, sha: &str) -> Result<()> {
        let temporary = tempfile::tempdir().context(|| "the paper's allowed signers".into())?;
        let signers = temporary.path().join("allowed-signers");
        fs::write(&signers, format!("gazette@weforge.build {}\n", self.key))
            .context(|| "the paper's allowed signers cannot be written".into())?;
        let setting = format!("gpg.ssh.allowedSignersFile={}", signers.display());
        self.git(&["-c", &setting, "verify-commit", sha])?;
        Ok(())
    }

    fn identity(path: &Path, config: &Config, env: Vec<(OsString, OsString)>) -> Result<Self> {
        let output = crate::git::rad()
            .args(["self", "--ssh-key"])
            .envs(env.iter().map(|(key, value)| (key, value)))
            .env("RAD_HOME", &config.rad_home)
            .env("SSH_AUTH_SOCK", &config.agent)
            .output()
            .context(|| "rad cannot be started; install it on PATH".into())?;
        if !output.status.success() {
            return Err(Error::new(format!(
                "rad self --ssh-key failed: {}",
                String::from_utf8_lossy(&output.stderr).trim()
            )));
        }
        let key = String::from_utf8(output.stdout)
            .context(|| "rad self --ssh-key returned an unreadable key".into())?;
        let key = key.trim().to_string();
        if key.is_empty() {
            return Err(Error::new("rad self --ssh-key returned an empty key"));
        }
        Ok(Self {
            path: path.to_path_buf(),
            rad_home: config.rad_home.clone(),
            agent: config.agent.clone(),
            key,
            env,
        })
    }

    fn reference(&self, branch: &str) -> Result<String> {
        let reference = format!("refs/heads/{branch}");
        self.git(&["check-ref-format", &reference])?;
        Ok(reference)
    }

    fn adopt(
        &self,
        tip: Option<String>,
        parent: Option<&str>,
        tree: &str,
        message: &str,
    ) -> Result<Committed> {
        // A tip with this commit's parent and subject is the works' own
        // when it holds the same tree, or when it is signed with Gazette's
        // key: an earlier revision of the works made it and built the tree
        // from its own text.
        if let Some(tip) = &tip
            && self.text(&["log", "-1", "--format=%P", tip, "--"])? == parent.unwrap_or("")
            && self.text(&["log", "-1", "--format=%s", tip, "--"])?
                == message.lines().next().unwrap_or("")
            && (self.text(&["rev-parse", &format!("{tip}^{{tree}}")])? == tree
                || self.verify(tip).is_ok())
        {
            return Ok(Committed::At(tip.clone()));
        }
        Ok(Committed::Moved { tip })
    }

    fn text(&self, args: &[&str]) -> Result<String> {
        let output = self.git(args)?;
        let text = String::from_utf8(output)
            .context(|| format!("git {} returned unreadable text", args.join(" ")))?;
        Ok(text.trim_end_matches('\n').to_string())
    }

    fn git(&self, args: &[&str]) -> Result<Vec<u8>> {
        self.git_env(args, &[], None)
    }

    fn git_env(
        &self,
        args: &[&str],
        extra: &[(&str, &OsStr)],
        stdin: Option<&[u8]>,
    ) -> Result<Vec<u8>> {
        self.run(args, extra, stdin, git_with)
    }

    /// Runs git in the clone with Gazette's signing key and agent.
    fn run<T>(
        &self,
        args: &[&str],
        extra: &[(&str, &OsStr)],
        stdin: Option<&[u8]>,
        git: Git<T>,
    ) -> Result<T> {
        let signing_key = format!("user.signingkey=key::{}", self.key);
        let mut settings = vec!["-c", "gpg.format=ssh", "-c", &signing_key];
        settings.extend_from_slice(args);
        let mut env = self
            .env
            .iter()
            .map(|(name, value)| {
                name.to_str()
                    .map(|name| (name, value.as_os_str()))
                    .ok_or_else(|| Error::new("the paper's environment names must be UTF-8"))
            })
            .collect::<Result<Vec<_>>>()?;
        env.extend_from_slice(extra);
        env.extend([
            ("RAD_HOME", self.rad_home.as_os_str()),
            ("SSH_AUTH_SOCK", self.agent.as_os_str()),
        ]);
        git(&self.path, &settings, &env, stdin)
    }
}

/// The one RID beginning `rad:` that `rad inspect --rid` printed.
pub(crate) fn read_rid(output: std::io::Result<std::process::Output>) -> Result<String> {
    let output = output.context(|| "rad cannot be started; install it on PATH".into())?;
    if !output.status.success() {
        return Err(Error::new(format!(
            "rad inspect --rid failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        )));
    }
    let rid = String::from_utf8(output.stdout)
        .context(|| "rad inspect returned an unreadable RID".into())?;
    let rid = rid.trim();
    if !rid.starts_with("rad:") || rid.chars().any(char::is_whitespace) {
        return Err(Error::new(format!(
            "rad inspect must report one RID beginning rad:, not {rid:?}"
        )));
    }
    Ok(rid.to_string())
}

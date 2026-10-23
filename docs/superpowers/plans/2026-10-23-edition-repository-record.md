# The Record Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Stage one of the paper-as-repository design: the works delivers every edition as signed commits to Gazette's own repository, `main` the record and `pages` the site, resumes any delivery from a recorded intent, imports the editions on the live site as the first commit, and refuses to run without Gazette's node and its unlocked signing key.

**Architecture:** A `paper` module wraps one local clone of `gazette`: it writes whole trees as signed commits with compare-and-swap on the branch tip, adopts a commit a crashed run already made, pushes one branch at a time to the `rad` remote, and reads a commit's files back. Delivery becomes an orchestrated step sequence (corrections, edition, pages, push main, push pages, readback) whose every completed step is written into the intent, so a rerun performs only what is missing. The SSH publication host, its fake and its `ssh_destination` leave; the test world gains a bare repository with a post-update hook standing in for the guest's puller, and a real `ssh-agent` holding a real key, so signatures are verified in tests.

**Tech Stack:** Rust 1.98, `git` 2.x with SSH commit signing (`gpg.format=ssh`, key via `SSH_AUTH_SOCK`), `rad` 1.10 (`self --ssh-key`, `node status`, `init`), the existing `gazette-fakes` crate, `reqwest` readback.

**Spec:** `docs/superpowers/specs/2026-10-18-edition-repository-design.md` (sections "The record", "The statistics record", "What a story contributes", "Building and delivering the site", "The key", "Staging" item 1, "Left to the builder").

**Library consulted (Method requirement), with depth read:**

- *Building Microservices*, Newman, 2021; `buildingmicroservices2ndedition.epub`, sha256 `b5de62e5619677b0`; `OEBPS/ch06.html#ch05-sagas` "Sagas" through "Implementing Sagas" and `#idm45699528604976` "Sagas Versus Distributed Transactions", read in full; `OEBPS/ch12.html#idm45699526182976` "Idempotency", read in full. Applied: delivery is an orchestrated saga owned by one team, recovering forward; each step persists enough to be retried; each step carries an identity (the day, the notice, the edition commit) so a repeat is a no-op; the steps most likely to fail for business reasons (sealing, building) come before the ones with external effect (push), and readback is last.
- *Designing Distributed Systems*, Burns, 2024; `designingdistributedsystems2ndedition.epub`, sha256 `512c3444b3793c13`; `OEBPS/ch02.html#id13` "Idempotency", read in full. Applied: every delivery step is written as "make the world hold X" (a commit whose parent and tree are known, a pushed ref, a served release), never "do X once more".

The library has nothing on git-based publication, signing-key custody or Radicle; those parts rest on the Radicle and git documentation and on the probes recorded in Task 1.

## Global Constraints

- Three repositories, each one kind of thing; this plan touches only `gazette-works` (this repository) and creates `gazette` by the import command. `gazette-craft` is stage three.
- `gazette` is created under the key named Gazette, `did:key:z6MkwJbwfkGRArQzVQEVdfYdAGRc7fg3DYqPMuSb76hTxux9`, its only delegate, threshold one.
- `main` moves by three kinds of commit and no other: an edition, a reader's editor memo, a correction. Each commit's parent is the current tip of `main`. The first commit is the import, labelled as such.
- `pages` holds the built site and nothing else, laid out with `index.html`, `404.html`, `_redirects` and `_headers` at the branch root. A release carries every page of the previous release forward with content unchanged, re-links carried pages to the release's look, changes the text only of files a correction names, and its commit message names the edition commit and each correction commit.
- A `pages` commit is a function of the `main` commit it publishes, the works revision and the previous `pages` commit; the works checks that by rebuilding before it pushes.
- Delivery writes an intent before any commit, records every later step in that intent as it completes, and never makes a second edition or correction commit for the same day.
- Every file of a release is read back over HTTPS and compared byte for byte before a receipt is recorded.
- The works needs a running Radicle node under Gazette's key and a signing identity unlocked through an agent; it names both in its configuration and refuses to run when either is missing. The works never touches the served directory.
- What never enters the repository: reporting notes, the writer's note, the desk's conference and finish notes, the observer's questions, the budget, every agent transcript and prompt, every clone or checkout of a covered repository, baselines, collection, results, makeup, the statistics cursor, every story killed or held. The export is an allow-list.
- Repository text is public copy, written for a stranger; no history, no witness marks. Examples are real journalism or plainly hypothetical.
- `cargo test`, `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check` pass from the repository root; before merge, `GAZETTE_COLORS=https://weforge.build/colors.css cargo test -p gazette --test palette`.
- Commit identity on the record: author and committer `Gazette <gazette@weforge.build>` (as `crate::git` already sets).
- Use a private `CARGO_TARGET_DIR` under `/var/mnt/bulk/work` for this worktree; cargo under `/var/mnt/scratch` fails.

## Review Focus

Input classes the spec implies and no task's tests would otherwise exercise, each pinned to a task below:

1. A unix socket path over 100 bytes for the signing agent: `ssh-add` fails with "No such file or directory" and the error must name the socket path, not the key (Task 5, preflight test).
2. An agent that holds some key but not Gazette's: delivery must refuse before any commit, naming the key it expected (Task 5).
3. `main` moved by something other than the works between intent and commit (an operator commit in the clone): the delivery blocks with the tip named and makes no commit (Task 8).
4. A rerun after the edition commit was made but before the intent recorded it: the commit is adopted, not duplicated, and the day ends with one edition commit (Task 4 and Task 8).
5. The puller has not yet served the new `pages` commit when readback starts: the delivery is pending, not blocked, and the next run finishes it (Task 8).

---

### Task 1: Probe Radicle 1.10 and record the answers in the spec

**Files:**
- Modify: `docs/superpowers/specs/2026-10-18-edition-repository-design.md` ("Left to the builder")
- Create (scratch only, not committed): `<scratchpad>/rad-probe.sh`

**Interfaces:**
- Produces: the exact `rad init` and (if any) `rad id update` invocations Task 10's import runs, and the fact whether `rad init` itself pushes `main` to the node's storage.

- [ ] **Step 1: Write the probe script**

A shell script that, in a scratch directory with its own `RAD_HOME` and `RAD_PASSPHRASE=probe`: runs `rad auth --alias probe` (non-interactive with the passphrase in the environment); creates a git repository with one commit on `main` and one orphan commit on `pages`; runs `rad init --name probe --description "A probe" --default-branch main --public --no-confirm`; prints the `rad` remote URL `git remote get-url rad` and `rad inspect`; runs `git push rad pages` and `rad inspect --refs`; then tries, in order, `rad id update --no-confirm --payload xyz.radicle.project rules '{"refs/heads/pages": {"allow": {"delegates": {"threshold": 1}}}}'` and, if that is refused, `rad id update --edit` with `EDITOR` set to a script that adds the same rule to the JSON, and prints `rad inspect --identity`. Use `/opt/p93/bin/rad` by absolute path (never prepend `/opt/p93/bin` to `PATH`).

- [ ] **Step 2: Run it and read the output**

Run: `sh <scratchpad>/rad-probe.sh 2>&1 | tee <scratchpad>/rad-probe.log`
Expected: the RID, whether `pages` appears under the delegate's namespace in `rad inspect --refs`, and one of: the rule accepted and shown in the identity, or every form refused with rad's message.

- [ ] **Step 3: Record the answers in the spec**

Replace, in "Left to the builder", the two bullets on the identity payload and on whether a push moves both branches with a short "Answers" paragraph stating: the `rad init` invocation the import uses; that `main` reaches the node's storage by `rad init` itself (or that a push is needed, as observed); that `pages` is pushed by the works as a separate `git push rad refs/heads/pages:refs/heads/pages`, so the two references never move together and a run that finds `main` pushed and `pages` not pushes `pages`; and the identity rule for `pages` as accepted, or that rad 1.10 exposes no way to set one and `pages` is served from Gazette's own namespace, which the guest's puller reads. Write it as a statement of what is, not a probe report.

- [ ] **Step 4: Commit**

```bash
git add docs/superpowers/specs/2026-10-18-edition-repository-design.md
git commit -m "Record how the works registers the paper and pushes its two branches"
```

---

### Task 2: Configuration names the record clone and the signing agent

**Files:**
- Modify: `crates/gazette/src/config.rs`
- Modify: `config/gazette.example.toml`
- Modify: `crates/gazette/src/cli.rs` (the `Capture` arm's inline `Config`)
- Modify: `crates/gazette/src/tasks.rs:780` (test config)
- Modify: `crates/gazette/tests/configuration.rs`

**Interfaces:**
- Produces: `Config { …, public_base_url: String, record: PathBuf, agent: PathBuf, trial: bool }` with `ssh_destination` removed. TOML:

```toml
[publication]
public_base_url = "https://gazette.example.invalid"
trial = false

[record]
path = "/srv/gazette/record"
agent = "/run/gazette/agent.sock"
```

- [ ] **Step 1: Write the failing tests in `config.rs`**

Change `VALID` to the TOML above. Add:

```rust
#[test]
fn the_record_names_its_clone_and_its_signing_agent() {
    let config = parse(VALID).unwrap();
    assert_eq!(config.record, PathBuf::from("/srv/gazette/record"));
    assert_eq!(config.agent, PathBuf::from("/run/gazette/agent.sock"));
}

#[test]
fn record_paths_must_be_absolute_and_the_ssh_destination_is_gone() {
    let relative = with("/run/gazette/agent.sock", "agent.sock");
    assert!(parse(&relative).unwrap_err().to_string().contains("record.agent"));
    let stale = with("trial = false", "trial = false\nssh_destination = \"x@y\"");
    assert!(parse(&stale).unwrap_err().to_string().contains("ssh_destination"));
}
```

Delete `the_ssh_destination_is_one_safe_word`; update `unknown_keys_and_tables_are_refused` and `tests/configuration.rs` so the unknown-key fixture inserts `release_root` next to `public_base_url`.

- [ ] **Step 2: Run to verify failure**

Run: `cargo test -p gazette --lib config::`
Expected: FAIL, `record` table unknown.

- [ ] **Step 3: Implement**

Add `RawRecord { path: PathBuf, agent: PathBuf }` and `record: RawRecord` to `Raw`; remove `ssh_destination` from `RawPublication`, `Config` and `parse`; validate both record paths with `absolute(_, "record.path")` / `absolute(_, "record.agent")`. Update the example file, the `Capture` arm (`record: temporary.path().join("record")`, `agent: temporary.path().join("agent")`) and the test config in `tasks.rs`.

- [ ] **Step 4: Run tests**

Run: `cargo test -p gazette --lib config:: && cargo test -p gazette --test configuration`
Expected: PASS. (Other test binaries fail to compile until Task 3; that is expected within this task.)

- [ ] **Step 5: Commit**

```bash
git add crates/gazette/src/config.rs config/gazette.example.toml crates/gazette/src/cli.rs crates/gazette/src/tasks.rs crates/gazette/tests/configuration.rs
git commit -m "Name the record clone and the signing agent in the configuration"
```

---

### Task 3: The test world gets a node stand-in, a puller and a signing agent

**Files:**
- Modify: `crates/gazette-fakes/src/rad.rs`
- Delete: `crates/gazette-fakes/src/host.rs`
- Modify: `crates/gazette-fakes/src/lib.rs`, `crates/gazette-fakes/src/main.rs`, `crates/gazette-fakes/Cargo.toml` (description)
- Modify: `crates/gazette-fakes/src/target.rs`
- Modify: `crates/gazette-fakes/tests/fakes.rs`
- Modify: `crates/gazette/tests/support/mod.rs`, `crates/gazette/tests/world.rs`

**Interfaces:**
- Consumes: `Config` from Task 2.
- Produces, in `gazette_fakes`:
  - `pub const RECORD: &str = "GAZETTE_FAKE_RECORD"` (the bare repository the fake `rad init` registers as the `rad` remote); `TARGET` stays the site root.
  - `rad::write_profile(rad_home, did, alias)` as today; `rad::write_ssh_key(rad_home: &Path, key: &str)`; `rad::set_node_running(rad_home: &Path, running: bool)`. The fake `rad` answers `self --did`, `self --alias`, `self --ssh-key` (from `fake-ssh-key`), `node status` (exit 0 printing `Node is running` when `fake-node-running` exists, else exit 1 printing `Node is stopped`), `init --name <n> --description <d> --default-branch main --public --no-confirm` (in the current directory: `git remote add rad $GAZETTE_FAKE_RECORD`, `git push rad main`, print `rad:zFakeGazetteRecord`), and `id update …` (journal only, exit 0). Every call appends `{"words": […]}` to `<state>/rad.jsonl`.
  - `target::Target { pub root: PathBuf, pub record: PathBuf, … }`: `start(root, authority)` creates `root/record.git` (`git init --bare -b main`) with two hooks: `pre-receive` exits 1 with `the fake node refused the push` while `root/refuse-push` exists; `post-update` returns at once while `root/hold-pull` exists, and otherwise, for `refs/heads/pages`, extracts the pushed tree (`git archive <sha> | tar -x -C root/releases/<sha>`) and switches `root/current` to it by a symlink renamed into place. Methods: `refuse_push(bool)`, `hold_pull(bool)`, `pull()` (runs the same extraction and switch for the current `pages` tip), `commits(branch) -> Vec<String>` (newest first, `git rev-list`), `releases() -> usize` (the count of `pages` commits), `show(commit, path) -> Option<Vec<u8>>`, `log(branch) -> Vec<String>` (subjects, newest first). The site serves `root/current/` as today, faults unchanged.
- Produces, in `tests/support`:
  - `World { …, agent: Agent, record: PathBuf }` where `Agent { pub socket: PathBuf, pub public_key: String, child }` starts `ssh-agent -D -a <socket>` at `<world dir>/agent` (panicking with the path when it exceeds 100 bytes, naming `TMPDIR`), generates an ed25519 key with `ssh-keygen -q -t ed25519 -N '' -C gazette@weforge.build`, loads it with `ssh-add`, and kills the agent on drop.
  - `World::new()` also writes the key with `rad::write_ssh_key`, marks the node running, and creates the clone at `<world>/record`: `git init -b main`, `git remote add rad <target.record>`.
  - `config_text()` emits the Task 2 TOML with `record.path` and `record.agent`.
  - `fake_env()` adds `RECORD`; `command()` sets `GAZETTE_FAKE_RECORD`.
  - `releases()` replaces `activations()` (same meaning: how many releases reached the target); `main_log()` and `pages_log()` wrap `target.log`; `verify_commit(sha) -> bool` runs `git verify-commit` in the clone with `gpg.format=ssh` and an allowed-signers file of `gazette@weforge.build <public_key>`; `record_file(commit, path) -> Vec<u8>` wraps `target.show`.
  - `edges()` is left as it is in this task (it still compiles against `publish::host`); Task 5 changes it with `Publisher`. Between this task and Task 8 the integration tests that deliver fail at runtime, since no fake `ssh` exists; each task's run commands name the test binaries it owns.

- [ ] **Step 1: Write the failing fakes tests**

Replace `the_fake_host_inspects_and_activates_releases` in `crates/gazette-fakes/tests/fakes.rs` with:

```rust
#[test]
fn the_fake_rad_answers_self_node_status_and_init() {
    // write_profile + write_ssh_key + set_node_running(false)
    // rad node status -> exit 1, stdout "Node is stopped"
    // set_node_running(true) -> exit 0
    // rad self --ssh-key -> the key written
    // in a fresh git repo with one commit on main, with GAZETTE_FAKE_RECORD = a bare repo:
    //   rad init --name gazette --description "x" --default-branch main --public --no-confirm
    //   -> exit 0, stdout contains "rad:zFakeGazetteRecord", `git remote get-url rad` is the bare path,
    //      the bare repository's main equals the clone's
}

#[test]
fn the_fake_target_serves_the_pushed_pages_branch_and_can_hold_or_refuse() {
    // Target::start; push a pages commit holding index.html = b"one" to target.record
    // -> target.releases() == 1 and GET /index.html over HTTPS is b"one"
    // hold_pull(true); push index.html = b"two" -> site still b"one"; target.pull() -> b"two"
    // refuse_push(true); a push fails with stderr containing "refused the push"
}
```

- [ ] **Step 2: Run to verify failure**

Run: `cargo test -p gazette-fakes`
Expected: FAIL (no `write_ssh_key`, `record`, `releases`).

- [ ] **Step 3: Implement the fakes**

As in Interfaces. Remove `host.rs`, the `"ssh"` arm in `main.rs` and `pub mod host`. The hook scripts are written by `Target::start` with mode 0755; they use only `git`, `tar`, `ln`, `mv`, `mkdir`, `test`.

- [ ] **Step 4: Run the fakes tests**

Run: `cargo test -p gazette-fakes`
Expected: PASS.

- [ ] **Step 5: Update the world**

Implement `Agent`, the new fields and helpers in `tests/support/mod.rs`; in `tests/world.rs` drop `"ssh"` from the fakes on `PATH` and add an assertion that `world.verify_commit` is usable: a commit made in `world.record` with `-c gpg.format=ssh -c user.signingkey=key::<public_key>` and `SSH_AUTH_SOCK=<agent.socket>` verifies.

- [ ] **Step 6: Run the world test**

Run: `cargo test -p gazette --test world`
Expected: PASS.

- [ ] **Step 7: Commit**

```bash
git add crates/gazette-fakes crates/gazette/tests/support/mod.rs crates/gazette/tests/world.rs
git commit -m "Stand in for Gazette's node, the guest's puller and the signing agent in tests"
```

---

### Task 4: The paper: one clone, signed whole-tree commits, adoption, push

**Files:**
- Create: `crates/gazette/src/paper/mod.rs`
- Modify: `crates/gazette/src/lib.rs` (`pub mod paper;`)
- Modify: `crates/gazette/src/git.rs` (export `git_with` as is; add nothing)
- Test: `crates/gazette/tests/paper.rs`

**Interfaces:**
- Consumes: `Config` (Task 2), `crate::git::git_with`, the world's agent (Task 3).
- Produces:

```rust
pub type Tree = BTreeMap<String, Vec<u8>>;

pub struct Paper { /* path, rad_home, agent, key */ }

pub enum Committed {
    /// A new commit, or the tip adopted because it already was this commit.
    At(String),
    /// The branch tip is not `parent`, and is not a commit of this tree on `parent`.
    Moved { tip: Option<String> },
}

impl Paper {
    /// Opens `config.record`, which must be a git repository with a `rad` remote;
    /// reads Gazette's public key with `rad self --ssh-key` (RAD_HOME = config.rad_home).
    pub fn open(config: &Config) -> Result<Paper>;
    /// `git init -b main` at a vacant `config.record`; the `rad` remote is added later by `rad init`.
    pub fn create(config: &Config) -> Result<Paper>;
    pub fn path(&self) -> &Path;
    pub fn key(&self) -> &str;
    pub fn tip(&self, branch: &str) -> Result<Option<String>>;
    pub fn has_commit(&self, sha: &str) -> Result<bool>;
    pub fn parent_of(&self, sha: &str) -> Result<Option<String>>;
    /// Every file of a commit, keyed by path.
    pub fn files(&self, commit: &str) -> Result<Tree>;
    /// Makes `tree` the whole content of `branch` as one signed commit on `parent`,
    /// updating the ref only if it still is `parent`. If the tip already is a commit
    /// on `parent` whose tree equals `tree` and whose subject equals the first line of
    /// `message`, that commit is adopted. Anything else is `Moved`.
    pub fn commit(&self, branch: &str, parent: Option<&str>, tree: &Tree, message: &str) -> Result<Committed>;
    /// `git push rad refs/heads/<branch>:refs/heads/<branch>`, with RAD_HOME and SSH_AUTH_SOCK set.
    pub fn push(&self, branch: &str) -> Result<()>;
    /// The commit's signature verifies against Gazette's key.
    pub fn verify(&self, sha: &str) -> Result<()>;
}
```

Every git call goes through `git_with` with env `RAD_HOME`, `SSH_AUTH_SOCK=<agent>`, and args `-c gpg.format=ssh -c user.signingkey=key::<key>`; `verify` writes an allowed-signers file `gazette@weforge.build <key>` in a tempdir and passes `-c gpg.ssh.allowedSignersFile=<file>`. `commit` stages the tree into a tempdir and uses a private index (`GIT_INDEX_FILE`): `read-tree --empty`, `--work-tree=<stage> add -A -f .`, `write-tree`, `commit-tree -S`, `update-ref refs/heads/<b> <new> <old>` with `<old>` the forty-zero id when `parent` is `None`.

- [ ] **Step 1: Write the failing tests in `tests/paper.rs`**

Using `World` and `Paper::open(&world.config())`:

```rust
#[test]
fn a_commit_is_signed_holds_the_whole_tree_and_moves_the_tip_once() {
    // tip("main") == None; commit("main", None, {a.txt: "one"}, "First") -> Committed::At(sha)
    // tip("main") == Some(sha); files(sha) == {a.txt: "one"}; paper.verify(sha).is_ok(); world.verify_commit(&sha)
    // commit("main", Some(sha), {b.txt: "two"}, "Second") -> At(second); files(second) == {b.txt: "two"} (a.txt gone)
    // parent_of(second) == Some(sha); git log subjects == ["Second", "First"]
}

#[test]
fn a_commit_already_made_on_the_parent_is_adopted_and_a_moved_tip_is_refused() {
    // first = commit(main, None, t1, "First"); second = commit(main, Some(first), t2, "Second")
    // commit(main, Some(first), t2, "Second") -> At(second)           (adopted, log still 2 long)
    // commit(main, Some(first), t3, "Third")  -> Moved { tip: Some(second) }
    // commit(main, Some(first), t2, "Other")  -> Moved (same tree, other subject)
    // commit(main, None, t1, "First")         -> At(first) only if first is the tip; here Moved
}

#[test]
fn a_push_moves_one_branch_at_the_remote_and_reports_a_refusal() {
    // commit on main and on pages (parent None each); push("main") -> ok; target.commits("main") == [main sha]
    // target.commits("pages") is empty; push("pages") -> ok; target.releases() == 1
    // target.refuse_push(true); a further pages commit; push("pages") -> Err containing "refused the push"
}

#[test]
fn open_refuses_a_clone_without_the_rad_remote_and_a_key_the_agent_lacks() {
    // git remote remove rad -> Paper::open err contains "rad remote"
    // write_ssh_key(rad_home, another key) -> Paper::open ok, but commit(...) -> Err containing "signing"
}
```

- [ ] **Step 2: Run to verify failure**

Run: `cargo test -p gazette --test paper`
Expected: FAIL to compile (`gazette::paper` missing).

- [ ] **Step 3: Implement `paper/mod.rs`**

Adoption check in `commit`: when `tip != parent`, read `parent_of(tip)`, `git rev-parse <tip>^{tree}` against the freshly written tree id, and `git log -1 --format=%s <tip>` against the message's first line.

- [ ] **Step 4: Run the tests**

Run: `cargo test -p gazette --test paper && cargo test -p gazette --test world`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add crates/gazette/src/paper crates/gazette/src/lib.rs crates/gazette/tests/paper.rs
git commit -m "Keep the paper in one clone: signed whole-tree commits that adopt their own repeats"
```

---

### Task 5: The works refuses to run without the node, the key and the clone

**Files:**
- Modify: `crates/gazette/src/preflight.rs`
- Modify: `crates/gazette/src/tasks.rs` (`Edges::production`, `Publisher::new`)
- Modify: `crates/gazette/src/publish/mod.rs` (`Publisher { paper: Paper, client }` only; the rest in Task 8)
- Test: `crates/gazette/tests/preflight.rs` (create)

**Interfaces:**
- Produces: `preflight::check(config, bindings)` now also runs `node(config)` (`rad node status`, RAD_HOME set, success required), `agent(config)` (`config.agent` exists; `ssh-add -L` with `SSH_AUTH_SOCK=config.agent` lists the key `rad self --ssh-key` prints), and, for `day`, `Paper::open(config)` through `Publisher::new`. `preflight::check_identity_only(config, bindings)` is what `gazette import` calls (identity, node, agent, harnesses; no clone). `Publisher { pub paper: Paper, pub client: reqwest::blocking::Client }` replaces the host-based struct, and the world's `edges()` builds it with `Paper::open(&self.config())`; `publish/mod.rs` keeps using `publisher.host` nowhere after this task, so the old delivery body is stubbed to return an error `delivery moves to the record in this build` until Task 8 replaces it.

- [ ] **Step 1: Write the failing tests**

```rust
#[test]
fn a_stopped_node_is_refused_before_a_day_is_claimed() {
    // set_node_running(false); world.day(DATE) exits 2; stderr contains "node is not running"; no launches; record has no day
}

#[test]
fn an_agent_without_gazettes_key_is_refused_naming_the_key() {
    // write_ssh_key(rad_home, "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIOtherKeyOtherKeyOtherKeyOtherKeyOtherKe gazette")
    // world.day(DATE) exits 2; stderr contains "does not hold Gazette's key" and the key text; no launches
}

#[test]
fn a_missing_agent_socket_is_refused_naming_the_path() {
    // config with agent = <world>/absent.sock; exit 2; stderr contains "absent.sock"
}

#[test]
fn an_agent_socket_path_too_long_for_a_unix_socket_is_refused_naming_the_path() {
    // agent = <world>/ + 120 chars; stderr names the path
}
```

- [ ] **Step 2: Run to verify failure**

Run: `cargo test -p gazette --test preflight`
Expected: FAIL (the day runs; stderr lacks the messages).

- [ ] **Step 3: Implement**

Messages: `Gazette's node is not running under RAD_HOME <path>; start it`, `the signing agent at <socket> does not hold Gazette's key <key>`, `the signing agent socket <path> does not exist`. `ssh-add` is read from `PATH` like `rad`.

- [ ] **Step 4: Run the tests**

Run: `cargo test -p gazette --test preflight`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add crates/gazette/src/preflight.rs crates/gazette/src/tasks.rs crates/gazette/src/publish/mod.rs crates/gazette/tests/preflight.rs
git commit -m "Refuse to run the day without Gazette's node, its unlocked key and the record clone"
```

---

### Task 6: The export: what an edition contributes to `main`

**Files:**
- Create: `crates/gazette/src/paper/export.rs`
- Modify: `crates/gazette/src/paper/mod.rs` (`pub mod export;`)
- Test: `crates/gazette/tests/export.rs`

**Interfaces:**
- Consumes: `candidate::Edition`, `Article`, `SourceDescriptor`, `Coverage`, `statistics::{DIR, CURSOR}`, `interview::MARKER`.
- Produces:

```rust
/// The front-page record a stranger reads: editions/<date>/edition.json.
#[derive(Serialize, Deserialize)] pub struct PublicEdition {
    pub date: EditionDate,
    pub lead: PublicPlaced, pub talker: Option<PublicPlaced>, pub stories: Vec<PublicPlaced>, pub briefs: Vec<PublicPlaced>,
    pub corrections: Vec<PublicCorrection>,            // { notice: String (id), story: StoryId }
    #[serde(default, skip_serializing_if = "std::ops::Not::not")] pub imported: bool,
}
pub struct PublicPlaced { pub story: StoryId, pub slug: Slug }

/// What the newsroom hands the export for one edition.
pub struct Material<'a> {
    pub store: &'a Store,
    pub edition: &'a Edition,
    /// Per slug, the reporter output directories whose interviews/ the story relied on.
    pub interviews: BTreeMap<Slug, Vec<PathBuf>>,
    pub findings: Option<PathBuf>,
    pub imported: bool,
}

/// Every file the edition adds or replaces on main, keyed by record path.
pub fn edition_files(material: &Material) -> Result<Tree>;
/// The statistics record as the collector left it: everything under statistics/ except cursor.json.
pub fn statistics_files(store: &Store) -> Result<Tree>;
/// The memo of an edition: editions/<date>/memo.md.
pub fn memo_file(date: &EditionDate, text: &str) -> (String, Vec<u8>);
/// One correction: the corrected article at its story folder and the notice beside the page as first published.
pub fn correction_files(store: &Store, correction: &Corrected, published: &Ref /* article as first published */, date: &EditionDate) -> Result<Tree>;
/// The story folder of a story id: editions/<date>/<slug>.
pub fn story_folder(story: &StoryId) -> Result<String>;
```

Record paths, all under `editions/<date>/`: `edition.json`; per full story `<slug>/article.json` (canonical bytes from the candidate), `<slug>/sources/<sha256 of descriptor>.json` (the descriptor as held, its `file` field rewritten to the capture's name) and `<slug>/sources/<sha256 of capture>` (the capture bytes, for every descriptor), `<slug>/interviews/<name>/questions.md` and `transcript.md` (only directories carrying `interview::MARKER`; nothing else from them); per brief `briefs/<slug>/brief.json` and `briefs/<slug>/sources/…`; `findings.md` (the edition's standards findings, one file per edition at stage one); corrections: `editions/<story date>/<story slug>/article.json` replaced by the corrected article, plus `corrections/<edition date>/notice.md` and `corrections/<edition date>/article.json` (the story as first published) under the story folder. `statistics/` at the root. A story id without a date refuses with its id named.

- [ ] **Step 1: Write the failing tests**

Build the fixture with the helpers already in `tests/delivery_lib.rs` (`edition_for`, `edition_material`, `hold_source`), moved into `tests/support/edition.rs` so both test files share them.

```rust
#[test]
fn an_edition_exports_its_record_articles_sources_interviews_findings_and_statistics_and_nothing_else() {
    // a candidate with lead a (one held source), one brief, an interview dir under a fake reporter output
    //   (with .gazette-interview, questions.md, transcript.md, checkout/, agent/stdout.jsonl), findings.md, statistics files + cursor.json
    // tree keys == exactly:
    //   editions/2026-10-15/edition.json, editions/2026-10-15/a/article.json,
    //   editions/2026-10-15/a/sources/<desc>.json, editions/2026-10-15/a/sources/<capture>,
    //   editions/2026-10-15/a/interviews/weforge/questions.md, .../transcript.md,
    //   editions/2026-10-15/briefs/<brief>/brief.json, editions/2026-10-15/findings.md,
    //   statistics/codebook.md, statistics/collections.jsonl, statistics/ledger/2026-10.jsonl, statistics/state/2026-10.jsonl
    // no key contains "checkout", "agent", "cursor"
    // edition.json parses as PublicEdition with lead.story == "2026-10-15-a" and imported == false and no "imported" key in the bytes
    // the exported descriptor's "file" equals the capture file's name; capture bytes == b"captured\n"
}

#[test]
fn a_correction_replaces_the_article_and_keeps_the_page_as_first_published_beside_the_notice() {
    // correction_files for story 2026-10-15-a corrected on 2026-10-16:
    //   editions/2026-10-15/a/article.json == corrected bytes
    //   editions/2026-10-15/a/corrections/2026-10-16/notice.md == notice text
    //   editions/2026-10-15/a/corrections/2026-10-16/article.json == the article as first published
}

#[test]
fn a_story_without_a_dated_id_cannot_be_placed() {
    // story_folder("legacy-story") -> Err containing "legacy-story"
}
```

- [ ] **Step 2: Run to verify failure**

Run: `cargo test -p gazette --test export`
Expected: FAIL to compile.

- [ ] **Step 3: Implement `export.rs`**

- [ ] **Step 4: Run the tests**

Run: `cargo test -p gazette --test export`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add crates/gazette/src/paper crates/gazette/tests/export.rs crates/gazette/tests/support
git commit -m "Export an edition's public set: the record, articles, sources, interviews, findings and statistics"
```

---

### Task 7: A release is a `pages` tree: the conventions files, the 404 page, the size and the works revision

**Files:**
- Modify: `crates/gazette/src/publish/release.rs`
- Modify: `crates/gazette/src/render/mod.rs` (`not_found`)
- Create: `crates/gazette/build.rs`; modify `crates/gazette/src/lib.rs` (`works_revision`)
- Modify: `crates/gazette/Cargo.toml` (`build = "build.rs"` if needed)
- Test: `crates/gazette/tests/delivery_lib.rs` (release tests only), `crates/gazette/tests/render.rs`

**Interfaces:**
- Produces: `Manifest { …, size_bytes: u64 }` (the sum of the sizes of the files it lists); `render::not_found() -> Vec<u8>`; `gazette::works_revision() -> &'static str` (from `GAZETTE_REVISION` at build time, else `git rev-parse HEAD` of the build checkout, else `unversioned`); `release::build_edition` adds `404.html`, `_headers` (`/feed.json\n  Access-Control-Allow-Origin: *\n`) and `_redirects` (`# Every address Gazette has published still serves.\n`), regenerated on every release and never carried; `release::archive` is deleted (nothing uploads a tar).

The 404 page: title `Not found — Gazette`, the nameplate and look of every other page, one paragraph `Gazette has no page at this address.` with links to `/` ("Today's paper") and `/editions/` ("Editions"), the standing disclosure in the footer like every rendered page.

- [ ] **Step 1: Write the failing tests**

In `tests/delivery_lib.rs` replace `a_release_archive_is_sorted_and_timeless` with:

```rust
#[test]
fn a_release_carries_the_pages_conventions_at_its_root_and_measures_itself() {
    // files contain "404.html", "_headers", "_redirects"; _headers == "/feed.json\n  Access-Control-Allow-Origin: *\n"
    // manifest.size_bytes == sum of lengths of files listed in manifest.files
    // a second release built on the first still has exactly one 404.html, on the current look
}
```

In `tests/render.rs`:

```rust
#[test]
fn the_not_found_page_wears_the_look_and_leads_home() {
    // html contains "<title>Not found — Gazette</title>", look::head_links(), r#"href="/""#, r#"href="/editions/""#, the standing disclosure once
}
```

In `crates/gazette/src/lib.rs` tests: `works_revision()` is non-empty and has no whitespace.

- [ ] **Step 2: Run to verify failure**

Run: `cargo test -p gazette --test delivery_lib a_release_carries_the_pages_conventions && cargo test -p gazette --test render the_not_found_page`
Expected: FAIL.

- [ ] **Step 3: Implement**

`carried_files` also drops the three convention files. `build.rs` emits `cargo:rustc-env=GAZETTE_WORKS_REVISION=…` and `cargo:rerun-if-env-changed=GAZETTE_REVISION`.

- [ ] **Step 4: Run the tests**

Run: `cargo test -p gazette --test delivery_lib && cargo test -p gazette --test render && cargo test -p gazette --lib`
Expected: PASS (delivery_lib tests that call the SSH host still fail to compile until Task 8; run the release tests by name).

- [ ] **Step 5: Commit**

```bash
git add crates/gazette/build.rs crates/gazette/Cargo.toml crates/gazette/src/lib.rs crates/gazette/src/publish/release.rs crates/gazette/src/render/mod.rs crates/gazette/tests/delivery_lib.rs crates/gazette/tests/render.rs
git commit -m "Build each release as a pages tree with its root conventions, its 404 page and its size"
```

---

### Task 8: Delivery as a resumable step sequence on the record

**Files:**
- Modify: `crates/gazette/src/publish/mod.rs` (rewrite), `crates/gazette/src/publish/readback.rs`
- Delete: `crates/gazette/src/publish/host.rs`
- Modify: `crates/gazette/src/record.rs` (`DeliveryStatus` docs; `Delivery` unchanged)
- Modify: `crates/gazette/src/day/press.rs` (interviews/findings material for the export)
- Modify: `docs/operations.md` is Task 11
- Test: `crates/gazette/tests/delivery_lib.rs`, `crates/gazette/tests/delivery.rs`, `crates/gazette/tests/reconciliation.rs`, `crates/gazette/tests/recovery.rs`, `crates/gazette/tests/abandon.rs`, `crates/gazette/tests/learning.rs`, `crates/gazette/tests/handovers.rs`, `crates/gazette/tests/day.rs`

**Interfaces:**
- Consumes: `Paper` (Task 4), `export` (Task 6), `Release` with `size_bytes` (Task 7).
- Produces:

```rust
pub struct Publisher { pub paper: Paper, pub client: reqwest::blocking::Client }

#[derive(Serialize, Deserialize)] pub struct Intent {
    pub action: String,
    pub kind: Kind,                     // Edition { date } | Memo { date }
    pub selection: Pair,                // the sealed edition (or the memo file) and its sha256
    pub corrections: Vec<String>,       // notice ids carried, in the edition's order
    pub parent: Option<String>,         // main's tip when the intent was written
    pub pages_parent: Option<String>,   // pages' tip when the intent was written
    pub target: Target,                 // { public_base_url, remote }  remote = `git remote get-url rad`
    pub steps: Steps,
}
#[derive(Default, Serialize, Deserialize)] pub struct Steps {
    pub corrections: BTreeMap<String, String>,   // notice id -> commit
    pub main: Option<String>,                    // the edition (or memo) commit
    pub pages: Option<PagesCommit>,              // { commit, release_id, size_bytes }
    pub pushed: BTreeSet<String>,                // "main", "pages"
}
pub struct Receipt {
    pub action: String, pub kind: Kind,
    pub release_id: Option<String>, pub manifest_sha256: Option<String>,
    pub verified_at: OffsetDateTime,
    pub intent: Ref, pub main_commit: String, pub pages_commit: Option<String>,
    pub public: Public,
}
pub fn deliver(newsroom, config, publisher, selection: &Ref, date: EditionDate, material: &export::Material) -> Result<DeliveryResult>;
pub fn edition_date(store, receipt) / edition_page(store, receipt) / record_edition_coverage(...)  // unchanged signatures
pub fn action_id(selection_sha256, public_base_url, remote, parent: Option<&str>) -> String;   // in release.rs
```

The intent lives at `publications/<action>/intent.json` and is replaced (not write-once) each time a step completes; the release files are still written once to `publications/<action>/release/` (the memo shift reads the local edition page from there). `DeliveryResult` keeps its five variants; `InFlight` is removed.

The sequence `deliver` runs, each step skipped when the intent already records it and the recorded commit exists:

1. Refuse an edition for another date, or dated at or before the published one, as today. Load the previous release from `paper.files(pages tip)` when `pages` has a tip (else none). Build the release; build it a second time and refuse with `the release does not rebuild identically` when the two differ. Write the intent with `parent = tip(main)`, `pages_parent = tip(pages)`, record `publication` pending.
2. For each correction, in order: tree = `paper.files(previous commit)` + `export::correction_files(...)`; `paper.commit("main", previous, tree, "Correct <story id>\n\n<notice first sentence>")`; `Moved` → block with `main is at <tip>, not <expected>; the record moved outside the works`. Record the commit.
3. The edition commit: tree = files of the last correction (or `parent`) + `export::edition_files(material)` + `export::statistics_files(store)`; message `Edition of <date>`. Record it. Verify its signature (`paper.verify`); a failure blocks.
4. The pages commit: tree = the release's files; message `Release the edition of <date>` with trailer lines `Edition: <sha>`, one `Correction: <sha>` per correction, `Works: <works_revision()>`, `Size: <size_bytes> bytes`; parent `pages_parent`. Record `{commit, release_id, size_bytes}`.
5. `paper.push("main")`, record; `paper.push("pages")`, record. A push error returns `Pending(<error>)` with the intent left as it is.
6. Readback: `readback::await_release(client, base_url, release_id, previous_release_id, 60s)` polls `/release.json` once a second until it names the new release; still the previous one after the limit → `Pending("the site still serves release <previous>")`; another id → block. Then `readback::readback` byte for byte as today; `Verified` → receipt, `last_receipt`, `Delivered`; `Mismatch` → block; `Unverifiable` → uncertain, then block on the second run, as today.

On a rerun with a saved unresolved delivery of this selection, the intent's `action`, `selection`, `target`, `parent`, `pages_parent` and `corrections` are compared with a fresh preparation exactly as `reconcile` does today (field named in the error), then the sequence runs again from step 2 with recorded steps skipped.

`press::run` builds `Material` from the active day: for each full story `active.latest_reporting(slug)` → the reporting file's directory; `active.findings(round)` of the round that made up the edition.

- [ ] **Step 1: Rewrite the delivery tests**

In `tests/delivery_lib.rs`, `Desk` builds `Publisher { paper: Paper::open(&config).unwrap(), client: world.https_client() }`; `deliver` passes a `Material` built from the candidate with no interviews and no findings. Replace the SSH-era tests with these (keep every release, correction and coverage test as it is, they are target-independent):

```rust
#[test] fn a_first_delivery_commits_the_edition_and_its_release_pushes_both_and_reads_back()
// Delivered; main_log == ["Edition of 2026-10-15"]; pages_log == ["Release the edition of 2026-10-15"];
// the pages commit message body contains "Edition: <main sha>", "Works: ", "Size: "; releases() == 1;
// world.verify_commit(main sha) && verify_commit(pages sha); record_file(main, "editions/2026-10-15/a/article.json") == candidate article bytes;
// record_file(main, "statistics/collections.jsonl") present; record_file(pages, "404.html") present;
// receipt.main_commit == main sha, receipt.pages_commit == Some(pages sha); intent.steps.pushed == {"main","pages"}

#[test] fn a_second_delivery_builds_on_the_pages_tip_and_names_its_parent()
// after the first: a second edition dated 2026-10-16 -> main has 2 commits, pages has 2; the second pages commit's tree
// contains the first story page carried on the current look; intent.parent == first main sha; action id differs from the first

#[test] fn corrections_commit_before_the_edition_in_the_days_order()
// an edition with two corrections -> main_log == ["Edition of …", "Correct <story 2>", "Correct <story 1>", "Edition of <first>"];
// the release message carries two "Correction:" lines; the story folder holds corrections/<date>/notice.md and article.json

#[test] fn a_refused_push_leaves_the_commits_and_the_next_run_pushes_them()
// target.refuse_push(true) -> Pending containing "refused the push"; main_log has the edition; target.commits("main") empty;
// intent.steps.main is Some, pushed is empty; refuse_push(false); deliver again -> Delivered; main_log unchanged (same sha); releases() == 1

#[test] fn a_lagging_puller_leaves_the_delivery_pending_until_it_serves_the_release()
// target.hold_pull(true) -> Pending containing "still serves"; status Pending; target.pull(); deliver -> Delivered; releases() == 1

#[test] fn an_edition_commit_made_before_the_intent_recorded_it_is_adopted()
// prepare: run deliver once with refuse_push to get the intent and commits; then edit intent.json removing steps.main and steps.pages;
// deliver again -> Delivered with the same main and pages shas as before; main_log unchanged

#[test] fn a_record_moved_outside_the_works_blocks_before_any_commit()
// an operator commit on main in the clone after the intent was written (write intent by running deliver with refuse_push, then commit "Stray" on main with git);
// remove steps.main from the intent -> deliver -> Blocked containing "moved outside the works"; main_log unchanged

#[test] fn a_readback_mismatch_blocks_the_delivery()                     // as today, Fault::Bytes
#[test] fn an_unverifiable_readback_leaves_the_delivery_uncertain()      // as today, Fault::Failure
#[test] fn an_edition_dated_at_or_before_the_published_one_is_refused()  // as today
#[test] fn a_resumed_delivery_reuses_its_prepared_release()              // as today, compare release dir
#[test] fn a_recorded_delivery_returns_its_receipt_without_another_commit() // releases() stays 1, main_log unchanged
#[test] fn a_changed_intent_field_is_refused_before_the_sequence_resumes() // edit intent.parent -> Err naming "parent"
#[test] fn a_pages_tip_that_disagrees_with_its_manifest_is_refused()     // commit a pages tip whose index.html differs from what release.json lists -> deliver Err names "index.html"; no intent written
```

In `tests/delivery.rs`, `reconciliation.rs`, `recovery.rs`, `abandon.rs`, `learning.rs`, `handovers.rs`, `day.rs`: replace `world.faults(json!({...}))` scenarios with `target.refuse_push` / `target.hold_pull` and `world.activations()` with `world.releases()`; `a_lost_activation_reply_is_reconciled_without_a_second_upload` becomes `a_refused_push_is_pushed_by_the_next_run_without_a_second_release` (first run exits 1 with `pending`, second succeeds, `releases() == 1`); `a_day_stopped_after_the_edition_is_activated_records_it_without_a_second_activation` becomes the same with `hold_pull` and `target.pull()` between runs. `day.rs` additionally asserts `world.main_log()` is `["Memo on the edition of …", "Edition of …"]` once Task 9 lands (write it now, it fails until then).

- [ ] **Step 2: Run to verify failure**

Run: `cargo test -p gazette --test delivery_lib`
Expected: FAIL to compile (`Publisher.paper`, `Material`).

- [ ] **Step 3: Implement the rewrite**

`publish/mod.rs` as specified; `readback::await_release(client, base_url, release_id: &str, previous: Option<&str>, limit: Duration) -> Await { Serving, StillPrevious, Other(String), Unreachable(String) }`.

- [ ] **Step 4: Run the whole suite**

Run: `cargo test -p gazette`
Expected: PASS except the memo assertion in `day.rs` written for Task 9.

- [ ] **Step 5: Commit**

```bash
git add crates/gazette/src/publish crates/gazette/src/record.rs crates/gazette/src/day/press.rs crates/gazette/tests
git commit -m "Deliver an edition as signed commits on main and pages, resumed from the recorded intent"
```

---

### Task 9: The memo is a commit on `main`

**Files:**
- Modify: `crates/gazette/src/record.rs` (`Record { …, memo_publication: Option<Delivery> }`, `unresolved_delivery` covers both)
- Modify: `crates/gazette/src/publish/mod.rs` (`deliver_memo`)
- Modify: `crates/gazette/src/day/memo.rs`, `crates/gazette/src/day/abandon.rs`
- Test: `crates/gazette/tests/learning.rs`, `crates/gazette/tests/recovery.rs`, `crates/gazette/tests/day.rs`

**Interfaces:**
- Produces: `publish::deliver_memo(newsroom, config, publisher, date, memo: &Ref) -> Result<DeliveryResult>`: intent kind `Memo { date }`, selection the memo file and its sha256, tree = `paper.files(main tip)` + `export::memo_file(date, text)`, message `Memo on the edition of <date>`, push `main`; no `pages` commit, no readback; `Delivered` once pushed. The receipt has `pages_commit: None`, `release_id: None`. The memo shift calls it after `craft::apply` and after queueing the corrections, and returns `Step::Waiting(result.describe())` when the result is not `Delivered`. A memo whose hand-over failed makes no commit.

- [ ] **Step 1: Write the failing tests**

```rust
// tests/day.rs: the memo assertion from Task 8, plus record_file(main tip, "editions/<DATE>/memo.md") == the accepted memo text
// tests/learning.rs
#[test] fn a_refused_push_of_the_memo_leaves_the_day_waiting_and_the_next_run_pushes_it()
// refuse_push(true) after the press (use hold: set refuse_push once "press" is done by waiting on the fake agent for the readers-editor launch);
// simpler: plan the memo to wait; set refuse_push while it waits; release -> day exits 1 with "pending"; refuse_push(false);
// rerun -> exit 0, main_log has one memo commit, record.memo_publication.status == "delivered", result memo == true
// tests/recovery.rs: a_memo_revision_commits_once_across_a_restart also asserts one memo commit on main
// tests/abandon.rs: an unresolved memo delivery is refused like an unresolved edition delivery
```

- [ ] **Step 2: Run to verify failure**

Run: `cargo test -p gazette --test day --test learning`
Expected: FAIL (`memo_publication` missing; no memo commit).

- [ ] **Step 3: Implement**

- [ ] **Step 4: Run the suite**

Run: `cargo test -p gazette`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add crates/gazette/src crates/gazette/tests
git commit -m "File the reader's editor's memo as a signed commit on the record"
```

---

### Task 10: `gazette import` creates the paper from the editions on the live site

**Files:**
- Create: `crates/gazette/src/paper/import.rs`, `crates/gazette/src/paper/README.md` (embedded with `include_str!`)
- Modify: `crates/gazette/src/cli.rs` (`Import { config: PathBuf }`), `crates/gazette/src/paper/mod.rs`
- Test: `crates/gazette/tests/import.rs`

**Interfaces:**
- Consumes: `Paper::create`, `export`, `preflight::check_identity_only`, `Coverage`, `candidate::load_edition`, `craft::memo_before`-style reading of `craft/memos/<date>.md`.
- Produces: `paper::import::run(config: &Config) -> Result<u8>`:
  1. `preflight::check_identity_only`; open the newsroom (lock); refuse an active day, an unresolved delivery, a newsroom with no `last_receipt` (`nothing has been published`), and a non-vacant `config.record` (`<path> is not empty; the import creates the clone`).
  2. The delivered editions: the distinct dates of `coverage.json` story ids, ascending. For each: `load_edition` of `publications/candidates/edition-<date>/edition.json`; `Material` with `imported: true`, interviews from `days/<date>/tasks/reporter-<slug>-<n>/attempt-<m>/output` (the highest `n`, then the highest `m`, whose `output/interviews` exists), findings from `days/<date>/tasks/standards-<n>/attempt-<m>/output/findings.md` (highest `n` then `m` that exists); the candidate's corrections exported with `correction_files` where the page as first published is the coverage version before the correction; the memo `craft/memos/<date>.md` when present.
  3. `main` tree: `README.md` + every edition's files + `statistics_files`; `Paper::create`; `paper.commit("main", None, tree, "Import the editions of <first> to <last> as published")`.
  4. `pages` tree: the files of the release `last_receipt` verified (from `publications/<action>/release/`), unchanged; `paper.commit("pages", None, tree, "Release the import of the editions of <first> to <last>\n\nEdition: <main sha>\nWorks: <rev>\nSize: <n> bytes")`.
  5. `rad init --name gazette --description "<the README's first sentence>" --default-branch main --public --no-confirm` in the clone, with RAD_HOME and SSH_AUTH_SOCK; then the identity rule from Task 1 if one exists; then `paper.push("pages")`.
  6. Print `main <sha>`, `pages <sha>` and rad's output; exit 0.

The README copy (public, for a stranger; adjust nothing but the facts):

```markdown
# Gazette

Gazette is the daily newspaper of WeForge, a software forge on Radicle, written and edited by a newsroom of agents. This repository is the paper's record: every edition, every story as published, the sources the reporter saw and when, the interviews, the standards findings and the reader's editor's memo on each edition, and the statistics Gazette keeps of the forge day by day. Every commit is signed by Gazette's own key.

The site at https://gazette.weforge.build is built from these files onto the `pages` branch.

## Reading an edition

`editions/<date>/edition.json` is the front page of that day: the lead, the talker, the other stories, the briefs and any corrections, each named by its story id. Each story has a folder beside it, `editions/<date>/<slug>/`, holding `article.json`, the story as published; `sources/`, one record per source cited, with the copy Gazette kept of a source that changes; `interviews/`, each interview's questions and transcript in full; and `corrections/`, dated, with the notice and the page as first published. `findings.md` is what standards found before the edition went to press, and `memo.md` is the reader's editor's memo on the published edition.

The editions up to and including <last imported date> were published before this record existed and were imported from the site as published; their `edition.json` says so.

## The statistics

`statistics/` is what Gazette observes of WeForge, one reading a day. Start with `statistics/codebook.md`, which defines every file, field and name and gives the first query to run.

## The newsroom and the craft

The machinery that produces this paper is `gazette-works`, and the journalism the newsroom works by, its charter, reader and skills, is `gazette-craft`; both are repositories on WeForge under Gazette's name.
```

- [ ] **Step 1: Write the failing tests**

```rust
#[test]
fn the_import_creates_the_clone_commits_the_delivered_editions_and_registers_the_paper() {
    // run two days (DATE, NEXT) in a World, then remove <world>/record (the empty clone) and run `gazette import --config …`
    // exit 0; stdout has "main " and "pages " lines; rad.jsonl has an "init" call with --name gazette --default-branch main --public
    // target.commits("main").len() == 1, target.commits("pages").len() == 1
    // main log == ["Import the editions of 2026-10-15 to 2026-10-16 as published"]
    // record_file(main, "README.md") contains "2026-10-16 were published before this record"
    // record_file(main, "editions/2026-10-15/edition.json") parses with imported == true
    // record_file(main, "editions/2026-10-16/memo.md") == the memo text; findings.md present for both days
    // record_file(pages, "index.html") == world.public("index.html").1  (byte for byte, every file of the last release)
    // world.verify_commit(main sha)
}

#[test]
fn the_import_refuses_a_newsroom_that_published_nothing_and_a_clone_that_exists() {
    // fresh World: exit 2, stderr "nothing has been published"
    // after a day: with the clone present: exit 2, stderr "is not empty"
}

#[test]
fn the_next_edition_after_the_import_builds_on_the_imported_pages() {
    // after the import, run a third day -> main_log == ["Memo on …", "Edition of 2026-10-17", "Import …"]; pages has 2 commits;
    // the first day's story page is in the new release on the current look
}
```

Note for the first test: the `World` already created the clone; the test removes it so the import creates it, and sets `GAZETTE_FAKE_RECORD` to the same bare repository so the fake `rad init` registers it. The World's earlier days delivered into the same bare repository, so the test starts the bare repository afresh too: add `Target::reset_record()` that re-initializes `record.git`.

- [ ] **Step 2: Run to verify failure**

Run: `cargo test -p gazette --test import`
Expected: FAIL (`import` is not a command).

- [ ] **Step 3: Implement `import.rs`, the README and the CLI arm**

- [ ] **Step 4: Run the tests**

Run: `cargo test -p gazette --test import && cargo test -p gazette`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add crates/gazette/src/paper crates/gazette/src/cli.rs crates/gazette/tests/import.rs crates/gazette-fakes/src/target.rs
git commit -m "Import the published editions as the paper's first commit and register it under Gazette's key"
```

---

### Task 11: The codebook, the operations guide and the design document say where the record lives

**Files:**
- Modify: `crates/gazette/src/statistics/codebook.md`
- Modify: `docs/operations.md`, `docs/gazette-design.md`, `README.md`
- Modify: `crates/gazette-fakes/Cargo.toml` (description), `crates/gazette/src/publish/mod.rs` (module doc)

- [ ] **Step 1: Write the failing test**

In `statistics/mod.rs` tests, extend `the_codebook_defines_every_name_and_is_written_when_its_text_differs` to assert `CODEBOOK` contains `gazette` repository wording: the words "the `gazette` repository" and "written by the newsroom", and still "cursor.json".

- [ ] **Step 2: Run to verify failure**

Run: `cargo test -p gazette --lib statistics::tests`
Expected: FAIL.

- [ ] **Step 3: Revise the codebook's opening**

The first paragraph says the record is kept in the `gazette` repository under `statistics/`, written by the newsroom and carried by every edition commit, so a clone of the paper holds the figures beside the stories; the files table says `cursor.json` exists only in the newsroom's working copy and is absent from the repository; the `baseline` field's description says it names Gazette's internal observation, which stays in the newsroom.

- [ ] **Step 4: Revise the documents**

`docs/operations.md`: the configuration table (drop `ssh_destination`; add `record.path`, `record.agent`); "Before claiming a day" adds the node, the agent and the clone checks; the newsroom layout row for `publications/<action>/` (release, intent, receipt); a new section "The record" describing the clone, the two branches, the three commit kinds, the import command with its refusals, and the cutover order from the spec's Staging item 1; "Delivery invariants" rewritten for the step sequence (intent, commits, pushes, readback; a push failure is pending and the rerun pushes; a lagging puller is pending; a moved `main` blocks); "Interruption and recovery" and "Abandonment" mention the memo delivery; "Retention" says the record is retained by the repository and the newsroom keeps the clone. `docs/gazette-design.md` §Pages: the `pages` branch, the root conventions and the 404 page. `README.md`: the three repositories in one paragraph. Every line is current description, no history.

- [ ] **Step 5: Run everything**

Run: `cargo test && cargo clippy --all-targets -- -D warnings && cargo fmt --check && GAZETTE_COLORS=https://weforge.build/colors.css cargo test -p gazette --test palette`
Expected: all PASS.

- [ ] **Step 6: Commit**

```bash
git add crates/gazette/src/statistics/codebook.md docs README.md crates/gazette-fakes/Cargo.toml crates/gazette/src/publish/mod.rs
git commit -m "Say where the record lives: the codebook, the operations guide and the design"
```

---

## At ship time (outside the plan's tasks)

These are the acts the works patch needs from others, listed so the ship session and the infrastructure session can read them from one place:

- The guest patch (weforge-infra) provides: a user service running `ssh-agent` with Gazette's Radicle key loaded, its socket at the path `record.agent` names; the clone path `record.path` on the backed-up volume; `GAZETTE_REVISION=<pinned commit>` in the runtime derivation's environment; a puller unit that watches Gazette's node for a new `pages` commit under Gazette's namespace, checks it out into its own directory and switches Caddy's root atomically; and the cutover order of the spec's Staging item 1 (restore proof, `gazette import`, puller readback over an internal address, Caddy switch, live readback, removal of `gazette-delivery` and the publisher).
- The developers rename this repository in its identity: `rad id update --payload xyz.radicle.project name '"gazette-works"' --no-confirm`, and the local clone directory becomes `gazette-works`.
- Gazette reports the change as news when the first signed edition is live.

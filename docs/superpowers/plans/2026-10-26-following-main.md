# Following Main: The Works' Guard Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A day is finished by the works that started it, `gazette inspect` answers "is a day active?" on a newsroom not yet founded, and the works declares the static Linux target its production build uses.

**Architecture:** The active day in `record.json` records the works revision that claimed it; `gazette day` for a date whose active day names another revision refuses with exit 2 before any role runs. `gazette inspect` prints an empty record for a vacant newsroom path instead of refusing. `rust-toolchain.toml` lists `x86_64-unknown-linux-musl`, so the toolchain a builder installs from it carries the static target. No new crate, no new command.

**Tech Stack:** Rust 2024 (workspace `rust-version = "1.98.0"`), `serde`/`serde_json`, `clap`; the works' binary tests under `crates/gazette/tests/` through `World`.

**Spec:** The works' part of the follow design in the infrastructure repository: `docs/superpowers/specs/2026-10-26-following-main-design.md` in `weforge-infra`, branch `following-main`, commit 3017e10, section "The works' part". That section is reproduced in "Spec text" below so this plan stands alone.

## Spec text

> gazette-works makes one change in its own repository, the guard on the day side of the boundary, and it lands on `main` before the guest follows, so the first build the pool makes carries it. No pin moves for it: the follow deploy builds `main`.
>
> - `record.json`'s active day records `works`, the revision of the works that claimed it. `gazette day` for a date whose active day records another revision refuses with exit 2, naming both revisions: a day is finished by the works that started it. A result and a release carry the revision as they do today.
> - `gazette inspect` answers the pre-start question on a newsroom not yet founded: it exits 0 and prints a record whose `day` is null when `record.json` does not exist, so the step tells "no record yet" from a failure of its own, which exits non-zero.
> - `rust-toolchain.toml` lists `x86_64-unknown-linux-musl` under `targets`, so the box installs the target with the toolchain and the static build is the repository's own declaration; the works links no C library on Linux, so the target costs it nothing.
> - `docs/operations.md`'s install section describes production as it will be: the guest builds the works from the canonical `main` of its own node and adopts it between days; `cargo install` remains the path for development and trials.
>
> The guard makes goal 2 hold even if a unit is run by hand against the wrong build.

The spec's third point holds with one qualification: the lockfile carries `ring` 0.17.14, whose C and assembly sources `cc` compiles for every target. A musl build therefore needs a C compiler for that target on the building machine; the infrastructure plan puts one on the compute box. The works' own declaration stays as the spec says.

## Global Constraints

- Work in the worktree `/var/mnt/scratch/worktrees/gazette-works/following-main`, branch `following-main`, based on `main` at db7c004. Build with `CARGO_TARGET_DIR=/var/mnt/bulk/work/following-main-target`; a target shared with another worktree swaps their binaries.
- Repository text, including comments and commit messages, is public copy for a reader who knows nothing of its history. It names no past case, trial, contract or decision.
- No new crate. The record keeps `#[serde(deny_unknown_fields)]`.
- Exit codes: a refused input or an execution error exits 2 with one `gazette: <reason>` line on standard error; a waiting day exits 1; a failed day exits 3 (`FAILED_DAY`).
- The works revision is `gazette::works_revision()`, compiled in from `GAZETTE_REVISION` or the checkout's `HEAD` by `crates/gazette/build.rs`; it is non-empty and has no whitespace.
- Before the patch merges, run from the repository root: `cargo test`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check` and `GAZETTE_COLORS=https://weforge.build/colors.css cargo test -p gazette --test palette`.

## Review Focus

1. **An active day from before this change carries no `works`.** It resumes under any works, and the record keeps the field absent rather than inventing a revision. Test in Task 1.
2. **`gazette inspect --date` on a vacant newsroom path.** No result can exist, so it still refuses with exit 2 and names the missing newsroom. Test in Task 2.
3. **`gazette inspect` on a directory that exists, is not empty and is not a newsroom.** It is not vacant, so the format-marker refusal still applies and exits 2. Test in Task 2.
4. **The refusal names both revisions.** An operator reading the journal must see which build claimed the day and which build refused. Test in Task 1 asserts both strings.
5. **`gazette abandon` under another works.** The works that claimed a day may be gone for good; abandonment stays unguarded so an operator can end such a day. Test in Task 1.

## Decisions this plan makes where the spec leaves the choice to the builder

- **The field** is `works: Option<String>` on `ActiveDay`, `#[serde(default, skip_serializing_if = "Option::is_none")]`. `ActiveDay::new` sets it to `Some(crate::works_revision().into())`. A `None` means the day was claimed by a works that did not record itself; the guard lets it resume.
- **The refusal** is in `claim` (`crates/gazette/src/day/mod.rs`), before the capture comparison. Its exact text:
  `day {date} was claimed by works {recorded}; this is works {current}; finish the day with the works that claimed it, or abandon it`
- **`gazette inspect` without `--date`** prints `Record::default()` when `crate::newsroom::vacant(&config.newsroom)?` is true, and founds nothing. With `--date` on a vacant path it refuses as it does today, since no result can exist there. A non-vacant path that is not a newsroom still refuses through `require_marker`.
- **The toolchain file** gains `targets = ["x86_64-unknown-linux-musl"]`. A standalone toolchain without `rustup` ignores the key, so the development build here is unchanged.

## File Structure

| File | Responsibility |
|---|---|
| `crates/gazette/src/record.rs` | `ActiveDay` gains `works` |
| `crates/gazette/src/day/mod.rs` | `claim` refuses a resume under another works |
| `crates/gazette/src/cli.rs` | `inspect` prints an empty record for a vacant newsroom |
| `crates/gazette/tests/recovery.rs` | The guard's tests, beside the interruption tests |
| `crates/gazette/tests/newsroom.rs` | The inspect tests |
| `rust-toolchain.toml` | The static target |
| `docs/operations.md` | Install, inspection, the record's `day.works`, upgrades |

---

### Task 1: The works that claims a day finishes it

**Files:**
- Modify: `crates/gazette/src/record.rs:49-68` (`ActiveDay`, `ActiveDay::new`)
- Modify: `crates/gazette/src/day/mod.rs:198-234` (`claim`)
- Modify: `docs/operations.md:114-117` and `docs/operations.md:489-493`
- Test: `crates/gazette/tests/recovery.rs`

**Interfaces:**
- Consumes: `World`, `crash_during`, `save_record`, `wait_gone`, `stderr` from `crates/gazette/tests/support/mod.rs` and `recovery.rs`; `gazette::works_revision()`.
- Produces: `ActiveDay.works: Option<String>`; the refusal text above.

- [ ] **Step 1: Write the failing tests in `crates/gazette/tests/recovery.rs`**

```rust
#[test]
fn a_new_day_records_the_works_that_claimed_it() {
    let world = World::new();
    world.plan(json!({"observer": "wait"}));
    let agent = crash_during(&world, "observer-1");
    assert_eq!(world.record()["day"]["works"], gazette::works_revision());
    world.release_agents();
    wait_gone(agent);
}

#[test]
fn a_day_claimed_by_another_works_is_refused() {
    let world = World::new();
    world.plan(json!({"observer": "wait"}));
    let agent = crash_during(&world, "observer-1");
    world.release_agents();
    wait_gone(agent);
    let other = "0123456789abcdef0123456789abcdef01234567";
    save_record(&world, |record| record["day"]["works"] = json!(other));
    let refused = world.day(DATE);
    assert_eq!(refused.status.code(), Some(2));
    let message = stderr(&refused);
    assert!(message.contains(other) && message.contains(gazette::works_revision()), "{message}");
    assert!(message.contains("finish the day with the works that claimed it, or abandon it"), "{message}");
    assert_eq!(world.record()["day"]["works"], other);
    // Abandonment is not guarded: the works that claimed the day may be gone.
    let config = world.config_arg().to_string();
    succeeded(&world.gazette(&["abandon", "--config", &config, "--date", DATE, "--reason", "its works is gone"]));
    assert!(world.record()["day"].is_null());
    assert_eq!(world.result(DATE)["outcome"], "abandoned");
}

#[test]
fn a_day_claimed_before_the_works_was_recorded_resumes() {
    let world = World::new();
    world.plan(json!({"observer": "wait"}));
    let agent = crash_during(&world, "observer-1");
    world.release_agents();
    wait_gone(agent);
    save_record(&world, |record| {
        record["day"].as_object_mut().unwrap().remove("works");
    });
    succeeded(&world.day(DATE));
    assert_eq!(world.result(DATE)["outcome"], "published");
}
```

- [ ] **Step 2: Run the tests to see them fail**

Run: `CARGO_TARGET_DIR=/var/mnt/bulk/work/following-main-target cargo test -p gazette --test recovery works -- --nocapture`
Expected: the first test fails on `record["day"]["works"]` being null; the second fails on its message, since the record refuses the unknown `works` field and that refusal names neither revision; the third passes, since a record without `works` is the record as it stands.

- [ ] **Step 3: Add the field in `crates/gazette/src/record.rs`**

On `ActiveDay`, after `date`:

```rust
/// The revision of the works that claimed the day. The day is finished
/// by that works.
#[serde(default, skip_serializing_if = "Option::is_none")]
pub works: Option<String>,
```

`ActiveDay::new` sets `works: Some(crate::works_revision().into())`.

- [ ] **Step 4: Refuse the resume in `claim` (`crates/gazette/src/day/mod.rs`)**

In the `Some(active) if active.date == *date` arm, before the capture comparison:

```rust
if let Some(recorded) = &active.works
    && recorded != crate::works_revision()
{
    return Err(Error::new(format!(
        "day {date} was claimed by works {recorded}; this is works {}; finish the day with the works that claimed it, or abandon it",
        crate::works_revision()
    )));
}
```

- [ ] **Step 5: Run the tests to see them pass**

Run: `CARGO_TARGET_DIR=/var/mnt/bulk/work/following-main-target cargo test -p gazette --test recovery`
Expected: PASS, including the existing interruption tests.

- [ ] **Step 6: Describe the field and the guard in `docs/operations.md`**

In the paragraph beginning "Inspection takes no newsroom lock." (line 114), after "`record.json` holds the active `day`,": add "the `works` revision that claimed it,". In "Retention and upgrades", replace the sentence "Finish or abandon active work before changing the installed binary." with:

> Finish or abandon active work before changing the installed binary. A day is finished by the works that claimed it: `gazette day` for a date whose active day records another works revision refuses with exit 2 and names both revisions; `gazette abandon` ends such a day under any works.

- [ ] **Step 7: Commit**

```bash
git add crates/gazette/src/record.rs crates/gazette/src/day/mod.rs crates/gazette/tests/recovery.rs docs/operations.md
git commit -m "Finish a day with the works that claimed it"
```

---

### Task 2: `gazette inspect` on a newsroom not yet founded

**Files:**
- Modify: `crates/gazette/src/cli.rs:272-296` (`inspect`)
- Modify: `docs/operations.md:107-117`
- Test: `crates/gazette/tests/newsroom.rs:108-118`

**Interfaces:**
- Consumes: `crate::newsroom::vacant(&Path) -> Result<bool>` (`pub(crate)`), `Record::default()`, `json::to_bytes`.
- Produces: on a vacant newsroom path and no `--date`, standard output is the JSON of `Record::default()` and the exit code is 0; the newsroom is not founded.

- [ ] **Step 1: Rewrite the test `inspect_founds_nothing_at_a_missing_path` in `crates/gazette/tests/newsroom.rs`**

```rust
#[test]
fn inspect_founds_nothing_at_a_missing_path() {
    let world = World::new();
    let config = world.config.to_str().unwrap().to_string();
    let record: Value =
        serde_json::from_slice(&succeeded(&world.gazette(&["inspect", "--config", &config])).stdout).unwrap();
    assert!(record["day"].is_null() && record["publication"].is_null());
    assert!(!world.newsroom.exists());
    let dated = world.gazette(&["inspect", "--config", &config, "--date", DATE]);
    assert_eq!(dated.status.code(), Some(2));
    assert!(stderr(&dated).contains("no newsroom exists"), "{}", stderr(&dated));
    fs::create_dir_all(world.newsroom.join("not-a-newsroom")).unwrap();
    let occupied = world.gazette(&["inspect", "--config", &config]);
    assert_eq!(occupied.status.code(), Some(2));
    assert!(stderr(&occupied).contains("is not a Gazette newsroom"), "{}", stderr(&occupied));
}
```

- [ ] **Step 2: Run the test to see it fail**

Run: `CARGO_TARGET_DIR=/var/mnt/bulk/work/following-main-target cargo test -p gazette --test newsroom inspect_founds_nothing`
Expected: FAIL at `succeeded(...)`, since inspect exits 2 today.

- [ ] **Step 3: Change `inspect` in `crates/gazette/src/cli.rs`**

Replace the leading `if !config.newsroom.exists()` refusal with: when `date.is_none()` and `crate::newsroom::vacant(&config.newsroom)?`, print `json::to_bytes(&Record::default())` and return `Ok(0)`; when `date.is_some()` and the path is vacant, keep the existing "no newsroom exists at …" refusal; otherwise read the record as today. `vacant` is `pub(crate)` in `crates/gazette/src/newsroom.rs`, reachable from `cli.rs`.

- [ ] **Step 4: Run the newsroom tests to see them pass**

Run: `CARGO_TARGET_DIR=/var/mnt/bulk/work/following-main-target cargo test -p gazette --test newsroom`
Expected: PASS.

- [ ] **Step 5: Describe inspection of an unfounded newsroom in `docs/operations.md`**

After the sentence "Inspection takes no newsroom lock." add: "On a newsroom path not yet founded, `gazette inspect` prints a record whose `day` is null and founds nothing; `gazette day` founds the newsroom."

- [ ] **Step 6: Commit**

```bash
git add crates/gazette/src/cli.rs crates/gazette/tests/newsroom.rs docs/operations.md
git commit -m "Print an empty record when inspecting a newsroom not yet founded"
```

---

### Task 3: The static target and the production install text

**Files:**
- Modify: `rust-toolchain.toml`
- Modify: `docs/operations.md:9-24` (Install)

**Interfaces:**
- Produces: a toolchain file whose `targets` names `x86_64-unknown-linux-musl`; the infrastructure plan's build command relies on it.

- [ ] **Step 1: Add the target to `rust-toolchain.toml`**

```toml
[toolchain]
channel = "1.98.0"
components = ["rustfmt", "clippy"]
targets = ["x86_64-unknown-linux-musl"]
profile = "minimal"
```

- [ ] **Step 2: Check the file parses and the development build is unchanged**

Run: `python3 -c 'import tomllib,sys; print(tomllib.load(open("rust-toolchain.toml","rb"))["toolchain"]["targets"])'`
Expected: `['x86_64-unknown-linux-musl']`

Run: `CARGO_TARGET_DIR=/var/mnt/bulk/work/following-main-target cargo build -p gazette`
Expected: a successful build. A machine without `rustup` or the musl standard library builds for its host as before; the static build itself is proved on the compute box by the infrastructure plan's gate.

- [ ] **Step 3: Rewrite the Install section's opening in `docs/operations.md`**

Replace the first paragraph of "Install" (the `cargo install` command and the sentence before it) with:

> In production the Gazette guest builds the works from the canonical `main` of gazette-works held by its own Radicle node, as a static `x86_64-unknown-linux-musl` executable, and adopts a new build between days. Install from a checkout for development and trials:
>
> ```sh
> cargo install --locked --path crates/gazette
> ```

Keep the rest of the section as it is.

- [ ] **Step 4: Commit**

```bash
git add rust-toolchain.toml docs/operations.md
git commit -m "Declare the static Linux target and describe the production build"
```

---

### Task 4: The repository's checks before the patch opens

- [ ] **Step 1: Run every check from the repository root**

```bash
export CARGO_TARGET_DIR=/var/mnt/bulk/work/following-main-target
cargo test
cargo clippy --all-targets -- -D warnings
cargo fmt --check
GAZETTE_COLORS=https://weforge.build/colors.css cargo test -p gazette --test palette
```

Expected: all pass.

- [ ] **Step 2: Hand to the finishing-branch skill**

The patch goes to `main` through Radicle as any gazette-works change. Its merge commit is the revision the infrastructure plan's test fixture pins.

## Sources

The design's sources, carried for the reader of this plan. Newman, *Building Microservices*, 2nd ed., "Separating Deployment from Release": a new version installed beside the old and switched only when it works; the works' guard is the service's side of that switch, refusing to let a day straddle two versions. Crossley, *Software Supply Chain Security*, ch. 5, "Repeatability and Reproducibility": record what was built and compare it where it arrives; the recorded `works` on the active day is that record on the newsroom's side.

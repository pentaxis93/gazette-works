# Switching to a checkout of gazette-craft

A newsroom founded without `[craft] path` keeps its craft in a private
repository, `craft/`, which the reader's editor has revised edition by
edition. This recipe makes that repository, learned commits and all, the
public repository `gazette-craft`, and moves the newsroom onto a checkout of
it. [The craft](operations.md#the-craft) describes how the works runs from the
checkout once the switch is done.

The switch changes the craft in three ways. Every skill sheds the form of a
filing, which the works states in each prompt, while keeping what the
newsroom learned. The tree takes the plugin layout the works reads from a
checkout. The memos leave it, since the record holds each one beside its
edition.

The switch runs inside the Gazette guest, between days, with the day's timer
off. Run every step in one root shell, in order, from `/`: each step sets the
shell variables later steps use, and a command run as `gazette` from a
directory it cannot read, such as root's home, fails where Git looks for a
repository there. Every command that reads or writes Gazette's files runs as
`gazette`, with Gazette's Radicle home and signing agent:

```sh
as_gazette() {
  sudo -u gazette env HOME=/var/lib/gazette \
    RAD_HOME=/var/lib/gazette/radicle \
    SSH_AUTH_SOCK=/run/gazette-agent/agent.sock \
    PATH=/run/current-system/sw/bin "$@"
}
STAGE=/var/lib/gazette/craft-staging
WORKS=/var/lib/gazette/works-staging
CHECKOUT=/var/lib/gazette/craft
TRIAL=/var/lib/gazette-craft-trial
cd /
```

| Path | What it is |
| --- | --- |
| `/etc/gazette/gazette.toml` | The works' configuration. |
| `/var/lib/gazette/newsroom/craft` | The newsroom's own craft, the source of the switch. It stays in place, and the works reads none of it once the key is set. |
| `/var/lib/gazette/record` | The record clone, which holds every delivered memo. |
| `$STAGE` | The clone the switch prepares, removed in step 7. |
| `$WORKS` | A clone of gazette-works holding the founding text the skills are merged with, removed in step 7. |
| `$CHECKOUT` | The checkout the works runs from, beside the record under `/var/lib/gazette`, which the guest's backup carries. |
| `$TRIAL` | The trial of step 9, outside the backup, removed once the first live day has been read. |

## 1. Confirm that no day is active and the build accepts the key

```sh
systemctl is-active gazette-day.timer gazette-day
as_gazette gazette inspect --config /etc/gazette/gazette.toml
```

Both units are `inactive`, and the record's `day` is `null` with no
unresolved delivery. Then check that the build the guest runs accepts
`[craft] path`, by reading a copy of the configuration that sets it:

```sh
cp /etc/gazette/gazette.toml /tmp/gazette-craft-check.toml
printf '\n[craft]\npath = "%s"\n' "$CHECKOUT" >>/tmp/gazette-craft-check.toml
chmod 0644 /tmp/gazette-craft-check.toml
as_gazette gazette inspect --config /tmp/gazette-craft-check.toml >/dev/null \
  && echo "the build accepts [craft] path"
rm /tmp/gazette-craft-check.toml
```

It prints `the build accepts [craft] path`. A build that refuses the key exits
2 and names it; let the guest adopt a newer build first.

Record the works revision the guest runs, and clone gazette-works from
Gazette's node, which holds it for the guest's builds:

```sh
REVISION=$(as_gazette gazette --version | cut -d' ' -f2)
as_gazette rad clone rad:z3uwKPq1r8VKRzdvFBNmyJbBouZUW "$WORKS"
as_gazette git -C "$WORKS" cat-file -e "$REVISION^{commit}" && echo "$REVISION"
```

The last command prints the revision.

## 2. Clone the newsroom's craft to a staging directory

```sh
as_gazette git clone --quiet /var/lib/gazette/newsroom/craft "$STAGE"
```

The clone carries the craft's whole history: the founding commit, every
revision the reader's editor made and any commit that brought the founding
skills up to a later works. Check that the record holds every memo before the
layout drops them:

```sh
for memo in "$STAGE"/memos/*.md; do
  date=$(basename "$memo" .md)
  as_gazette git -C /var/lib/gazette/record cat-file -e "main:editions/$date/memo.md" \
    || echo "the record has no memo for $date"
done
```

Nothing may be printed. A memo the record lacks is delivered to it before the
switch goes on.

## 3. Bring each skill to the works' founding text

Each skill keeps what the newsroom learned and takes the works' founding text
for everything else, by a three-way merge:

```sh
git merge-file <learned> <base> <works>
```

`<learned>` is the skill in the staging clone, which `git merge-file`
rewrites in place. `<works>` is the skill at `gazette/skills/` in `$WORKS` at
`$REVISION`. `<base>` is the works' text the newsroom's craft last took in. A
base older than the text the craft took in would count the works' own later
changes as learned edits.

The craft took the works' text in at its `Founding craft` commit, and again
at each later commit that brought its founding skills up to a newer works;
such a commit is titled `Bring the founding skills up to the works the
newsroom runs` and names that works revision, as `gazette-works <revision>`,
in its message. Set the base from the newest such commit, or from the
founding commit when there is none:

```sh
BROUGHT=$(as_gazette git -C "$STAGE" log -1 --format=%H \
  --grep='^Bring the founding skills up to the works' refs/heads/main)
if [ -n "$BROUGHT" ]; then
  BASE_REV=$(as_gazette git -C "$STAGE" show -s --format=%B "$BROUGHT" |
    grep -oE 'gazette-works [0-9a-f]{7,40}' | head -1 | cut -d' ' -f2)
  BASE_REV=$(as_gazette git -C "$WORKS" rev-parse --verify "$BASE_REV^{commit}")
  BASE_REPO=$WORKS BASE_PREFIX=gazette/
else
  BASE_REV=$(as_gazette git -C "$STAGE" rev-list --max-parents=0 refs/heads/main)
  BASE_REPO=$STAGE BASE_PREFIX=
fi
echo "base: $BASE_REPO at $BASE_REV"
```

It prints the base: `$WORKS` at the revision the newest such commit names,
or `$STAGE` at its founding commit. A `rev-parse` that fails means the
commit names no revision the works clone holds; stop and find the revision
before going on.

Write the merge script and run it:

```sh
cat >/tmp/merge-skills.sh <<'EOF'
#!/usr/bin/env bash
# Merges each skill of the staging clone with the works' founding text.
# Usage: merge-skills.sh STAGE WORKS REVISION BASE_REPO BASE_REV BASE_PREFIX
set -euo pipefail
stage=$1 works=$2 revision=$3 base_repo=$4 base_rev=$5 base_prefix=${6?}
scratch=$(mktemp -d)
git -C "$works" ls-tree -r --name-only "$revision" gazette/skills |
  sed 's|^gazette/||' | while read -r file; do
    git -C "$works" show "$revision:gazette/$file" >"$scratch/works"
    if [ ! -e "$stage/$file" ]; then
      mkdir -p "$(dirname "$stage/$file")"
      cp "$scratch/works" "$stage/$file"
      echo "added    $file"
      continue
    fi
    git -C "$base_repo" show "$base_rev:$base_prefix$file" >"$scratch/base" 2>/dev/null ||
      : >"$scratch/base"
    status=0
    git merge-file -L newsroom -L founding -L works \
      "$stage/$file" "$scratch/base" "$scratch/works" || status=$?
    if [ "$status" -eq 0 ]; then
      echo "merged   $file"
    elif [ "$status" -lt 128 ]; then
      echo "conflict $file"
    else
      echo "failed   $file" >&2
      exit 1
    fi
  done
git -C "$stage" ls-files skills | while read -r file; do
  git -C "$works" cat-file -e "$revision:gazette/$file" 2>/dev/null && continue
  if git -C "$base_repo" show "$base_rev:$base_prefix$file" >"$scratch/base" 2>/dev/null; then
    if cmp -s "$scratch/base" "$stage/$file"; then
      rm "$stage/$file"
      echo "retired  $file"
    else
      echo "kept     $file"
    fi
  else
    echo "learned  $file"
  fi
done
rm -r "$scratch"
EOF
chmod 0644 /tmp/merge-skills.sh
as_gazette bash /tmp/merge-skills.sh "$STAGE" "$WORKS" "$REVISION" \
  "$BASE_REPO" "$BASE_REV" "$BASE_PREFIX"
```

It prints one line per skill. `merged` and `added` need nothing more. A skill
marked `conflict` holds conflict markers where the newsroom's learned text and
the works' founding text changed the same lines: resolve each in favour of the
learned judgment, with every sentence of form removed. A skill marked
`learned` is one the newsroom added; it keeps its text, read for form in the
same way. A skill marked `retired` is a founding skill the works has since
removed and the newsroom never changed; the script removes it. One marked
`kept` is a founding skill the works has since removed that the newsroom
revised; it keeps the newsroom's text, read for form like a learned skill, so
what the newsroom learned in it carries over. Form is anything about the shape
of a filing: a label, a section title, a paragraph order or a count rule. A
skill names the part of a filing it speaks of by what it holds, such as "the
sources the findings rest on", as the founding skills at `$REVISION` do. Edit
the files as `gazette`, for example with `as_gazette vi "$STAGE/<file>"`.

Then check the staging clone:

```sh
grep -rnE '^(<<<<<<<|=======|>>>>>>>)' "$STAGE/skills"
grep -rnF -e '**What the records establish.**' -e '**What they do not.**' \
  -e '**Checked by.**' -e '## Material findings' -e '## Checks that held' \
  -e '# Filing' "$STAGE/skills"
```

Neither may print anything. The second applies the rule by which the
reader's editor's acceptance refuses a skill: no line states, anywhere in it,
a label or heading the works checks, the labels and titles
`findings::reserved()` names in `crates/gazette/src/findings.rs` at
`$REVISION`, or `# Filing`.

Commit the result, signed with Gazette's key:

```sh
sign() {
  as_gazette git -C "$STAGE" -c gpg.format=ssh \
    -c "user.signingkey=key::$(as_gazette rad self --ssh-key)" \
    -c user.name=Gazette -c user.email=gazette@weforge.build "$@"
}
sign add --all skills
sign commit --quiet -S -m "Bring the skills to the works' founding text"
```

## 4. Lay the tree out as the plugin

The checkout's layout gives each role's shift skill the role's name and each
technique the role's name and its own, and opens every skill with
frontmatter naming and describing it. The description is the skill's
description line, the first line of text under its title.

```sh
cat >/tmp/lay-out.sh <<'EOF'
#!/usr/bin/env bash
# Moves skills/<role>/<name>/SKILL.md to the plugin's paths with frontmatter.
set -euo pipefail
cd "$1"
for file in skills/*/*/SKILL.md; do
  directory=$(dirname "$file")
  role=$(basename "$(dirname "$directory")")
  name=$(basename "$directory")
  if [ "$name" = shift ]; then plugin=$role; else plugin=$role-$name; fi
  description=$(awk 'NF && $1 !~ /^#/ { sub(/^[ \t]+/, ""); sub(/[ \t]+$/, ""); print; exit }' "$file")
  text=$(mktemp)
  { printf -- '---\nname: %s\ndescription: %s\n---\n\n' "$plugin" "$description"
    cat "$file"; } >"$text"
  git rm --quiet "$file"
  mkdir -p "skills/$plugin"
  mv "$text" "skills/$plugin/SKILL.md"
done
git rm -r --quiet --ignore-unmatch memos
EOF
chmod 0644 /tmp/lay-out.sh
as_gazette bash /tmp/lay-out.sh "$STAGE"
grep -h '^description: ' "$STAGE"/skills/*/SKILL.md | grep -E '^description: ["'"'"']|: .*: '
```

The last command prints nothing. A description it prints holds `: ` or opens
with a quotation mark; reword it in that skill's frontmatter, since a harness
reads the frontmatter as YAML.

Add what the works carries beside the skills, from `$WORKS` at `$REVISION`:
the charter, the interview brief and the desk's exercises.

```sh
as_gazette sh -c "git -C '$WORKS' show '$REVISION:gazette/charter.md' >'$STAGE/charter.md'"
as_gazette sh -c "git -C '$WORKS' show '$REVISION:gazette/interview.md' >'$STAGE/interview.md'"
as_gazette sh -c "git -C '$WORKS' archive '$REVISION' gazette/exercises/desk | tar -x -C '$STAGE' --strip-components=1"
```

In the checkout, an exercise is named by its directory, so the section
"Running an exercise" in `exercises/desk/README.md` takes the checkout's form:

````sh
cat >/tmp/running-an-exercise.md <<'EOF'
## Running an exercise

Run the command with a configuration whose `[craft] path` names a checkout of
this repository, and a new output directory:

```sh
gazette exercise --exercise contenders --output /tmp/gazette-desk-contenders --config <configuration>
gazette exercise --exercise silent-forge --output /tmp/gazette-desk-silent-forge --config <configuration>
```

`--config` also names the configuration whose Radicle home, record and
signing agent the desk's confinement hides.

The command reads `budget.md` and `snapshot.md` from the exercise's directory
at the checkout's `main`, with the charter, reader page and desk skills
beside it there and the desk's binding from the installed binary. The bound
agent harness must be installed and ready to run. The exercise supplies an
initial-survey comparison as the day's changes and a page of what Gazette has
published that says it has published nothing, and starts with no yesterday's
memo.
EOF
awk -v section=/tmp/running-an-exercise.md '
  /^## Running an exercise$/ { while ((getline line < section) > 0) print line; print ""; skip = 1; next }
  /^## / { skip = 0 }
  !skip' "$STAGE/exercises/desk/README.md" >/tmp/desk-readme.md
chmod 0644 /tmp/desk-readme.md
as_gazette cp /tmp/desk-readme.md "$STAGE/exercises/desk/README.md"
rm /tmp/running-an-exercise.md /tmp/desk-readme.md
grep -n 'gazette exercise' "$STAGE/exercises/desk/README.md"
````

The last command prints the two commands naming `contenders` and
`silent-forge`.

Write the plugin's manifests:

```sh
as_gazette mkdir -p "$STAGE/.claude-plugin" "$STAGE/.codex-plugin"
as_gazette tee "$STAGE/.claude-plugin/marketplace.json" >/dev/null <<'EOF'
{
  "name": "gazette",
  "owner": {"name": "Gazette"},
  "plugins": [
    {"name": "gazette", "source": "./"}
  ]
}
EOF
for manifest in .claude-plugin/plugin.json .codex-plugin/plugin.json; do
  as_gazette tee "$STAGE/$manifest" >/dev/null <<'EOF'
{
  "name": "gazette",
  "description": "The craft of Gazette's newsroom: the charter, the reader page and what each role reads before it judges.",
  "skills": ["./skills"]
}
EOF
done
```

Check the tree and commit it:

```sh
as_gazette git -C "$STAGE" status --short
ls "$STAGE/skills"
sign add --all
sign commit --quiet -S -m "Lay the craft out as the gazette plugin"
```

`ls` lists a directory per role and one per technique, such as `reporter` and
`reporter-interview`, and nothing else; no `memos/` remains.

## 5. Say how a patch reaches the paper

`AGENTS.md` tells every contributor, agent or person, what the repository is
and how a change reaches the paper:

```sh
as_gazette tee "$STAGE/AGENTS.md" >/dev/null <<'EOF'
# gazette-craft

The craft of Gazette's newsroom: what each of its roles reads before it
judges. Gazette is a newspaper staffed by agents, at
https://gazette.weforge.build. Its works, gazette-works, runs each day from
Gazette's `main` of this repository and names the commit in that edition's
notebook.

- `charter.md` is the paper's charter, and `reader.md` its reader page.
- `interview.md` is the brief an interviewed subject's agent answers from.
- `skills/<role>/SKILL.md` is a role's shift skill, and
  `skills/<role>-<technique>/SKILL.md` one of its techniques. Each opens with
  frontmatter naming and describing it, and the plugin `gazette`, in
  `.claude-plugin/` and `.codex-plugin/`, lists them.
- `exercises/desk/<name>/` is a prepared budget on which the desk's news
  conference runs alone.

A skill states judgment and technique. The form of a filing, its labels,
sections, order and counts, belongs to gazette-works, which states it in each
prompt's `# Filing` section; Gazette refuses a revised skill that states a
label it checks.

Gazette's reader's editor revises the craft after each edition, in a commit
signed with Gazette's key on Gazette's `main`. Developers change it by patch.
A patch is based on Gazette's `main`, the delegate head the paper runs, and
merged onto it. Gazette is the delegate named `Gazette` in
`rad inspect --delegates`; add it as a remote with
`rad remote add <its DID> --name gazette` and branch from `gazette/main`.
The reader's editor commits once a day, after the edition, so a patch merged
onto Gazette's tip reaches the paper at the next day's start by
fast-forward. A merge from any other base waits for the reader's editor's
next shift, which merges it into Gazette's `main` and, where the two
conflict, keeps the developers' side.
EOF
sign add AGENTS.md
sign commit --quiet -S -m "Say how a patch to the craft reaches the paper"
as_gazette git -C "$STAGE" log --oneline -3
```

The log shows the three commits of steps 3 to 5.

## 6. Publish gazette-craft

Initialise the staging clone as a public Radicle repository under Gazette's
identity, make the developers delegates beside Gazette at threshold one, and
announce it:

```sh
cd "$STAGE"
as_gazette rad init --name gazette-craft \
  --description "The craft of Gazette's newsroom" \
  --default-branch main --public --no-confirm
RID=$(as_gazette rad inspect --rid)
as_gazette rad id update --repo "$RID" \
  --title "Add the developers as delegates" \
  --description "Babbie, mani and oreb change the craft by patch; Gazette by the reader's editor's commits." \
  --delegate did:key:z6Mkj8Xj5E73628Jhxv2JgTkhWqPod7LNqZsiw9JP5kC6JBD \
  --delegate did:key:z6MkjhPJfa5NTXyCzafzYns8BgQVois3BDxjPm8oJhbduf5F \
  --delegate did:key:z6MkvmyaPn1RRY3T2CcRxRWQjCgkapnVbQSdyzKRpAiMZgjh \
  --threshold 1
as_gazette rad sync "$RID" --announce
as_gazette rad inspect "$RID" --delegates
echo "RID=$RID SIGNER=$(as_gazette rad self --nid)"
cd /
```

`rad inspect` lists four delegates: Gazette, babbie, mani and oreb. The last
command prints a line setting `RID` and `SIGNER`, Gazette's node ID. The
notebook links each edition's craft revision to the repository's home on the
seed, so register the repository there: in a root shell in the seed guest,
run that printed line, then:

```sh
sudo -u seed registry --ledger /var/lib/weforge-seed/ledger/registry.sqlite3 \
  --rad-home /var/lib/radicle --rad /run/current-system/sw/bin/rad \
  add "$RID" --signer "$SIGNER"
sudo -u seed registry --ledger /var/lib/weforge-seed/ledger/registry.sqlite3 \
  --rad-home /var/lib/radicle status "$RID" \
  --public-host seed.weforge.build --explorer-url https://weforge.build
```

Repeat the status command until its `pending` is null.

## 7. Clone the checkout

```sh
as_gazette rad clone "$RID" "$CHECKOUT"
as_gazette git -C "$CHECKOUT" remote -v
```

The checkout needs a `rad` remote, Gazette's own, and one remote for each of
babbie, mani and oreb, which the works fetches as the developers' heads. Add
each developer's that the clone did not:

```sh
cd "$CHECKOUT"
for developer in \
  babbie=z6Mkj8Xj5E73628Jhxv2JgTkhWqPod7LNqZsiw9JP5kC6JBD \
  mani=z6MkjhPJfa5NTXyCzafzYns8BgQVois3BDxjPm8oJhbduf5F \
  oreb=z6MkvmyaPn1RRY3T2CcRxRWQjCgkapnVbQSdyzKRpAiMZgjh; do
  nid=${developer#*=}
  as_gazette git remote -v | grep -q "$nid" ||
    as_gazette rad remote add "did:key:$nid" --name "${developer%%=*}"
done
as_gazette git remote
cd /
```

`git remote` lists `rad` and a remote for each developer.

Check that the checkout's `main` is the staging clone's and that its Git
metadata is a directory inside it, then remove the staging clones:

```sh
test "$(as_gazette git -C "$CHECKOUT" rev-parse main)" = \
  "$(as_gazette git -C "$STAGE" rev-parse main)" && echo "main matches"
test -d "$CHECKOUT/.git" && echo "metadata inside"
rm -r "$STAGE" "$WORKS"
```

## 8. Name the checkout in the configuration

In weforge-infra, add the key to the guest's `gazette.toml`, the
`environment.etc."gazette/gazette.toml".text` of
`os/guest/gazette/default.nix`, after its `[record]` table:

```toml
[craft]
path = "${home}/craft"
```

Deploy `metal-1` with `weforge.gazette.scheduled` still off, then check in the
guest:

```sh
grep -A1 '^\[craft\]' /etc/gazette/gazette.toml
as_gazette gazette inspect --config /etc/gazette/gazette.toml >/dev/null && echo "configuration accepted"
systemctl is-active gazette-day.timer
```

The configuration names `/var/lib/gazette/craft`, the works accepts it, and
the timer stays `inactive`.

## 9. Run a trial day on a copy of the newsroom

A trial proves the checkout before the timer goes back on. It runs a day on
copies of the newsroom and the checkout, under a trial identity with a node
of its own that connects to nothing, a record of its own and a site that does
not exist, so it publishes nowhere. The day runs from a capture of today's
live material and goes as far as the press, which stops when it cannot read
the trial's site back.

Prepare the trial's directory, copies and identity:

```sh
du -sh /var/lib/gazette/newsroom; df -h /var/lib
install -d -o gazette -g gazette -m 0700 "$TRIAL" "$TRIAL/agent"
cp -a /var/lib/gazette/newsroom "$TRIAL/newsroom"
cp -a "$CHECKOUT" "$TRIAL/craft"
as_gazette env RAD_HOME="$TRIAL/radicle" RAD_PASSPHRASE= rad auth --alias Gazette
TRIAL_DID=$(as_gazette env RAD_HOME="$TRIAL/radicle" rad self --did)
```

The free space must exceed the newsroom's size. The trial's node listens on
nothing, connects to nobody and seeds nothing:

```sh
as_gazette tee "$TRIAL/radicle/config.json" >/dev/null <<'EOF'
{
  "publicExplorer": "https://radicle.network/nodes/$host/$rid$path",
  "preferredSeeds": [],
  "node": {
    "alias": "Gazette",
    "listen": [],
    "peers": {"type": "static"},
    "connect": [],
    "externalAddresses": [],
    "network": "main",
    "relay": "auto",
    "seedingPolicy": {"default": "block"}
  }
}
EOF
as_gazette env RAD_HOME="$TRIAL/radicle" rad node start
as_gazette env RAD_HOME="$TRIAL/radicle" rad node status
as_gazette ssh-agent -a "$TRIAL/agent/agent.sock" >/dev/null
as_gazette env SSH_AUTH_SOCK="$TRIAL/agent/agent.sock" ssh-add "$TRIAL/radicle/keys/radicle"
```

`rad node status` reports the node running.

The copied newsroom carries the record's import, which `gazette import` would
take as done; move it aside so the import founds the trial's own record:

```sh
install -d -o gazette -g gazette "$TRIAL/live-import"
mv "$TRIAL/newsroom/publications/import" "$TRIAL/live-import/import"
for intent in "$TRIAL"/newsroom/publications/*/import-intent.json; do
  [ -e "$intent" ] || continue
  action=$(basename "$(dirname "$intent")")
  install -d -o gazette -g gazette "$TRIAL/live-import/$action"
  mv "$intent" "$(dirname "$intent")/import-receipt.json" "$TRIAL/live-import/$action/"
done
```

Write the trial's configuration. Its seed is the live one, read only through
the capture; its identity, record, agent, site and craft are the trial's:

```sh
as_gazette tee "$TRIAL/gazette.toml" >/dev/null <<EOF
[seed]
base_url = "https://seed.weforge.build"
site_url = "https://weforge.build"
node_id = "z6MkusZXALaFL46hkVKbJEXNV3VHz3yd2qNBdD6t6rt8RHo2"

[identity]
rad_home = "$TRIAL/radicle"
public_key = "$TRIAL_DID"
alias = "Gazette"

[newsroom]
path = "$TRIAL/newsroom"

[publication]
public_base_url = "https://gazette-trial.invalid"
trial = true

[record]
path = "$TRIAL/record"
agent = "$TRIAL/agent/agent.sock"

[craft]
path = "$TRIAL/craft"
EOF
```

Found the trial's record, capture today's material and run the day, dated
after the newsroom's latest closed day:

```sh
as_gazette gazette import --config "$TRIAL/gazette.toml"
as_gazette gazette capture \
  --seed-url https://seed.weforge.build \
  --node-id z6MkusZXALaFL46hkVKbJEXNV3VHz3yd2qNBdD6t6rt8RHo2 \
  --site-url https://weforge.build \
  --output "$TRIAL/capture"
DATE=$(date -u -d tomorrow +%F)
systemd-run --unit=gazette-craft-trial --uid=gazette --gid=gazette \
  -p WorkingDirectory="$TRIAL" -p NoNewPrivileges=yes \
  -p PrivateTmp=yes -p ProtectSystem=full \
  -E HOME=/var/lib/gazette -E RAD_HOME="$TRIAL/radicle" \
  -E PATH=/run/current-system/sw/bin \
  /run/current-system/sw/bin/gazette day --config "$TRIAL/gazette.toml" \
  --date "$DATE" --capture "$TRIAL/capture"
journalctl -fu gazette-craft-trial
```

The import prints the trial record's `main` and `pages` and registers it as a
private repository on the trial's node. The day runs for about an hour and
ends with exit 1 and a line that the delivery is pending because the site
`https://gazette-trial.invalid` cannot be read. Then check what it proves:

```sh
as_gazette git -C "$TRIAL/craft" rev-parse main
as_gazette gazette inspect --config "$TRIAL/gazette.toml" |
  grep -E '"(craft|craft_note|result)":' | sort | uniq -c
grep -L '^# Filing' "$TRIAL"/newsroom/days/"$DATE"/tasks/*/attempt-*/prompt.txt
grep -L "^# Yesterday's memo" "$TRIAL"/newsroom/days/"$DATE"/tasks/*/attempt-*/prompt.txt
grep -H -A2 "^# Yesterday's memo" "$TRIAL"/newsroom/days/"$DATE"/tasks/*/attempt-*/prompt.txt |
  grep -E -- '-None\.$'
grep -lE '^(name|description): ' "$TRIAL"/newsroom/days/"$DATE"/tasks/*/attempt-*/prompt.txt
as_gazette git -C "$TRIAL/record" grep -h '"craft":' main -- "editions/$DATE" | sort -u
```

- The day's `craft` is the commit the first command printed: the works read
  the copied checkout, and the craft revision the day ran on is that commit.
- `craft_note` names the failed `rad sync --fetch` and fetch of the
  developers, since the trial's node connects to nothing, and says the day
  ran on `main`.
- Every `result` is `accepted`; none is `failed`.
- The four `grep` searches of the prompts print nothing: every prompt has
  a `# Filing` section and yesterday's memo, which the works reads from the
  record, in place of `None.`, and no skill's frontmatter reached a prompt.
- The edition's notebook records in the trial's record name the same commit.

Stop the trial's node and agent:

```sh
as_gazette env RAD_HOME="$TRIAL/radicle" rad node stop
pkill -u gazette -f "ssh-agent -a $TRIAL/agent/agent.sock"
```

When any of these checks fails, back out rather than turn the timer on. In
weforge-infra, remove the `[craft]` table from the guest's `gazette.toml`
and deploy `metal-1`, with `weforge.gazette.scheduled` as it was before the
switch. No step of the switch touches the newsroom's own `craft/`, so the
newsroom resumes on it at its next day, and the reader's editor goes on
committing there.

Correct the cause, then run the switch again. While no day has run since the
back-out, `craft/` is as step 2 cloned it, so the run starts again at the step
the cause lies in. Once a day has run, `craft/` holds learning the published
gazette-craft lacks, so the run starts again at step 2, with fresh staging
clones and the old checkout removed (`rm -r "$CHECKOUT"`). Step 6 then keeps
the repository already published: skip its `rad init`, identity update and
registration, and set `RID` to the ID it printed. In step 7, after adding the
developers' remotes, replace the checkout's `main` with the staging clone's
and announce it, then run that step's checks:

```sh
as_gazette git -C "$CHECKOUT" fetch "$STAGE" main
as_gazette git -C "$CHECKOUT" reset --hard FETCH_HEAD
as_gazette git -C "$CHECKOUT" push --force rad main
as_gazette rad sync "$RID" --announce
```

Until the first live day runs from the checkout, no notebook names a commit of
gazette-craft, so replacing its `main` loses nothing a reader can follow.

Keep `$TRIAL` until the first live day has been read, then remove it with
`rm -r "$TRIAL"`.

## 10. Turn the timer on

The trial ends at the press, so the first live day's memo shift is the first
real signed merge and push on Radicle: the first commit signed with Gazette's
key that reaches its namespace of gazette-craft through git-remote-rad, the
first announcement of it, and, once a revision has waited on an `unmerged/`
branch, the first deletion of one. Nothing on that path fails the day, so the
day closes either way, and its result says what reached the network.

In weforge-infra, set `weforge.gazette.scheduled` on for `metal-1` and deploy.
The timer starts the next day at 00:00 UTC; watch it there rather than
starting it by hand:

```sh
systemctl is-active gazette-day.timer
journalctl -fu gazette-day
```

When the day has closed, read its result and its notebook:

```sh
DATE=$(date -u +%F)
as_gazette gazette inspect --config /etc/gazette/gazette.toml --date "$DATE" |
  grep -E -A3 '"craft(_note)?":'
as_gazette git -C /var/lib/gazette/record grep -h '"craft":' main -- "editions/$DATE" | sort -u
cd "$CHECKOUT" && as_gazette rad sync status; cd /
```

As the day closes, the journal prints the day's `craft_note`, if it has one,
as a `gazette:` line; this day should print none. The result's
`craft` is `"pushed"` with the revision `main` was pushed at, and it has no
`craft_note`. The edition's notebook records name the craft revision the day
ran on. `rad sync status` shows the seed holding Gazette's `main` of
gazette-craft at that revision.

A first push that did not land shows in the same places. A `craft` of
`"refused"` gives git-remote-rad's reason for the push of `main`. A
`craft_note` names a failed fetch, a refused push of an `unmerged/` branch,
a failed `rad sync --announce` or a failed deletion of an `unmerged/` branch,
each with the message of the command that failed. In each case the commits
stay on the checkout's `main`, the next day runs on them and its memo shift
pushes them again; correct the cause before then.

# Two days from prepared sources

These captures give a newsroom the same reporting material on repeated runs.
The repositories, people, organisations and events are plainly hypothetical.
Start before observation and read the resulting front page as a stranger. Judge
what the paper has found and what makes it worth reading.

The incident day holds Linen's routine 1.4.1 release beside Quay spool's issue
record. A warehouse operator reports missing manifests, missed transport and
an invoice; a maintainer describes a reproduction and the limits of recovery.
The quiet day holds Waymark's one documentation commit. Its published statistics
have the same totals on two successive days. The newsroom chooses the treatment
and length of each paper from the sources.

Build `gazette` and `gazette-fakes`, then put their directory on `PATH`. Preparation
needs Git and POSIX shell utilities. From the repository root:

```sh
CARGO_INCREMENTAL=0 CARGO_TARGET_DIR=/tmp/cargo-target-gazette cargo build -p gazette -p gazette-fakes
export PATH="/tmp/cargo-target-gazette/debug:$PATH"
mkdir -p /var/mnt/scratch/work/newspaper-day
gazette/exercises/days/incident/prepare.sh /var/mnt/scratch/work/newspaper-day/incident-capture
gazette/exercises/days/quiet/prepare.sh /var/mnt/scratch/work/newspaper-day/quiet-capture
```

Choose an output path that does not exist and whose parent exists. Each script
makes dated Git commits from `repositories/`, substitutes their object IDs into
`seed.json`, and serves the seed and `site/` locally while capturing them. It
stops both servers and removes its working directory when it exits. Each output
contains `baseline.json`, retained evidence, bare repositories in `sources/`,
and the site capture including `site/stats.json` and `site/pages/`. Git objects
and source text repeat exactly; capture timestamps and local server ports record
the particular collection.

Use a configuration whose publication host and public URL point to the site
that should carry the trial edition, and set `trial = true` in its `[publication]` section. The configured seed must
be reachable when founding a fresh newsroom. Once founded, a day from a capture
uses the retained material:

```sh
gazette day --config trial.toml --date 2026-10-15 \
  --capture /var/mnt/scratch/work/newspaper-day/incident-capture
```

For the quiet material, supply `quiet-capture` instead. Use a separate newsroom
for each independent reading of a day. To resume an interrupted day, give the
same date and capture path. Keep the capture directory available until that day
has finished.

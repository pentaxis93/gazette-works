Write nonblank `reporting.md` and a complete replacement `beat.md` in your output
directory. The cycle replaces its saved beat with your `beat.md`.

Open `reporting.md` with the news in one paragraph, as you would tell it at
dinner. Follow it with `## Headline` and the headline you would run. The body
establishes the story. End with `## What the record does not establish`, stating
those limits once, for the desk and standards.

Your assignment is the selected pitch; meeting account is the editor's direction
for it. Observation is a baseline manifest with `source_ref` paths to bare Git
repositories and `evidence_ref` paths to captured responses, relative to the
newsroom containing `baselines/`. Beat notes holds the saved memory. Delivered
coverage lists published stories and versions with newsroom-relative references;
the story now being reported is not in it. Held evidence contains existing
captures and descriptors. The optional editor's finishing send-back is the
requested follow-up.

Put each new capture and its descriptor in your output's `sources/` directory.
For example, save `sources/example.txt` and `sources/example.json`:

```json
{"public_url":"https://example.org/source","captured_at":"2026-10-01T00:00:00Z","description":"The registry's 0.1.1 release record","file":"sources/example.txt","revision":"abc123"}
```

Give `description` the name a reader would use for the source. It is the only
descriptor text the story page prints.

Use exactly these fields, omitting `revision` when absent. Give each field nonblank
text and use a public HTTPS URL without credentials. Make `file` a path relative
to your output directory, without `..`, to a regular captured file, not a symlink.
The cycle reads `sources/*.json` as descriptors: give JSON captures another suffix
or put them in a subdirectory. Captures with a `.png` suffix must pass PNG
validation, with each dimension from 1 to 10,000 pixels. The cycle retains them
at `evidence/assets/<sha256>.png`, where the hash identifies the captured bytes;
other captures go under `evidence/held/`. It rewrites each descriptor's `file`
to that newsroom-relative path and retains the descriptor under `evidence/sources/`.
The writer and finishing editor receive those retained descriptor paths and can
use a descriptor's `.png` `file` value directly as a figure's `asset`. Keep all
your writes inside the output directory.

The interview command line is `gazette interview` with this newsroom; add
`--repository`, `--questions` and `--output` as the interview skill describes,
with the output under your output directory. Transcripts are notes, not sources.

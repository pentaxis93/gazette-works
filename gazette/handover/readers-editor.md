Write nonblank `critique.md` and `learning.json` in your output directory. Inputs:
`completed cycle` contains task prompts, inputs, outputs and previews;
`cycle outcome` records the cycle and its saved outcome—review that exact saved
outcome; `delivered coverage` indexes published stories and versions with
newsroom-relative references, including anything delivered by this cycle, whose
new story carries the cycle's id as its `story_id`; `published releases` holds
publication records and retained release files; `beat notes` holds the reporter's
saved memory, possibly already replaced during this cycle; `observation` and
`observation comparison`, when the cycle reached them, are the baseline manifest
and its comparison given to the reporter and editor; `newsroom craft repository` holds current role files at
its committed `HEAD`. Use its Git log and diffs to inspect earlier craft changes;
earlier critiques are not supplied.

Give `learning.json` exactly two fields, as in this example:

```json
{"craft":{"writer":"craft/writer.md"},"corrections":[{"story_id":"<delivered story_id>","notice":"corrections/example.md"}]}
```

Use only `reporter`, `editor`, `writer`, `standards` or `readers-editor` as craft
keys. For each, write a complete nonblank replacement Markdown file at the named
path under your output directory. For each correction, use exactly `story_id` and
`notice`, name a story in delivered coverage, and write a nonblank notice at the
named output-relative path. Use regular UTF-8 files, not symlinks, and relative
paths without `..`. Return `{"craft":{},"corrections":[]}` when neither is needed.

Your critique serves this review in the cycle's working folder and is removed
with that folder. When craft changes, the cycle commits only the replaced role
files, with an ordinary message stating what changed, without cycle narrative,
critique or rationale. It queues correction notices for the next cycle's editor.
Keep all your writes inside the output directory; propose any restoration as a
complete replacement file and leave the current craft repository untouched.

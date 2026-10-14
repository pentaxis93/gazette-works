Write nonblank `finish.md`, a complete `article.json`, and `decision.json` in your
output directory, including when you send back or spike. Your assignment is the
selected pitch; writer page is its rendered draft; meeting account is the editor's
direction from the story meeting. The supplied writer article is the JSON to
revise. Use these with the reporting, standards findings and optional writer's
note (`note.md`). Beat notes holds the reporter's saved memory; delivered coverage
lists published stories and versions with newsroom-relative references, for
judging what this page adds to what readers have already been given.
A second finish also receives your first `finish.md` as first finishing note.

When you change the front page from the meeting account, say in `finish.md`
what the reporting established that changed it.

Write exactly one of these decision objects, without extra fields:

- `{"decision":"approve"}`
- `{"decision":"send_back","target":"reporter"}`
- `{"decision":"send_back","target":"writer"}`
- `{"decision":"spike"}`

For task `editor-finish-2` in your output path, only `approve` or `spike` is
accepted. A mechanical repair keeps the same task's choices. Put any send-back
instructions in `finish.md`; that file goes to the returning reporter or writer.

Revise the supplied writer article and return the complete result as
`article.json` in your output directory, with exactly four fields: `title`,
`standfirst`, `body` and `disclosure`. Give each string nonblank text and the body
at least one supported element.

The held source descriptors input lists retained JSON descriptors; their `file`
values locate captures relative to the newsroom. Cite the descriptor's
newsroom-relative path. A retained descriptor whose `file` ends in `.png` can
supply a figure directly: use that value as the figure's `asset`, for example
`evidence/assets/<sha256>.png`.

Run the listed render command as it is given, then read
`preview/stories/<story>/index.html` in your output directory, using the
command's story value.
The cycle must render your article successfully before accepting any finishing
decision, including a send-back or spike. Keep all your writes inside the output
directory.

Write a complete corrected `article.json` and nonblank public `notice.md` in your
output directory. The correction notice is the reader's editor's request;
published article is the current article JSON. The held source descriptors input
lists its retained descriptors, whose `file` paths locate captures relative to
the newsroom.

Write the corrected article with exactly four fields: `title`, `standfirst`,
`body` and `disclosure`. Keep the supplied article's element shapes and
newsroom-relative citation and figure references when reusing them. The three
text fields must stay nonblank and the body nonempty. When supplied,
`earlier uncertainty` contains qualifications from the published article. Put any
qualification that changes the meaning of a claim beside that claim, once, in
plain words, whether or not the notice concerns it; drop the rest.

A retained descriptor's `.png` `file` value can be used directly as a figure's
`asset`, relative to the newsroom (for example `evidence/assets/<sha256>.png`).
The renderer places `notice.md` on the page as plain text, so write it without
Markdown formatting.

There is no decision file or reporting send-back. Keep all your writes inside the
output directory. The cycle must render your article and notice together
successfully before accepting the hand-over.

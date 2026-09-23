Write a complete corrected `article.json` and nonblank public `notice.md` in your
output directory. The correction notice is the reader's editor's request;
published article is the current article JSON. The held source descriptors input
lists its retained descriptors, whose `file` paths locate captures relative to
the newsroom.

Use the same article shape as the supplied published JSON: exactly `title`,
`standfirst`, `body`, `uncertainty` and `disclosure`. Keep its element shapes and
newsroom-relative citation and figure references when reusing them. The four text
fields must stay nonblank and the body nonempty. A retained descriptor's `.png`
`file` value can be used directly as a figure's `asset`, relative to the newsroom
(for example `evidence/assets/<sha256>.png`). The renderer places `notice.md` on
the page as plain text, so write it without Markdown formatting.

There is no decision file or reporting send-back. Keep all your writes inside the
output directory. The cycle must render your article and notice together
successfully before accepting the hand-over.

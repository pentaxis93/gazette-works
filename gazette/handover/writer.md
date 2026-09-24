Write `article.json` in your output directory. You may also leave a nonblank,
readable UTF-8 `note.md` for the finishing editor; use a regular file, not a symlink.
Your assignment is the selected pitch; meeting account is the editor's direction
for it; reporting is the reporter's account. Delivered coverage lists published
stories and versions, with references relative to the newsroom containing
`coverage.json`, for retrieving earlier articles. The held source descriptors input lists retained JSON descriptors whose `file` paths
locate captures relative to the newsroom. The optional editor's finishing
send-back is the requested revision. When `current article` is given, revise that
document to answer the editor's send-back rather than start over. It is the exact
validated article from the first finish; `current page`, when given, is its rendered
page.

Use exactly these five top-level fields, with nonblank strings and a nonempty
body. This example shows every supported element; replace its text and references:

```json
{
  "title": "Example title",
  "standfirst": "Example standfirst.",
  "body": [
    {"type": "paragraph", "text": "Example paragraph.", "citations": ["evidence/sources/example.json"]},
    {"type": "heading", "level": 2, "text": "Example heading"},
    {"type": "list", "style": "unordered", "items": [{"text": "Example item."}]},
    {"type": "comparison", "headers": [{"text": "Before"}, {"text": "After"}], "rows": [[{"text": "One"}, {"text": "Two"}]]},
    {"type": "figure", "asset": "evidence/assets/example.png", "alt": "Example image description.", "caption": "Example caption."}
  ],
  "uncertainty": "Example uncertainty.",
  "disclosure": "Example disclosure."
}
```

Use heading levels 2, 3 or 4 and list styles `ordered` or `unordered`. Give every
text, caption and alt field nonblank plain text; Markdown and HTML are not parsed.
Keep lists, comparison headers and rows nonempty, with one cell per header in each
row. You can add a `citations` array to paragraphs, headings, list items, comparison
cells and figures, but not to list or comparison containers.

Make each citation a newsroom-relative path to an existing descriptor under
`evidence/`, ending in `.json`, rather than a URL or capture path. Figure assets
must already exist under the newsroom's `evidence/`, end in `.png`, and be PNGs
with each dimension from 1 to 10,000 pixels. Use regular files, not symlinks, and
relative paths without `..`. A retained descriptor whose `file` ends in `.png`
provides a figure directly: copy that newsroom-relative `file` value into the
figure's `asset`, for example `evidence/assets/<sha256>.png`. Citations use the
descriptor path. The example references are placeholders.

Run the listed render command, replacing `<output>` with your output directory.
Read `preview/stories/<story>/index.html`, using the command's story value.
The cycle must render your article successfully before accepting the hand-over.
Keep all your writes inside the output directory.

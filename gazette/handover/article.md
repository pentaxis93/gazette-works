An article has a title, standfirst, body and disclosure. Write it where the
filing line in your concrete paths says.

Use exactly these four top-level fields, with nonblank strings and a nonempty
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

When your concrete paths list a render command for the article, run it as
given. Read `stories/<story>/index.html` beneath the command's output path,
using its story value.

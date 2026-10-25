use maud::{Markup, html};
use pulldown_cmark::{Event, HeadingLevel, Parser, Tag};

/// Render a Markdown record as block elements in the paper’s type.
pub fn blocks(text: &str) -> Markup {
    elements(&mut Parser::new(text))
}

/// Render the first paragraph’s children without its paragraph element.
pub fn inline(text: &str) -> Markup {
    let mut events = Parser::new(text);
    if events.any(|event| matches!(event, Event::Start(Tag::Paragraph))) {
        elements(&mut events)
    } else {
        html! {}
    }
}

fn elements(events: &mut Parser<'_>) -> Markup {
    let mut parts = Vec::new();
    while let Some(event) = events.next() {
        let part = match event {
            Event::Start(tag) => {
                let children = elements(events);
                match tag {
                    Tag::Paragraph => html! { p { (children) } },
                    Tag::Heading {
                        level: HeadingLevel::H1 | HeadingLevel::H2,
                        ..
                    } => html! { h3 { (children) } },
                    Tag::Heading { .. } => html! { h4 { (children) } },
                    Tag::List(Some(_)) => html! { ol { (children) } },
                    Tag::List(None) => html! { ul { (children) } },
                    Tag::Item => html! { li { (children) } },
                    Tag::Emphasis => html! { em { (children) } },
                    Tag::Strong => html! { strong { (children) } },
                    Tag::CodeBlock(_) => html! { pre { (children) } },
                    Tag::BlockQuote(_) => html! { blockquote { (children) } },
                    _ => children,
                }
            }
            Event::End(_) => break,
            Event::Text(text)
            | Event::Html(text)
            | Event::InlineHtml(text)
            | Event::InlineMath(text)
            | Event::DisplayMath(text)
            | Event::FootnoteReference(text) => html! { (text.as_ref()) },
            Event::Code(text) => html! { code { (text.as_ref()) } },
            Event::SoftBreak => html! { " " },
            Event::HardBreak => html! { br; },
            Event::Rule | Event::TaskListMarker(_) => continue,
        };
        parts.push(part);
    }
    html! {
        @for part in parts {
            (part)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{blocks, inline};

    #[test]
    fn records_render_as_the_papers_own_elements() {
        let html =
            blocks("A *wrapped*\nline with `code` and **bold**.\n\n- one\n- two\n\n1. first\n")
                .into_string();
        assert_eq!(
            html,
            "<p>A <em>wrapped</em> line with <code>code</code> and <strong>bold</strong>.</p><ul><li>one</li><li>two</li></ul><ol><li>first</li></ol>"
        );
    }

    #[test]
    fn a_link_shows_its_text_and_html_shows_as_text() {
        assert_eq!(
            blocks("See [the memo](https://x.invalid/m) <b>now</b>.").into_string(),
            "<p>See the memo &lt;b&gt;now&lt;/b&gt;.</p>"
        );
    }

    #[test]
    fn headings_sit_below_the_pages_own() {
        assert_eq!(
            blocks("# Top\n\n### Deep").into_string(),
            "<h3>Top</h3><h4>Deep</h4>"
        );
    }

    #[test]
    fn inline_drops_the_paragraph() {
        assert_eq!(
            inline("**What the records establish.** The seed ran.").into_string(),
            "<strong>What the records establish.</strong> The seed ran."
        );
    }

    #[test]
    fn every_heading_level_uses_the_papers_hierarchy() {
        assert_eq!(
            blocks("# One\n\n## Two\n\n### Three\n\n#### Four\n\n##### Five\n\n###### Six")
                .into_string(),
            "<h3>One</h3><h3>Two</h3><h4>Three</h4><h4>Four</h4><h4>Five</h4><h4>Six</h4>"
        );
    }

    #[test]
    fn lists_keep_their_nesting_and_loose_paragraphs() {
        assert_eq!(
            blocks("- outer\n  - inner\n\n1. first\n\n2. second").into_string(),
            "<ul><li>outer<ul><li>inner</li></ul></li></ul><ol><li><p>first</p></li><li><p>second</p></li></ol>"
        );
    }

    #[test]
    fn code_and_quoted_passages_escape_their_text() {
        assert_eq!(
            blocks("> A ` <tag> & ` quote.\n\n```html\n<script>&</script>\n```\n\n    <code>&\n")
                .into_string(),
            "<blockquote><p>A <code>&lt;tag&gt; &amp;</code> quote.</p></blockquote><pre>&lt;script&gt;&amp;&lt;/script&gt;\n</pre><pre>&lt;code&gt;&amp;\n</pre>"
        );
    }

    #[test]
    fn images_keep_their_text_and_raw_blocks_cannot_become_html() {
        assert_eq!(
            blocks("![A & B](https://x.invalid/pixel.png) and [*words*](javascript:alert).\n\n<div>held & raw</div>\n").into_string(),
            "<p>A &amp; B and <em>words</em>.</p>&lt;div&gt;held &amp; raw&lt;/div&gt;\n"
        );
    }

    #[test]
    fn line_breaks_keep_their_markdown_meaning() {
        assert_eq!(
            blocks("Soft\nline.  \nHard\\\nline.").into_string(),
            "<p>Soft line.<br>Hard<br>line.</p>"
        );
    }

    #[test]
    fn inline_keeps_only_the_first_paragraphs_children() {
        assert_eq!(
            inline("*First* with `code`.\nWrapped.\n\nSecond.").into_string(),
            "<em>First</em> with <code>code</code>. Wrapped."
        );
        assert_eq!(inline("").into_string(), "");
        assert_eq!(blocks("").into_string(), "");
    }
}

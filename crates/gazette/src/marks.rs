//! The link mark: what the copy desk files beside a sealed article, and every
//! check the works puts it through. Nothing here reads a file or the network.

use crate::article::{Article, Element};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::ops::Range;

/// One link: words in the article's running text, and where they lead.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Link {
    /// The words to link, exactly as they stand in one paragraph, list item,
    /// table cell or caption of the article, character for character: a name
    /// or a headline, never a clause and never a whole sentence.
    pub words: String,
    /// Where the words lead: the public address of a source the article
    /// cites, exactly as its page lists it, or the path of one of Gazette's
    /// own pages.
    pub address: String,
    /// Which time the words stand in the running text, counting from 1
    /// through the article in reading order. Leave it out to link the first
    /// time, where the reader first meets them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub occurrence: Option<u32>,
}

/// The links of one article. An empty list says the article was read and
/// nothing in it linked.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ArticleMarks {
    /// The article's links, at most one for each address.
    pub links: Vec<Link>,
}

/// One text of an article's running text, with where it stands and the
/// citations of its passage.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Passage<'a> {
    pub place: Place,
    pub text: &'a str,
    /// The text's own citations, then those of the list or comparison that
    /// holds it.
    pub citations: Vec<&'a str>,
}

/// Where a text of the running text stands in the article's body.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Place {
    Paragraph {
        element: usize,
    },
    Item {
        element: usize,
        item: usize,
    },
    Cell {
        element: usize,
        row: usize,
        column: usize,
    },
    Caption {
        element: usize,
    },
}

/// The texts a link can stand in, in reading order: each paragraph, each
/// list item, each cell of a table's rows and each figure's caption. The
/// headline, the standfirst, headings, column headers, alt text and the
/// disclosure take no link.
pub fn running_text(article: &Article) -> Vec<Passage<'_>> {
    fn strs(citations: &[String]) -> Vec<&str> {
        citations.iter().map(String::as_str).collect()
    }
    let mut texts = Vec::new();
    for (element, body) in article.body.iter().enumerate() {
        match body {
            Element::Paragraph { text, citations } => texts.push(Passage {
                place: Place::Paragraph { element },
                text,
                citations: strs(citations),
            }),
            Element::Heading { .. } => {}
            Element::List {
                items, citations, ..
            } => {
                for (item, cell) in items.iter().enumerate() {
                    let mut own = strs(&cell.citations);
                    own.extend(strs(citations));
                    texts.push(Passage {
                        place: Place::Item { element, item },
                        text: &cell.text,
                        citations: own,
                    });
                }
            }
            Element::Comparison {
                rows, citations, ..
            } => {
                for (row, cells) in rows.iter().enumerate() {
                    for (column, cell) in cells.iter().enumerate() {
                        let mut own = strs(&cell.citations);
                        own.extend(strs(citations));
                        texts.push(Passage {
                            place: Place::Cell {
                                element,
                                row,
                                column,
                            },
                            text: &cell.text,
                            citations: own,
                        });
                    }
                }
            }
            Element::Figure {
                caption, citations, ..
            } => texts.push(Passage {
                place: Place::Caption { element },
                text: caption,
                citations: strs(citations),
            }),
        }
    }
    texts
}

/// What an address in the allowed set leads to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Target {
    /// A source the article cites, by the name its descriptor gives.
    Source { name: String },
    /// One of Gazette's own pages, by its headline or its date.
    Gazette { name: String },
}

impl Target {
    pub fn name(&self) -> &str {
        match self {
            Target::Source { name } | Target::Gazette { name } => name,
        }
    }
}

/// The addresses one article may link to, each compared character for
/// character.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Allowed {
    targets: BTreeMap<String, Target>,
}

impl Allowed {
    /// The set for one article: the public address of each source it cites,
    /// with the source's name, and each of Gazette's own pages as a path,
    /// with its headline or date; never `own`, the article's own page or
    /// place. Where an address comes twice, the first name holds.
    pub fn new(
        sources: impl IntoIterator<Item = (String, String)>,
        own_pages: impl IntoIterator<Item = (String, String)>,
        own: &str,
    ) -> Self {
        let mut targets = BTreeMap::new();
        let entries = sources
            .into_iter()
            .map(|(address, name)| (address, Target::Source { name }))
            .chain(
                own_pages
                    .into_iter()
                    .map(|(address, name)| (address, Target::Gazette { name })),
            );
        for (address, target) in entries {
            if address != own {
                targets.entry(address).or_insert(target);
            }
        }
        Allowed { targets }
    }

    pub fn get(&self, address: &str) -> Option<&Target> {
        self.targets.get(address)
    }

    pub fn contains(&self, address: &str) -> bool {
        self.targets.contains_key(address)
    }
}

/// A mark that passed: where its words stand.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Resolved {
    /// The mark's place in its filing, counted from 0.
    pub mark: usize,
    pub link: Link,
    /// The index of its text in [`running_text`].
    pub text: usize,
    /// The words' byte range within that text.
    pub span: Range<usize>,
}

/// The check a mark failed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Check {
    NoWholeMatch,
    CrossesASentence,
    NoSuchOccurrence,
    Overlap,
    SharedAddress,
    OutsideTheSet,
}

impl Check {
    /// The check's name, as the saved results spell it.
    pub fn name(self) -> &'static str {
        match self {
            Check::NoWholeMatch => "no-whole-match",
            Check::CrossesASentence => "crosses-a-sentence",
            Check::NoSuchOccurrence => "no-such-occurrence",
            Check::Overlap => "overlap",
            Check::SharedAddress => "shared-address",
            Check::OutsideTheSet => "outside-the-set",
        }
    }
}

/// A mark refused, with the sentence that says why.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Problem {
    /// The mark's place in its filing, counted from 0.
    pub mark: usize,
    pub check: Check,
    pub sentence: String,
}

/// The marks of one filing that pass and a problem for each that fails, both
/// in filing order.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Checked {
    pub passed: Vec<Resolved>,
    pub problems: Vec<Problem>,
}

/// Puts every mark of a filing through every check. A mark that overlaps one
/// already kept, or shares its address, is the one refused.
pub fn check(article: &Article, marks: &ArticleMarks, allowed: &Allowed) -> Checked {
    let texts = running_text(article);
    let mut checked = Checked::default();
    for (mark, link) in marks.links.iter().enumerate() {
        let words = &link.words;
        let mut refuse = |check: Check, sentence: String| {
            checked.problems.push(Problem {
                mark,
                check,
                sentence,
            });
        };
        let mut place = None;
        if crosses_a_sentence(words) {
            refuse(
                Check::CrossesASentence,
                format!(
                    "the link on {words:?} runs across the end of a sentence, and a link stands on a name or a headline, never a clause"
                ),
            );
        } else {
            let matches = whole_matches(&texts, words);
            let wanted = link.occurrence.unwrap_or(1);
            if matches.is_empty() {
                refuse(
                    Check::NoWholeMatch,
                    format!(
                        "the link on {words:?} has no whole match in the article's running text, so give the words exactly as one paragraph, list item, table cell or caption prints them"
                    ),
                );
            } else if wanted == 0 || wanted as usize > matches.len() {
                refuse(
                    Check::NoSuchOccurrence,
                    format!(
                        "the link on {words:?} names occurrence {wanted}, and the words stand whole {} in the article's running text, counted from 1",
                        times(matches.len())
                    ),
                );
            } else {
                place = Some(matches[wanted as usize - 1].clone());
            }
        }
        let address = &link.address;
        if !allowed.contains(address) {
            refuse(
                Check::OutsideTheSet,
                format!(
                    "the link on {words:?} leads to {address:?}, which is not among the addresses this article may link to"
                ),
            );
            continue;
        }
        let Some((text, span)) = place else {
            continue;
        };
        if let Some(kept) = checked.passed.iter().find(|kept| {
            kept.text == text && kept.span.start < span.end && span.start < kept.span.end
        }) {
            let other = &kept.link.words;
            refuse(
                Check::Overlap,
                format!(
                    "the link on {words:?} overlaps the link on {other:?}, and two links never share words"
                ),
            );
        } else if let Some(kept) = checked
            .passed
            .iter()
            .find(|kept| kept.link.address == *address)
        {
            let other = &kept.link.words;
            refuse(
                Check::SharedAddress,
                format!(
                    "the link on {words:?} leads to {address:?}, where the link on {other:?} already leads, and an address is linked once, where the reader first meets it"
                ),
            );
        } else {
            checked.passed.push(Resolved {
                mark,
                link: link.clone(),
                text,
                span,
            });
        }
    }
    checked
}

fn times(count: usize) -> String {
    match count {
        1 => "once".into(),
        2 => "twice".into(),
        count => format!("{count} times"),
    }
}

/// Every whole match of `words` through the texts in reading order, each
/// counted from the end of the one before it, as a text index and a span.
fn whole_matches(texts: &[Passage<'_>], words: &str) -> Vec<(usize, Range<usize>)> {
    let mut found = Vec::new();
    if words.trim().is_empty() {
        return found;
    }
    for (index, passage) in texts.iter().enumerate() {
        let text = passage.text;
        let mut from = 0;
        while let Some(offset) = text[from..].find(words) {
            let start = from + offset;
            let end = start + words.len();
            let before = text[..start].chars().next_back();
            let after = text[end..].chars().next();
            if !before.is_some_and(char::is_alphanumeric)
                && !after.is_some_and(char::is_alphanumeric)
            {
                found.push((index, start..end));
                from = end;
            } else {
                from = start + text[start..].chars().next().map_or(1, char::len_utf8);
            }
        }
    }
    found
}

/// Whether the words run across the end of a sentence: a full stop, a
/// question mark, an exclamation mark or an ellipsis, then any closing
/// quotation marks or brackets, then white space, then more text. A full stop
/// after a number that opens the words, as in a numbered title, ends no
/// sentence.
///
/// The test runs over every headline and source name Gazette had published
/// at the memo commit of November 28, 2026, and refuses none of them. A limit
/// on the number of words would not do instead: twelve refuses 12 of those 158
/// headlines, and source names reach 33.
pub fn crosses_a_sentence(words: &str) -> bool {
    let chars: Vec<(usize, char)> = words.char_indices().collect();
    for (index, &(at, mark)) in chars.iter().enumerate() {
        if !matches!(mark, '.' | '?' | '!' | '\u{2026}') {
            continue;
        }
        let mut next = index + 1;
        while next < chars.len() && closes(chars[next].1) {
            next += 1;
        }
        let space = next;
        while next < chars.len() && chars[next].1.is_whitespace() {
            next += 1;
        }
        if next == space || next == chars.len() {
            continue;
        }
        let before = &words[..at];
        if mark == '.' && !before.is_empty() && before.chars().all(|c| c.is_ascii_digit()) {
            continue;
        }
        return true;
    }
    false
}

fn closes(c: char) -> bool {
    matches!(
        c,
        '"' | '\'' | '\u{201d}' | '\u{2019}' | '\u{bb}' | '\u{203a}' | ')' | ']' | '}'
    )
}

/// One run of a laid-out text: plain, or linked to an address.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Run<'a> {
    pub text: &'a str,
    pub link: Option<&'a str>,
}

/// Cuts a text into plain runs and linked runs, which join back to the text
/// character for character. Each span is a byte range of the text with its
/// address; a span that is empty, falls outside the text or off a character's
/// edge, or overlaps one before it, is passed over.
pub fn lay<'a>(text: &'a str, spans: &[(Range<usize>, &'a str)]) -> Vec<Run<'a>> {
    let mut spans: Vec<&(Range<usize>, &str)> = spans.iter().collect();
    spans.sort_by_key(|(span, _)| span.start);
    let mut runs = Vec::new();
    let mut cursor = 0;
    for (span, address) in spans {
        if span.start < cursor
            || span.start >= span.end
            || !text.is_char_boundary(span.start)
            || text.get(span.clone()).is_none()
        {
            continue;
        }
        if span.start > cursor {
            runs.push(Run {
                text: &text[cursor..span.start],
                link: None,
            });
        }
        runs.push(Run {
            text: &text[span.clone()],
            link: Some(address),
        });
        cursor = span.end;
    }
    if cursor < text.len() || runs.is_empty() {
        runs.push(Run {
            text: &text[cursor..],
            link: None,
        });
    }
    runs
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::article::{Article, Cell, Element, ListStyle};

    /// Gazette's published headlines, then its source names: the `title` of
    /// every `editions/*/*/article.json` and `editions/*/briefs/*/brief.json`,
    /// sorted, then the distinct `description` of every `sources/*.json`
    /// beside them, sorted, one a line, as Gazette's public record
    /// (`rad:z39t2QoozxYt6GFTXXZQFDyT2P6xE`) held them at `31044e1`, the memo
    /// commit of the edition of November 28, 2026: 158 headlines and 1,786
    /// source names. Sorting is by byte. They are names the paper has
    /// printed; a name that stands only in a story's running text is not
    /// among them, and the cases of the sentence-end tests stand for those.
    const PUBLISHED_NAMES: &str = include_str!("marks/published-names.txt");

    fn paragraph(text: &str, citations: &[&str]) -> Element {
        Element::Paragraph {
            text: text.into(),
            citations: citations.iter().map(|c| c.to_string()).collect(),
        }
    }

    fn cell(text: &str, citations: &[&str]) -> Cell {
        Cell {
            text: text.into(),
            citations: citations.iter().map(|c| c.to_string()).collect(),
        }
    }

    fn article(body: Vec<Element>) -> Article {
        Article {
            title: "Escape Wheel ships seven faces".into(),
            standfirst: "Cupel is among them.".into(),
            body,
            disclosure: Some("Gazette's runtime is this story's subject.".into()),
        }
    }

    fn every_element() -> Article {
        article(vec![
            paragraph("First paragraph", &["a"]),
            Element::Heading {
                text: "A heading".into(),
                level: 2,
                citations: vec!["h".into()],
            },
            Element::List {
                style: ListStyle::Unordered,
                items: vec![cell("First item", &["b"]), cell("Second item", &[])],
                citations: vec!["c".into()],
            },
            Element::Comparison {
                headers: vec![cell("Column one", &["x"]), cell("Column two", &[])],
                rows: vec![
                    vec![cell("Row one left", &["d"]), cell("Row one right", &[])],
                    vec![cell("Row two left", &[]), cell("Row two right", &[])],
                ],
                citations: vec!["e".into()],
            },
            Element::Figure {
                asset: "evidence/assets/x.png".into(),
                alt: "Alt text".into(),
                caption: "The caption".into(),
                citations: vec!["f".into()],
            },
            paragraph("Last paragraph", &[]),
        ])
    }

    fn link(words: &str, address: &str) -> Link {
        Link {
            words: words.into(),
            address: address.into(),
            occurrence: None,
        }
    }

    fn nth(words: &str, address: &str, occurrence: u32) -> Link {
        Link {
            occurrence: Some(occurrence),
            ..link(words, address)
        }
    }

    fn marks(links: Vec<Link>) -> ArticleMarks {
        ArticleMarks { links }
    }

    fn allowed(addresses: &[&str]) -> Allowed {
        Allowed::new(
            addresses
                .iter()
                .map(|address| (address.to_string(), format!("the page at {address}"))),
            [],
            "/stories/2026-11-28-escape-wheel/",
        )
    }

    /// The text index and words of each mark that passed, in filing order.
    fn landed(article: &Article, links: Vec<Link>) -> Vec<(usize, String)> {
        let texts = running_text(article);
        spans(article, links)
            .into_iter()
            .map(|(index, span)| (index, texts[index].text[span].to_string()))
            .collect()
    }

    fn spans(article: &Article, links: Vec<Link>) -> Vec<(usize, std::ops::Range<usize>)> {
        let addresses: Vec<String> = links.iter().map(|link| link.address.clone()).collect();
        let addresses: Vec<&str> = addresses.iter().map(String::as_str).collect();
        let checked = check(article, &marks(links), &allowed(&addresses));
        assert!(checked.problems.is_empty(), "{:#?}", checked.problems);
        checked
            .passed
            .into_iter()
            .map(|resolved| (resolved.text, resolved.span))
            .collect()
    }

    fn problems(article: &Article, links: Vec<Link>, addresses: &[&str]) -> Vec<Problem> {
        check(article, &marks(links), &allowed(addresses)).problems
    }

    #[test]
    fn the_running_text_is_paragraphs_items_row_cells_and_captions_in_reading_order() {
        let article = every_element();
        let texts: Vec<&str> = running_text(&article)
            .iter()
            .map(|passage| passage.text)
            .collect();
        assert_eq!(
            texts,
            [
                "First paragraph",
                "First item",
                "Second item",
                "Row one left",
                "Row one right",
                "Row two left",
                "Row two right",
                "The caption",
                "Last paragraph",
            ]
        );
        for absent in [
            "A heading",
            "Column one",
            "Column two",
            "Alt text",
            "Escape Wheel ships seven faces",
            "Cupel is among them.",
            "Gazette's runtime is this story's subject.",
        ] {
            assert!(!texts.contains(&absent), "{absent}");
        }
    }

    #[test]
    fn a_passage_carries_its_own_citations_and_its_lists_or_tables() {
        let article = every_element();
        let citations: Vec<Vec<&str>> = running_text(&article)
            .iter()
            .map(|passage| passage.citations.clone())
            .collect();
        assert_eq!(
            citations,
            [
                vec!["a"],
                vec!["b", "c"],
                vec!["c"],
                vec!["d", "e"],
                vec!["e"],
                vec!["e"],
                vec!["e"],
                vec!["f"],
                vec![],
            ]
        );
    }

    #[test]
    fn a_mark_lands_on_the_first_whole_match_unless_it_names_an_occurrence() {
        let article = article(vec![
            paragraph("Cupel ticks. Cupel tocks.", &[]),
            paragraph("Cupel again.", &[]),
        ]);
        assert_eq!(
            spans(&article, vec![link("Cupel", "https://a.example/")]),
            [(0, 0..5)]
        );
        assert_eq!(
            spans(&article, vec![nth("Cupel", "https://a.example/", 1)]),
            [(0, 0..5)]
        );
        assert_eq!(
            spans(&article, vec![nth("Cupel", "https://a.example/", 2)]),
            [(0, 13..18)]
        );
        assert_eq!(
            spans(&article, vec![nth("Cupel", "https://a.example/", 3)]),
            [(1, 0..5)]
        );
    }

    #[test]
    fn a_match_inside_a_word_is_no_match() {
        let inside = article(vec![paragraph("Cupels and 1Cupel and Cupel1.", &[])]);
        let found = problems(
            &inside,
            vec![link("Cupel", "https://a.example/")],
            &["https://a.example/"],
        );
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].check, Check::NoWholeMatch);

        let whole = article(vec![paragraph("Cupels, then Cupel, ends with Cupel", &[])]);
        assert_eq!(
            landed(
                &whole,
                vec![
                    link("Cupel", "https://a.example/"),
                    nth("Cupel", "https://b.example/", 2),
                ]
            ),
            [(0, "Cupel".to_string()), (0, "Cupel".to_string())]
        );
        assert_eq!(
            spans(
                &whole,
                vec![
                    link("Cupel", "https://a.example/"),
                    nth("Cupel", "https://b.example/", 2),
                ]
            ),
            [(0, 13..18), (0, 30..35)]
        );
    }

    #[test]
    fn matching_is_exact_and_case_sensitive_with_a_curly_apostrophe() {
        let article = article(vec![paragraph("It follows today\u{2019}s lead.", &[])]);
        let address = "/stories/2026-11-28-lead/";
        for words in ["today's lead", "Today\u{2019}s lead", "today\u{2019}s Lead"] {
            let found = problems(&article, vec![link(words, address)], &[address]);
            assert_eq!(found.len(), 1, "{words}");
            assert_eq!(found[0].check, Check::NoWholeMatch, "{words}");
        }
        assert_eq!(
            landed(&article, vec![link("today\u{2019}s lead", address)]),
            [(0, "today\u{2019}s lead".to_string())]
        );
    }

    #[test]
    fn words_never_run_from_one_text_into_the_next() {
        let article = article(vec![
            paragraph("It ships Escape", &[]),
            paragraph("Wheel faces.", &[]),
        ]);
        for words in [
            "Escape Wheel",
            "Escape\nWheel",
            "Escape\n\nWheel",
            "EscapeWheel",
        ] {
            let found = problems(
                &article,
                vec![link(words, "https://a.example/")],
                &["https://a.example/"],
            );
            assert_eq!(found.len(), 1, "{words:?}");
            assert_eq!(found[0].check, Check::NoWholeMatch, "{words:?}");
        }
    }

    #[test]
    fn every_refusal_is_one_sentence_naming_its_mark() {
        let article = article(vec![paragraph(
            "Cupel ticks. Panthera waits and Pujie runs.",
            &[],
        )]);
        let links = vec![
            link("Nowhere", "https://a.example/"),
            link("ticks. Panthera", "https://b.example/"),
            nth("Cupel", "https://c.example/", 2),
            link("Panthera", "https://a.example/"),
            link("Panthera waits", "https://b.example/"),
            link("Pujie", "https://a.example/"),
            link("Cupel", "https://elsewhere.example/"),
        ];
        let checked = check(
            &article,
            &marks(links.clone()),
            &allowed(&[
                "https://a.example/",
                "https://b.example/",
                "https://c.example/",
            ]),
        );
        assert_eq!(
            checked
                .passed
                .iter()
                .map(|resolved| resolved.mark)
                .collect::<Vec<_>>(),
            [3]
        );
        assert_eq!(
            checked
                .problems
                .iter()
                .map(|problem| (problem.mark, problem.check))
                .collect::<Vec<_>>(),
            [
                (0, Check::NoWholeMatch),
                (1, Check::CrossesASentence),
                (2, Check::NoSuchOccurrence),
                (4, Check::Overlap),
                (5, Check::SharedAddress),
                (6, Check::OutsideTheSet),
            ]
        );
        for problem in &checked.problems {
            let words = &links[problem.mark].words;
            assert!(
                problem.sentence.contains(&format!("{words:?}")),
                "{problem:?}"
            );
            assert!(!problem.sentence.contains('\n'), "{problem:?}");
            assert!(!problem.sentence.contains("; "), "{problem:?}");
        }
        assert!(checked.problems[3].sentence.contains("\"Panthera\""));
        assert!(checked.problems[4].sentence.contains("\"Panthera\""));
        assert!(
            checked.problems[5]
                .sentence
                .contains("https://elsewhere.example/")
        );
    }

    #[test]
    fn an_article_never_links_to_its_own_page_or_place() {
        let own_pages = || {
            [
                (
                    "/stories/2026-11-28-escape-wheel/".to_string(),
                    "Escape Wheel ships seven faces".to_string(),
                ),
                (
                    "/stories/2026-11-28-lead/".to_string(),
                    "The lead".to_string(),
                ),
                (
                    "/editions/2026-11-28/#2026-11-28-a-brief".to_string(),
                    "A brief".to_string(),
                ),
                (
                    "/editions/2026-11-28/".to_string(),
                    "November 28, 2026".to_string(),
                ),
            ]
        };
        let sources = || {
            [(
                "https://escapewheel.org/".to_string(),
                "Escape Wheel's homepage".to_string(),
            )]
        };
        let story = Allowed::new(sources(), own_pages(), "/stories/2026-11-28-escape-wheel/");
        assert!(!story.contains("/stories/2026-11-28-escape-wheel/"));
        for address in [
            "https://escapewheel.org/",
            "/stories/2026-11-28-lead/",
            "/editions/2026-11-28/#2026-11-28-a-brief",
            "/editions/2026-11-28/",
        ] {
            assert!(story.contains(address), "{address}");
        }
        assert_eq!(
            story.get("https://escapewheel.org/"),
            Some(&Target::Source {
                name: "Escape Wheel's homepage".into()
            })
        );
        assert_eq!(
            story.get("/stories/2026-11-28-lead/"),
            Some(&Target::Gazette {
                name: "The lead".into()
            })
        );

        let brief = Allowed::new(
            sources(),
            own_pages(),
            "/editions/2026-11-28/#2026-11-28-a-brief",
        );
        assert!(!brief.contains("/editions/2026-11-28/#2026-11-28-a-brief"));
        assert!(brief.contains("/stories/2026-11-28-escape-wheel/"));

        let text = article(vec![paragraph("Escape Wheel ships seven faces.", &[])]);
        let checked = check(
            &text,
            &marks(vec![link(
                "Escape Wheel ships seven faces",
                "/stories/2026-11-28-escape-wheel/",
            )]),
            &story,
        );
        assert!(checked.passed.is_empty());
        assert_eq!(checked.problems.len(), 1);
        assert_eq!(checked.problems[0].check, Check::OutsideTheSet);
    }

    #[test]
    fn no_published_headline_or_source_name_runs_across_a_sentence() {
        let names: Vec<&str> = PUBLISHED_NAMES.lines().collect();
        assert_eq!(names.len(), 158 + 1786);
        let refused: Vec<&&str> = names
            .iter()
            .filter(|name| crosses_a_sentence(name))
            .collect();
        assert!(refused.is_empty(), "{refused:#?}");
    }

    #[test]
    fn words_across_each_kind_of_sentence_end_are_refused() {
        for words in [
            "on November 26. It names",
            "who decides? The owner",
            "it shipped! Then",
            "and waited\u{2026} The owner",
            "and waited... The owner",
            "\u{201c}is done.\u{201d} The next",
            "the release (it shipped.) The next",
            "in 2026. The next",
            "ends here.\nThe next",
        ] {
            assert!(crosses_a_sentence(words), "{words:?}");
        }
    }

    #[test]
    fn names_that_hold_a_full_stop_are_not_refused() {
        for words in [
            "15. WeForge's sessions are autonomous, and the Mayor is their executive",
            "pentaxis93.dev",
            "wff_web",
            "Node.js",
            "Escape Wheel Inc.",
            "the face that shipped.",
            "who decides?",
        ] {
            assert!(!crosses_a_sentence(words), "{words:?}");
        }
    }

    #[test]
    fn a_text_is_laid_out_as_plain_and_linked_runs() {
        let article = article(vec![paragraph(
            "The Escape Wheel site ships Cupel today.",
            &[],
        )]);
        let checked = check(
            &article,
            &marks(vec![
                link("Cupel", "https://escapewheel.org/entries/6-cupel/"),
                link("Escape Wheel", "https://escapewheel.org/"),
            ]),
            &allowed(&[
                "https://escapewheel.org/",
                "https://escapewheel.org/entries/6-cupel/",
            ]),
        );
        assert!(checked.problems.is_empty(), "{:#?}", checked.problems);
        let text = running_text(&article)[0].text;
        let spans: Vec<(std::ops::Range<usize>, &str)> = checked
            .passed
            .iter()
            .map(|resolved| (resolved.span.clone(), resolved.link.address.as_str()))
            .collect();
        let runs = lay(text, &spans);
        assert_eq!(
            runs,
            [
                Run {
                    text: "The ",
                    link: None
                },
                Run {
                    text: "Escape Wheel",
                    link: Some("https://escapewheel.org/")
                },
                Run {
                    text: " site ships ",
                    link: None
                },
                Run {
                    text: "Cupel",
                    link: Some("https://escapewheel.org/entries/6-cupel/")
                },
                Run {
                    text: " today.",
                    link: None
                },
            ]
        );
        assert_eq!(runs.iter().map(|run| run.text).collect::<String>(), text);
        assert_eq!(lay(text, &[]), [Run { text, link: None }]);
    }
}

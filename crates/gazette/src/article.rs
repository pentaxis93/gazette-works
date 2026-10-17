//! The one article shape every writer, finishing editor and correction returns.

use crate::doctrine;
use crate::json;
use crate::store::Ref;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// An article as the page prints it: the headline, the standfirst, the body
/// in order, and an optional sentence disclosing its particular stake.
/// Every text is plain; markup is printed as written.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Article {
    /// The headline.
    pub title: String,
    /// The sentence under the headline that tells a stranger what happened
    /// and what it means, read once.
    pub standfirst: String,
    /// The body, element by element, in reading order; at least one element.
    pub body: Vec<Element>,
    /// Gazette's particular stake in this story's subject, beyond being
    /// WeForge's own newspaper, when it has one: a story about Gazette's own
    /// repository, runtime or publication says so here, in one sentence.
    /// The press prints the standing disclosure on every page.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub disclosure: Option<String>,
}

/// One element of the body. A citation is the newsroom-relative path of a
/// held source descriptor, such as evidence/sources/<sha256>.json.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "type", rename_all = "lowercase", deny_unknown_fields)]
pub enum Element {
    /// A paragraph of prose.
    Paragraph {
        /// The paragraph's text.
        text: String,
        /// The held sources the paragraph rests on.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        citations: Vec<String>,
    },
    /// A heading inside the body, at level 2, 3 or 4.
    Heading {
        /// The heading's text.
        text: String,
        /// The heading's level: 2, 3 or 4.
        level: u8,
        /// The held sources the heading rests on.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        citations: Vec<String>,
    },
    /// A list of items, each a cell of text with its own citations.
    List {
        /// Whether the items are numbered or bulleted.
        style: ListStyle,
        /// The items, at least one.
        items: Vec<Cell>,
        /// The held sources the list as a whole rests on.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        citations: Vec<String>,
    },
    /// A table that sets things side by side, with one cell per header in
    /// every row.
    Comparison {
        /// The column headers, at least one.
        headers: Vec<Cell>,
        /// The rows, at least one, each as long as the headers.
        rows: Vec<Vec<Cell>>,
        /// The held sources the comparison as a whole rests on.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        citations: Vec<String>,
    },
    /// A retained PNG image with its caption.
    Figure {
        /// The held image's newsroom-relative path, the file value of a
        /// retained descriptor ending in .png.
        asset: String,
        /// What the image shows, for a reader who cannot see it.
        alt: String,
        /// The caption printed under the image.
        caption: String,
        /// The held sources the figure rests on.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        citations: Vec<String>,
    },
}

/// A cell of text in a list or a comparison.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Cell {
    /// The cell's text.
    pub text: String,
    /// The held sources the cell rests on.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub citations: Vec<String>,
}

/// How a list is marked.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum ListStyle {
    /// Numbered items.
    Ordered,
    /// Bulleted items.
    Unordered,
}

impl Article {
    pub fn parse(bytes: &[u8]) -> Result<Self, String> {
        let article: Article = json::parse(bytes, "article.json")?;
        article.validate()?;
        Ok(article)
    }

    /// Reads a retained article and preserves its optional uncertainty text.
    pub fn parse_retained(bytes: &[u8]) -> Result<(Self, Option<String>), String> {
        let mut value: serde_json::Value = json::parse(bytes, "article.json")?;
        let object = value
            .as_object_mut()
            .ok_or("article.json must be an object")?;
        let uncertainty = match object.remove("uncertainty") {
            Some(serde_json::Value::String(text)) => Some(text),
            Some(_) => return Err("the article's uncertainty must be a string".into()),
            None => None,
        };
        Ok((Self::parse(&json::to_bytes(&value))?, uncertainty))
    }

    pub fn top(&self) -> String {
        let mut top = format!("# {}\n\n{}\n", self.title, self.standfirst);
        if let Some(text) = self.body.iter().find_map(|element| match element {
            Element::Paragraph { text, .. } => Some(text),
            _ => None,
        }) {
            top.push('\n');
            top.push_str(text);
            top.push('\n');
        }
        top
    }

    /// Each cited reference once, in reading order.
    pub fn citations(&self) -> Vec<&str> {
        let mut seen: Vec<&str> = Vec::new();
        self.visit_citations(|reference| {
            if !seen.contains(&reference) {
                seen.push(reference);
            }
        });
        seen
    }

    /// Every citation occurrence, in reading order.
    pub fn visit_citations<'a>(&'a self, mut each: impl FnMut(&'a str)) {
        for element in &self.body {
            match element {
                Element::Paragraph { citations, .. }
                | Element::Heading { citations, .. }
                | Element::Figure { citations, .. } => {
                    for citation in citations {
                        each(citation);
                    }
                }
                Element::List {
                    items, citations, ..
                } => {
                    for cell in items {
                        for citation in &cell.citations {
                            each(citation);
                        }
                    }
                    for citation in citations {
                        each(citation);
                    }
                }
                Element::Comparison {
                    headers,
                    rows,
                    citations,
                } => {
                    for cell in headers.iter().chain(rows.iter().flatten()) {
                        for citation in &cell.citations {
                            each(citation);
                        }
                    }
                    for citation in citations {
                        each(citation);
                    }
                }
            }
        }
    }

    pub fn figures(&self) -> Vec<&str> {
        self.body
            .iter()
            .filter_map(|element| match element {
                Element::Figure { asset, .. } => Some(asset.as_str()),
                _ => None,
            })
            .collect()
    }

    /// Every problem with the article's own shape, one sentence each, in
    /// reading order.
    pub fn problems(&self) -> Vec<String> {
        let mut problems = Vec::new();
        for (name, text) in [("title", &self.title), ("standfirst", &self.standfirst)] {
            nonblank(text, &format!("the article's {name}"), &mut problems);
        }
        match self.disclosure.as_deref().map(str::trim) {
            Some("") => problems.push("the article's disclosure is blank".into()),
            Some(doctrine::DISCLOSURE) => problems.push(
                "the article's disclosure restates the standing one; say Gazette's particular stake or leave it out"
                    .into(),
            ),
            _ => {}
        }
        if self.body.is_empty() {
            problems.push("the article's body is empty".into());
        }
        for (index, element) in self.body.iter().enumerate() {
            element.validate(&format!("body element {index}"), &mut problems);
        }
        problems
    }

    fn validate(&self) -> Result<(), String> {
        let problems = self.problems();
        if problems.is_empty() {
            Ok(())
        } else {
            Err(problems.join("; "))
        }
    }
}

impl Element {
    fn validate(&self, at: &str, problems: &mut Vec<String>) {
        match self {
            Element::Paragraph { text, citations } => {
                nonblank(text, at, problems);
                references(citations, at, problems);
            }
            Element::Heading {
                text,
                level,
                citations,
            } => {
                nonblank(text, at, problems);
                if !(2..=4).contains(level) {
                    problems.push(format!("{at} is a heading of level {level}; use 2, 3 or 4"));
                }
                references(citations, at, problems);
            }
            Element::List {
                items, citations, ..
            } => {
                if items.is_empty() {
                    problems.push(format!("{at} is a list with no items"));
                }
                for (index, item) in items.iter().enumerate() {
                    item.validate(&format!("{at} item {index}"), problems);
                }
                references(citations, at, problems);
            }
            Element::Comparison {
                headers,
                rows,
                citations,
            } => {
                if headers.is_empty() || rows.is_empty() {
                    problems.push(format!("{at} is a comparison without headers and rows"));
                }
                for (index, header) in headers.iter().enumerate() {
                    header.validate(&format!("{at} header {index}"), problems);
                }
                for (index, row) in rows.iter().enumerate() {
                    if row.len() != headers.len() {
                        problems.push(format!(
                            "{at} row {index} has {} cells for {} headers",
                            row.len(),
                            headers.len()
                        ));
                    }
                    for (column, cell) in row.iter().enumerate() {
                        cell.validate(&format!("{at} row {index} cell {column}"), problems);
                    }
                }
                references(citations, at, problems);
            }
            Element::Figure {
                asset,
                alt,
                caption,
                citations,
            } => {
                reference(asset, &format!("{at} asset"), problems);
                nonblank(alt, &format!("{at} alt"), problems);
                nonblank(caption, &format!("{at} caption"), problems);
                references(citations, at, problems);
            }
        }
    }
}

impl Cell {
    fn validate(&self, at: &str, problems: &mut Vec<String>) {
        nonblank(&self.text, at, problems);
        references(&self.citations, at, problems);
    }
}

fn nonblank(text: &str, what: &str, problems: &mut Vec<String>) {
    if text.trim().is_empty() {
        problems.push(format!("{what} must be nonblank text"));
    }
}

fn references(citations: &[String], at: &str, problems: &mut Vec<String>) {
    for citation in citations {
        reference(citation, &format!("{at} citation"), problems);
    }
}

fn reference(value: &str, what: &str, problems: &mut Vec<String>) {
    if Ref::new(value).is_err() {
        problems.push(format!(
            "{what} {value:?} must be a newsroom-relative path without '..'"
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn article(body: &str) -> String {
        format!(r#"{{"title":"T","standfirst":"S","body":{body},"disclosure":"D"}}"#)
    }

    const EVERY: &str = r#"[
      {"type":"paragraph","text":"P","citations":["evidence/sources/a.json"]},
      {"type":"heading","level":2,"text":"H","citations":["evidence/sources/b.json"]},
      {"type":"list","style":"unordered","items":[{"text":"I","citations":["evidence/sources/c.json"]}],"citations":["evidence/sources/d.json"]},
      {"type":"comparison","headers":[{"text":"A"}],"rows":[[{"text":"B","citations":["evidence/sources/a.json"]}]]},
      {"type":"figure","asset":"evidence/assets/x.png","alt":"Alt","caption":"C","citations":["evidence/sources/e.json"]}
    ]"#;

    #[test]
    fn a_blank_stake_is_refused_and_an_absent_one_is_not() {
        let text = article(EVERY);
        let blank = text.replace(r#""disclosure":"D""#, r#""disclosure":"  ""#);
        assert_eq!(
            Article::parse(blank.as_bytes()).unwrap_err(),
            "the article's disclosure is blank"
        );
        let absent = text.replace(r#","disclosure":"D""#, "");
        let parsed = Article::parse(absent.as_bytes()).unwrap();
        assert_eq!(parsed.disclosure, None);
        assert!(
            serde_json::to_value(&parsed)
                .unwrap()
                .get("disclosure")
                .is_none()
        );
        let stake = "Gazette's runtime is this story's subject.";
        let text = text.replace(r#""disclosure":"D""#, &format!(r#""disclosure":"{stake}""#));
        let parsed = Article::parse(text.as_bytes()).unwrap();
        assert_eq!(parsed.disclosure, Some(stake.into()));
        assert_eq!(
            Article::parse_retained(text.as_bytes()).unwrap(),
            (parsed, None)
        );
    }

    #[test]
    fn a_stake_that_restates_the_standing_disclosure_is_refused() {
        let text = article(EVERY).replace(
            r#""disclosure":"D""#,
            &format!(r#""disclosure":" {} ""#, doctrine::DISCLOSURE),
        );
        assert_eq!(
            Article::parse(text.as_bytes()).unwrap_err(),
            "the article's disclosure restates the standing one; say Gazette's particular stake or leave it out"
        );
    }

    #[test]
    fn top_is_the_headline_standfirst_and_first_paragraph() {
        let parsed = Article::parse(article(EVERY).as_bytes()).unwrap();
        assert_eq!(parsed.top(), "# T\n\nS\n\nP\n");
    }

    #[test]
    fn top_uses_the_first_paragraph_and_stops_there() {
        let body = r#"[
          {"type":"heading","level":2,"text":"H"},
          {"type":"paragraph","text":"First"},
          {"type":"paragraph","text":"Second"}
        ]"#;
        let parsed = Article::parse(article(body).as_bytes()).unwrap();
        assert_eq!(parsed.top(), "# T\n\nS\n\nFirst\n");
    }

    #[test]
    fn top_ends_with_the_standfirst_when_there_is_no_paragraph() {
        let body = r#"[{"type":"heading","level":2,"text":"H"}]"#;
        let parsed = Article::parse(article(body).as_bytes()).unwrap();
        assert_eq!(parsed.top(), "# T\n\nS\n");
    }

    #[test]
    fn four_fields_parse_and_uncertainty_is_only_accepted_in_retained_articles() {
        let fresh = article(EVERY);
        let parsed = Article::parse(fresh.as_bytes()).unwrap();
        assert_eq!(
            Article::parse_retained(fresh.as_bytes()).unwrap(),
            (parsed.clone(), None)
        );
        let retained = fresh.replace(
            r#""disclosure":"D""#,
            r#""disclosure":"D","uncertainty":"U""#,
        );
        assert!(
            Article::parse(retained.as_bytes())
                .unwrap_err()
                .contains("uncertainty")
        );
        assert_eq!(
            Article::parse_retained(retained.as_bytes()).unwrap(),
            (parsed, Some("U".into()))
        );
    }

    #[test]
    fn retained_articles_validate_the_field_type_and_the_remaining_shape() {
        for value in ["null", "1", "true", "[]", "{}"] {
            let text = article(EVERY).replace(
                r#""disclosure":"D""#,
                &format!(r#""disclosure":"D","uncertainty":{value}"#),
            );
            assert!(
                Article::parse_retained(text.as_bytes())
                    .unwrap_err()
                    .contains("uncertainty")
            );
        }
        for (text, named) in [
            (article("[]"), "empty"),
            (
                article(EVERY).replace(r#""title":"T""#, r#""title":" ""#),
                "title",
            ),
            (
                article(EVERY).replace(r#""title":"T""#, r#""title":"T","byline":"B""#),
                "byline",
            ),
            ("[]".into(), "object"),
        ] {
            assert!(
                Article::parse_retained(text.as_bytes())
                    .unwrap_err()
                    .contains(named)
            );
        }
    }

    #[test]
    fn every_element_parses_and_citations_follow_reading_order() {
        let parsed = Article::parse(article(EVERY).as_bytes()).unwrap();
        assert_eq!(parsed.body.len(), 5);
        assert_eq!(
            parsed.citations(),
            [
                "evidence/sources/a.json",
                "evidence/sources/b.json",
                "evidence/sources/c.json",
                "evidence/sources/d.json",
                "evidence/sources/e.json",
            ]
        );
        assert_eq!(parsed.figures(), ["evidence/assets/x.png"]);
    }

    #[test]
    fn every_problem_of_an_article_is_named_at_once() {
        let body = r#"[
          {"type":"heading","level":5,"text":" "},
          {"type":"list","style":"ordered","items":[{"text":" "},{"text":"I","citations":["../x.json"]}]},
          {"type":"comparison","headers":[{"text":"A"}],"rows":[[],[{"text":" "}]]},
          {"type":"figure","asset":"../x.png","alt":" ","caption":" "}
        ]"#;
        let text = article(body).replace(r#""title":"T""#, r#""title":" ""#);
        let parsed: Article = serde_json::from_str(&text).unwrap();
        let problems = parsed.problems();
        assert_eq!(problems.len(), 10, "{problems:#?}");
        let error = Article::parse(text.as_bytes()).unwrap_err();
        assert_eq!(error, problems.join("; "));
    }

    #[test]
    fn anything_outside_the_one_shape_is_refused() {
        let refusals = [
            ("[]", "empty"),
            (r#"[{"type":"heading","level":5,"text":"H"}]"#, "level"),
            (
                r#"[{"type":"list","style":"ordered","items":[]}]"#,
                "no items",
            ),
            (
                r#"[{"type":"list","style":"ordered","items":"bad"}]"#,
                "invalid type",
            ),
            (
                r#"[{"type":"comparison","headers":[{"text":"A"}],"rows":[[]]}]"#,
                "cells",
            ),
            (
                r#"[{"type":"comparison","headers":[],"rows":[]}]"#,
                "comparison",
            ),
            (
                r#"[{"type":"figure","asset":"../x.png","alt":"A","caption":"C"}]"#,
                "asset",
            ),
            (
                r#"[{"type":"figure","asset":"evidence/x.png","alt":" ","caption":"C"}]"#,
                "alt",
            ),
            (
                r#"[{"type":"paragraph","text":"P","citations":["/abs.json"]}]"#,
                "citation",
            ),
            (r#"[{"type":"paragraph","text":"  "}]"#, "nonblank"),
            (r#"[{"type":"paragraph"}]"#, "text"),
            (r#"[{"type":"quote","text":"P"}]"#, "quote"),
            (r#"[{"type":[]}]"#, "invalid"),
            (
                r#"[{"type":"heading","level":2,"text":"H","extra":1}]"#,
                "extra",
            ),
        ];
        for (body, named) in refusals {
            let problem = Article::parse(article(body).as_bytes()).unwrap_err();
            assert!(problem.contains(named), "{body}: {problem}");
        }
        let blank_title = article(EVERY).replace(r#""title":"T""#, r#""title":" ""#);
        assert!(
            Article::parse(blank_title.as_bytes())
                .unwrap_err()
                .contains("title")
        );
        let extra =
            article(EVERY).replace(r#""disclosure":"D""#, r#""disclosure":"D","byline":"x""#);
        assert!(
            Article::parse(extra.as_bytes())
                .unwrap_err()
                .contains("byline")
        );
    }
}

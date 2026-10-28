//! The three-paragraph box and the two lists standards files for a story.

use crate::filing::{Problem, Rule};

pub const BOX: [(&str, &str); 3] = [
    ("first", "**What the records establish.**"),
    ("second", "**What they do not.**"),
    ("third", "**Checked by.**"),
];
pub const MATERIAL: &str = "## Material findings";
pub const CHECKS: &str = "## Checks that held";

/// The rules of one findings file, in reading order; every shape of a findings
/// file names this slice.
pub const RULES: &[Rule] = &[
    Rule::OpensWith {
        ordinal: BOX[0].0,
        label: BOX[0].1,
    },
    Rule::OpensWith {
        ordinal: BOX[1].0,
        label: BOX[1].1,
    },
    Rule::OpensWith {
        ordinal: BOX[2].0,
        label: BOX[2].1,
    },
    Rule::ThreeParagraphBox,
    Rule::SectionAfter {
        title: MATERIAL,
        after: "the box",
    },
    Rule::SectionAfter {
        title: CHECKS,
        after: MATERIAL,
    },
    Rule::ItemsOrNone { title: MATERIAL },
    Rule::ListItemsOnly { title: MATERIAL },
    Rule::ListItemsOnly { title: CHECKS },
    Rule::AtLeastOneItem { title: CHECKS },
    Rule::EndsWith { title: CHECKS },
];

/// The reserved labels and titles no skill may state: the three box labels and
/// the two section titles.
pub fn reserved() -> impl Iterator<Item = &'static str> {
    BOX.into_iter()
        .map(|(_, label)| label)
        .chain([MATERIAL, CHECKS])
}

/// Raw Markdown from standards, with the box's labels and each list item's text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Findings {
    pub box_lines: [String; 3],
    pub material: Vec<String>,
    pub checks: Vec<String>,
}

pub fn parse(text: &str) -> Result<Findings, Vec<Problem>> {
    let lines: Vec<_> = text.lines().collect();
    let first_heading = lines
        .iter()
        .position(|line| heading(line))
        .unwrap_or(lines.len());
    let paragraphs: Vec<_> = lines[..first_heading]
        .split(|line| line.trim().is_empty())
        .filter(|block| !block.is_empty())
        .map(|block| block.join("\n"))
        .collect();
    let mut problems = Vec::new();
    let mut box_lines = [String::new(), String::new(), String::new()];
    for (index, (ordinal, label)) in BOX.into_iter().enumerate() {
        if let Some(paragraph) = paragraphs.get(index) {
            box_lines[index] = paragraph.clone();
        }
        if !box_lines[index].starts_with(label) {
            problems.push(Problem::Rule {
                rule: Rule::OpensWith { ordinal, label },
                text: format!("the {ordinal} paragraph must open with {label}"),
            });
        }
    }
    if paragraphs.len() > 3 {
        problems.push(Problem::Rule {
            rule: Rule::ThreeParagraphBox,
            text: "the box is three paragraphs; a fourth stands before ## Material findings".into(),
        });
    }

    let sections: Vec<_> = lines
        .iter()
        .enumerate()
        .filter(|(_, line)| heading(line))
        .map(|(index, line)| (index, *line))
        .collect();
    if sections.first().is_none_or(|(_, title)| *title != MATERIAL) {
        problems.push(Problem::Rule {
            rule: Rule::SectionAfter {
                title: MATERIAL,
                after: "the box",
            },
            text: "the findings need a ## Material findings section after the box".into(),
        });
    }
    if sections.get(1).is_none_or(|(_, title)| *title != CHECKS) {
        problems.push(Problem::Rule {
            rule: Rule::SectionAfter {
                title: CHECKS,
                after: MATERIAL,
            },
            text: "the findings need a ## Checks that held section after ## Material findings"
                .into(),
        });
    }
    let mut material = Vec::new();
    let mut checks = Vec::new();
    for (number, &(start, title)) in sections.iter().enumerate() {
        let end = sections
            .get(number + 1)
            .map_or(lines.len(), |(index, _)| *index);
        let body = &lines[start + 1..end];
        match (number, title) {
            (0, MATERIAL) => {
                let nonblank: Vec<_> = body.iter().filter(|line| !line.trim().is_empty()).collect();
                if nonblank != [&"None."] {
                    material = list_items(body, MATERIAL, &mut problems);
                    if material.is_empty() {
                        problems.push(Problem::Rule {
                            rule: Rule::ItemsOrNone { title: MATERIAL },
                            text:
                                "## Material findings must list findings or the single line None."
                                    .into(),
                        });
                    }
                }
            }
            (1, CHECKS) => checks = list_items(body, CHECKS, &mut problems),
            _ => problems.push(Problem::Rule {
                rule: Rule::EndsWith { title: CHECKS },
                text: format!(
                    "unexpected heading {title:?}; the findings end with ## Checks that held"
                ),
            }),
        }
    }
    if checks.is_empty() {
        problems.push(Problem::Rule {
            rule: Rule::AtLeastOneItem { title: CHECKS },
            text: "## Checks that held must list at least one check".into(),
        });
    }
    if problems.is_empty() {
        Ok(Findings {
            box_lines,
            material,
            checks,
        })
    } else {
        Err(problems)
    }
}

impl Findings {
    pub fn parse(text: &str) -> Result<Findings, Vec<Problem>> {
        parse(text)
    }

    pub fn sources_checked(&self) -> Option<usize> {
        for (start, _) in self.box_lines[2].match_indices("against ") {
            let rest = &self.box_lines[2][start + "against ".len()..];
            let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
            if rest[digits..].starts_with(" source")
                && let Ok(count) = rest[..digits].parse()
            {
                return Some(count);
            }
        }
        None
    }

    /// The number of material findings **Checked by.** states: 0 for "no
    /// material findings", M for "M material findings" or "1 material
    /// finding", and `None` when it states neither.
    pub fn material_stated(&self) -> Option<usize> {
        let line = &self.box_lines[2];
        for (start, _) in line.match_indices(" material finding") {
            let before = &line[..start];
            let digits = before.bytes().rev().take_while(u8::is_ascii_digit).count();
            if digits > 0 {
                if let Ok(count) = before[before.len() - digits..].parse() {
                    return Some(count);
                }
            } else if before
                .rsplit(char::is_whitespace)
                .next()
                .is_some_and(|word| word.eq_ignore_ascii_case("no"))
            {
                return Some(0);
            }
        }
        None
    }
}

fn heading(line: &str) -> bool {
    line.split_once(' ')
        .is_some_and(|(prefix, _)| !prefix.is_empty() && prefix.bytes().all(|c| c == b'#'))
}

fn list_items(lines: &[&str], title: &'static str, problems: &mut Vec<Problem>) -> Vec<String> {
    let mut items: Vec<String> = Vec::new();
    let mut continuation = false;
    for line in lines {
        if line.trim().is_empty() {
            continuation = false;
        } else if let Some(item) = line.strip_prefix("- ").or_else(|| line.strip_prefix("* ")) {
            if item.trim().is_empty() {
                problems.push(Problem::Rule {
                    rule: Rule::ListItemsOnly { title },
                    text: format!("{title} has an empty list item"),
                });
                continuation = false;
            } else {
                items.push(item.trim().into());
                continuation = true;
            }
        } else if continuation && line.starts_with([' ', '\t']) {
            let item = items
                .last_mut()
                .expect("a continuation follows a list item");
            item.push(' ');
            item.push_str(line.trim());
        } else {
            problems.push(Problem::Rule {
                rule: Rule::ListItemsOnly { title },
                text: format!("{title} must contain only list items; found {line:?}"),
            });
        }
    }
    items
}

/// The first sentence, including its closing punctuation.
pub fn first_sentence(text: &str) -> &str {
    for (index, character) in text.char_indices() {
        if matches!(character, '.' | '!' | '?')
            && text[index + 1..]
                .chars()
                .next()
                .is_none_or(char::is_whitespace)
        {
            return &text[..index + 1];
        }
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;
    use gazette_fakes::harness::SHAPED_FINDINGS;
    #[test]
    fn each_problem_the_parser_reports_is_one_of_its_rules() {
        let bad = [
            (
                SHAPED_FINDINGS.replace("**What the records establish.**", "Established."),
                Rule::OpensWith {
                    ordinal: "first",
                    label: "**What the records establish.**",
                },
            ),
            (
                SHAPED_FINDINGS.replace("**What they do not.**", "Unestablished."),
                Rule::OpensWith {
                    ordinal: "second",
                    label: "**What they do not.**",
                },
            ),
            (
                SHAPED_FINDINGS.replace("**Checked by.**", "Checked."),
                Rule::OpensWith {
                    ordinal: "third",
                    label: "**Checked by.**",
                },
            ),
            (
                SHAPED_FINDINGS.replace(
                    "\n\n## Material findings",
                    "\n\nFourth paragraph.\n\n## Material findings",
                ),
                Rule::ThreeParagraphBox,
            ),
            (
                SHAPED_FINDINGS.replace("## Material findings", "## Findings"),
                Rule::SectionAfter {
                    title: "## Material findings",
                    after: "the box",
                },
            ),
            (
                SHAPED_FINDINGS.replace("## Checks that held", "## Checks"),
                Rule::SectionAfter {
                    title: "## Checks that held",
                    after: "## Material findings",
                },
            ),
            (
                SHAPED_FINDINGS.replace(
                    "- The headline said every user. The record names free accounts.",
                    "",
                ),
                Rule::ItemsOrNone {
                    title: "## Material findings",
                },
            ),
            (
                SHAPED_FINDINGS.replace(
                    "- The headline said every user. The record names free accounts.",
                    "- ",
                ),
                Rule::ListItemsOnly {
                    title: "## Material findings",
                },
            ),
            (
                SHAPED_FINDINGS.replace("- The date.", "The date."),
                Rule::ListItemsOnly {
                    title: "## Checks that held",
                },
            ),
            (
                SHAPED_FINDINGS.replace("- The date.\n- The count,\n  as wrapped.\n", ""),
                Rule::AtLeastOneItem {
                    title: "## Checks that held",
                },
            ),
            (
                format!("{SHAPED_FINDINGS}\n## Another section\n"),
                Rule::EndsWith {
                    title: "## Checks that held",
                },
            ),
        ];
        let mut reported = Vec::new();
        for (text, expected) in bad {
            let problems = parse(&text).unwrap_err();
            assert!(
                problems.iter().any(
                    |problem| matches!(problem, Problem::Rule { rule, .. } if *rule == expected)
                ),
                "{expected:?}: {problems:?}"
            );
            for problem in problems {
                match problem {
                    Problem::Rule { rule, .. } => {
                        assert!(RULES.contains(&rule), "{rule:?}");
                        reported.push(rule);
                    }
                    other => panic!("{other:?}"),
                }
            }
        }
        for rule in RULES {
            assert!(reported.contains(rule), "{rule:?} was not reported");
        }
    }

    #[test]
    fn the_skeleton_filled_in_parses_as_findings() {
        let filled = crate::filing::skeleton(crate::filing::Skeleton::Findings)
            .replace("M material findings, repaired. Or: Standards, against N sources, before publication; no material findings.", "1 material finding, repaired.")
            .replace("N sources", "2 sources")
            .replace(
                "\n\nOr, with no material findings, this section is one unbulleted line:\n\nNone.",
                "",
            );
        let findings = parse(&filled).unwrap();
        assert_eq!(findings.material.len(), 1);
        assert_eq!(findings.checks.len(), 1);
    }

    #[test]
    fn the_skeleton_shows_no_material_findings_as_one_unbulleted_line() {
        let skeleton = crate::filing::skeleton(crate::filing::Skeleton::Findings);
        let section = skeleton
            .split("## Material findings\n\n")
            .nth(1)
            .unwrap()
            .split("\n\n## Checks that held")
            .next()
            .unwrap();
        let (list, none) = section.rsplit_once("\n\n").unwrap();
        assert_eq!(none, "None.");
        assert!(list.starts_with("- ") && !list.contains("None"), "{list}");
        let filled = skeleton
            .replace(section, none)
            .replace("M material findings, repaired. Or: Standards, against N sources, before publication; ", "")
            .replace("N sources", "2 sources");
        let findings = parse(&filled).unwrap();
        assert!(findings.material.is_empty());
        assert_eq!(findings.material_stated(), Some(0));
    }

    #[test]
    fn reserved_labels_are_the_box_and_the_two_titles() {
        assert_eq!(
            reserved().collect::<Vec<_>>(),
            [
                "**What the records establish.**",
                "**What they do not.**",
                "**Checked by.**",
                "## Material findings",
                "## Checks that held"
            ]
        );
    }

    #[test]
    fn a_shaped_file_parses_into_its_box_and_lists() {
        let findings = parse(SHAPED_FINDINGS).unwrap();
        assert!(findings.box_lines[0].starts_with("**What the records establish.**"));
        assert_eq!(findings.material.len(), 1);
        assert_eq!(
            first_sentence(&findings.material[0]),
            "The headline said every user."
        );
        assert_eq!(findings.checks, ["The date.", "The count, as wrapped."]);
        assert_eq!(findings.sources_checked(), Some(3));
        assert_eq!(findings.material_stated(), Some(1));
    }

    #[test]
    fn checked_by_states_the_material_count_in_figures_or_none() {
        for (stated, expected) in [
            ("no material findings", Some(0)),
            ("No material findings", Some(0)),
            ("2 material findings, repaired", Some(2)),
            ("12 material findings, repaired", Some(12)),
            ("some material findings", None),
            ("two material findings, repaired", None),
            ("material findings", None),
        ] {
            let text = SHAPED_FINDINGS.replace("1 material finding, repaired", stated);
            assert_eq!(
                parse(&text).unwrap().material_stated(),
                expected,
                "{stated}"
            );
        }
    }

    #[test]
    fn none_is_the_one_line_of_a_clean_pass() {
        let clean = SHAPED_FINDINGS.replace(
            "- The headline said every user. The record names free accounts.",
            "None.",
        );
        assert!(parse(&clean).unwrap().material.is_empty());
    }

    #[test]
    fn every_departure_from_the_shape_is_named() {
        for (from, to, problem) in [
            (
                "**What they do not.**",
                "**What is missing.**",
                "the second paragraph must open with **What they do not.**",
            ),
            (
                "## Checks that held\n\n- The date.\n- The count,\n  as wrapped.\n",
                "## Checks that held\n",
                "## Checks that held must list at least one check",
            ),
            (
                "## Material findings",
                "## Findings",
                "the findings need a ## Material findings section after the box",
            ),
            (
                "\n\n## Material findings",
                "\n\nAn aside.\n\n## Material findings",
                "the box is three paragraphs; a fourth stands before ## Material findings",
            ),
        ] {
            let problems = parse(&SHAPED_FINDINGS.replace(from, to)).unwrap_err();
            assert!(
                problems.iter().any(|p| p.text() == problem),
                "{to}: {problems:?}"
            );
        }
    }

    #[test]
    fn findings_refuse_unlisted_prose_extra_sections_and_mixed_none() {
        for text in [
            SHAPED_FINDINGS.replace("- The date.", "The date."),
            SHAPED_FINDINGS.replace("## Material findings", "## Other"),
            SHAPED_FINDINGS.replace("## Checks that held", "## Material findings"),
            SHAPED_FINDINGS.replace(
                "- The headline said every user. The record names free accounts.",
                "None.\n- Another finding.",
            ),
            SHAPED_FINDINGS.replace(
                "- The headline said every user. The record names free accounts.",
                "",
            ),
            format!("{SHAPED_FINDINGS}\nA closing aside.\n"),
            format!("{SHAPED_FINDINGS}\n## Another section\n"),
        ] {
            assert!(parse(&text).is_err(), "{text}");
        }
        let wrapped = SHAPED_FINDINGS
            .replace("The seed served it.", "The seed\nserved it.")
            .replace("- The date.", "* The date.");
        let findings = parse(&wrapped.replace('\n', "\r\n")).unwrap();
        assert!(findings.box_lines[0].contains("The seed\nserved it."));
        assert_eq!(findings.checks, ["The date.", "The count, as wrapped."]);
        let missing_count = SHAPED_FINDINGS.replace("against 3 sources", "against sources");
        assert_eq!(parse(&missing_count).unwrap().sources_checked(), None);
        let singular = SHAPED_FINDINGS.replace("against 3 sources", "against 1 source");
        assert_eq!(parse(&singular).unwrap().sources_checked(), Some(1));
    }

    #[test]
    fn the_first_sentence_ends_at_punctuation_followed_by_a_space() {
        for (text, expected) in [
            ("One! Two.", "One!"),
            ("One? Two.", "One?"),
            ("One. Two.", "One."),
            ("Version 1.2 holds.", "Version 1.2 holds."),
            ("No punctuation", "No punctuation"),
            ("An élève. Next.", "An élève."),
            ("", ""),
        ] {
            assert_eq!(first_sentence(text), expected);
        }
    }

    #[test]
    fn a_sentence_ends_before_any_whitespace_or_at_the_end() {
        for (text, expected) in [
            ("The count was ten.\n\nIt was nine.", "The count was ten."),
            ("One!\nTwo.", "One!"),
            ("One?\tTwo.", "One?"),
            ("One.\r\nTwo.", "One."),
            ("One.\u{2003}Two.", "One."),
            ("One!", "One!"),
            ("One?", "One?"),
            ("One.", "One."),
            ("Version 1.2 holds.\nMore detail.", "Version 1.2 holds."),
        ] {
            assert_eq!(first_sentence(text), expected, "{text:?}");
        }
    }
}

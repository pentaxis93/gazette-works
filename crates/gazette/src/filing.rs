//! The form of each filed file, stated in the prompt and in repair problems.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rule {
    Prose,
    OpensWith {
        ordinal: &'static str,
        label: &'static str,
    },
    ThreeParagraphBox,
    SectionAfter {
        title: &'static str,
        after: &'static str,
    },
    ListItemsOnly {
        title: &'static str,
    },
    ItemsOrNone {
        title: &'static str,
    },
    AtLeastOneItem {
        title: &'static str,
    },
    EndsWith {
        title: &'static str,
    },
    SourcesCounted,
    MaterialCounted,
    NamesOneOf {
        what: &'static str,
    },
    FindingsOrHeld,
    Slug,
    StoryId,
    CommissionedOnce,
    OneLongView,
    HasALongView,
    LeadsTheEdition,
    CorrectsDelivered,
    SinglesOutPublished,
    QuotedFromMemo,
    RoleDirectory,
    SkillName,
    SkillFrontmatter,
    PluginName,
    NoFilingForm,
    ToolFiled {
        tool: &'static str,
        file: &'static str,
    },
    MayBeEmpty,
}

/// The rules of two slices in order, in an array of their combined length.
pub const fn joined<const N: usize>(first: &[Rule], then: &[Rule]) -> [Rule; N] {
    assert!(
        N == first.len() + then.len(),
        "joined rules must match the array length"
    );
    let mut rules = [Rule::Prose; N];
    let mut index = 0;
    while index < first.len() {
        rules[index] = first[index];
        index += 1;
    }
    index = 0;
    while index < then.len() {
        rules[first.len() + index] = then[index];
        index += 1;
    }
    rules
}

impl Rule {
    pub fn statement(&self) -> String {
        match self {
            Self::Prose => "The file is nonblank prose.".into(),
            Self::OpensWith { ordinal, label } => format!("The {ordinal} paragraph opens with {label}"),
            Self::ThreeParagraphBox => "The opening box has exactly three paragraphs.".into(),
            Self::SectionAfter { title, after } => format!("The {title} section follows {after}."),
            Self::ListItemsOnly { title } => format!("The {title} section contains only list items."),
            Self::ItemsOrNone { title } => format!("The {title} section contains list items or the single unbulleted line None."),
            Self::AtLeastOneItem { title } => format!("The {title} section contains at least one list item."),
            Self::EndsWith { title } => format!("The file ends with the {title} section."),
            Self::SourcesCounted => "**Checked by.** says against N sources, where N is the number of distinct sources the page cites.".into(),
            Self::MaterialCounted => "**Checked by.** states the number of material findings listed in ## Material findings.".into(),
            Self::NamesOneOf { what } => format!("The filename names {what}."),
            Self::FindingsOrHeld => "Each revised story or brief has findings/<slug>.md or held/<slug>.md.".into(),
            Self::Slug => "The filename is a valid slug.".into(),
            Self::StoryId => "The filename is a valid story ID.".into(),
            Self::CommissionedOnce => "Each slug is commissioned only once today.".into(),
            Self::OneLongView => "The edition has one long view: long-view/ holds at most one commission.".into(),
            Self::HasALongView => "The edition has a long view: long-view/ holds its commission.".into(),
            Self::LeadsTheEdition => "The edition has a story to lead.".into(),
            Self::CorrectsDelivered => "The correction names a delivered story.".into(),
            Self::SinglesOutPublished => "The passage singles out a published story or brief.".into(),
            Self::QuotedFromMemo => "The passage appears in memo.md word for word; only its line wrapping may differ.".into(),
            Self::RoleDirectory => "The skill's directory names a newsroom role.".into(),
            Self::SkillName => "The skill's name starts with a lowercase letter and contains only lowercase letters, digits and hyphens.".into(),
            Self::SkillFrontmatter => "The skill opens with frontmatter giving its name and its description.".into(),
            Self::PluginName => "The frontmatter's name is the plugin's name for the skill: <role> for skills/<role>/shift/SKILL.md, <role>-<name> for any other.".into(),
            Self::NoFilingForm => "A skill states no label or section title the works checks; the works states the form of a filing, a skill states the judgment.".into(),
            Self::ToolFiled { tool, file } => format!("{file} is filed with the {tool} tool."),
            Self::MayBeEmpty => {
                "The file is there; it is empty when there is nothing to report.".into()
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Problem {
    Rule { rule: Rule, text: String },
    Tool { tool: &'static str, text: String },
    Other(String),
}

impl Problem {
    pub fn text(&self) -> &str {
        match self {
            Self::Rule { text, .. } | Self::Tool { text, .. } | Self::Other(text) => text,
        }
    }

    pub fn restated(&self) -> String {
        match self {
            Self::Rule { rule, text } => format!("{text}\nRule: {}", rule.statement()),
            Self::Tool { tool, text } => format!("{text}\nFiled through the {tool} tool."),
            Self::Other(text) => text.clone(),
        }
    }

    pub fn other(text: impl Into<String>) -> Problem {
        Self::Other(text.into())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Skeleton {
    Prose,
    Findings,
    Skill,
    Passage,
    Notice,
}

pub struct Shape {
    pub file: &'static str,
    pub holds: &'static str,
    pub skeleton: Skeleton,
    pub rules: &'static [Rule],
}

/// The files a role writes and the tools it files structured hand-overs
/// through.
pub struct Filing {
    pub write: &'static str,
    pub tools: &'static [&'static str],
    pub shapes: &'static [Shape],
}

impl Filing {
    pub fn states(&self, rule: Rule) -> bool {
        self.shapes.iter().any(|shape| shape.rules.contains(&rule))
    }

    pub fn broke(&self, rule: Rule, text: impl Into<String>) -> Problem {
        debug_assert!(self.states(rule));
        Problem::Rule {
            rule,
            text: text.into(),
        }
    }

    pub fn section(&self) -> String {
        let mut section = "# Filing\n\n".to_string();
        let mut parts = Vec::new();
        if !self.write.is_empty() {
            parts.push(format!("Write in the output directory: {}.", self.write));
        }
        if !self.tools.is_empty() {
            parts.push(format!(
                "File through the tools: {}.",
                self.tools.join(", ")
            ));
        }
        if !parts.is_empty() {
            section.push_str(&parts.join(" "));
            section.push_str("\n\n");
        }
        for (index, shape) in self.shapes.iter().enumerate() {
            if index > 0 {
                section.push('\n');
            }
            section.push_str(&format!("## {}\n\n{}\n\n", shape.file, shape.holds));
            if shape.skeleton != Skeleton::Prose {
                section.push_str(&format!("```\n{}\n```\n\n", skeleton(shape.skeleton)));
            }
            section.push_str("Rules:\n");
            for rule in shape.rules {
                section.push_str(&format!("- {}\n", rule.statement()));
            }
        }
        section
    }
}

/// The first label or title the works checks that `text` states anywhere
/// in a line: a findings file's box labels and section titles, or the
/// prompt's `# Filing` heading. A skill states none of them.
pub fn form_stated(text: &str) -> Option<&'static str> {
    text.lines().find_map(|line| {
        crate::findings::reserved()
            .chain(["# Filing"])
            .find(|label| line.contains(label))
    })
}

pub fn skeleton(kind: Skeleton) -> &'static str {
    match kind {
        Skeleton::Findings => "**What the records establish.** The claims the sources bear out, in one or two sentences a stranger can carry away.

**What they do not.** Where the record stops: the build nobody ran, the count nobody took, the claim you could not examine, each as a fact about the subject and its evidence.

**Checked by.** Standards, against N sources, before publication; M material findings, repaired. Or: Standards, against N sources, before publication; no material findings.

## Material findings

- One sentence saying what the reader would have believed differently, then the passage, its evidence and the smallest repair the evidence supports.

Or, with no material findings, this section is one unbulleted line:

None.

## Checks that held

- One claim you checked and found standing.",
        Skeleton::Notice => "A Gazette story on <date> said <what it said>. <What is right>. Gazette has corrected the story.",
        Skeleton::Skill => "---
name: <role>-<name>, or <role> for the shift skill
description: <one sentence saying when the role reaches for this skill>
---

# <Title>

<The judgment and the technique, with an example from real journalism or plainly hypothetical.>",
        Skeleton::Passage => "<The memo's sentences about this story, word for word.>",
        Skeleton::Prose => "",
    }
}

#[cfg(test)]
mod tests {
    use super::{Filing, Problem, Rule, Shape, Skeleton};

    #[test]
    fn joining_rule_slices_preserves_their_order_and_parameters() {
        const JOINED: [Rule; 4] = super::joined(
            &[
                Rule::Prose,
                Rule::NamesOneOf {
                    what: "a story or brief",
                },
            ],
            &[Rule::SourcesCounted, Rule::MaterialCounted],
        );
        assert_eq!(
            JOINED,
            [
                Rule::Prose,
                Rule::NamesOneOf {
                    what: "a story or brief",
                },
                Rule::SourcesCounted,
                Rule::MaterialCounted,
            ]
        );
        assert_eq!(super::joined::<0>(&[], &[]), []);
        assert_eq!(super::joined::<1>(&[], &[Rule::Prose]), [Rule::Prose]);
        assert_eq!(super::joined::<1>(&[Rule::Prose], &[]), [Rule::Prose]);
    }

    #[test]
    #[should_panic(expected = "joined rules must match the array length")]
    fn joining_rules_refuses_an_array_that_is_too_short() {
        super::joined::<0>(&[Rule::Prose], &[]);
    }

    #[test]
    #[should_panic(expected = "joined rules must match the array length")]
    fn joining_rules_refuses_an_array_that_is_too_long() {
        super::joined::<2>(&[], &[Rule::Prose]);
    }

    #[test]
    fn every_rule_has_a_statement_that_names_what_it_checks() {
        assert_eq!(Rule::Prose.statement(), "The file is nonblank prose.");
        assert_eq!(
            Rule::OpensWith {
                ordinal: "first",
                label: "**What the records establish.**"
            }
            .statement(),
            "The first paragraph opens with **What the records establish.**"
        );
        assert_eq!(
            Rule::ThreeParagraphBox.statement(),
            "The opening box has exactly three paragraphs."
        );
        assert_eq!(
            Rule::SectionAfter {
                title: "Material findings",
                after: "the opening box"
            }
            .statement(),
            "The Material findings section follows the opening box."
        );
        assert_eq!(
            Rule::ListItemsOnly {
                title: "Material findings"
            }
            .statement(),
            "The Material findings section contains only list items."
        );
        assert_eq!(
            Rule::ItemsOrNone {
                title: "Material findings"
            }
            .statement(),
            "The Material findings section contains list items or the single unbulleted line None."
        );
        assert_eq!(
            Rule::AtLeastOneItem { title: "Sources" }.statement(),
            "The Sources section contains at least one list item."
        );
        assert_eq!(
            Rule::EndsWith { title: "Sources" }.statement(),
            "The file ends with the Sources section."
        );
        assert_eq!(
            Rule::SourcesCounted.statement(),
            "**Checked by.** says against N sources, where N is the number of distinct sources the page cites."
        );
        assert_eq!(
            Rule::MaterialCounted.statement(),
            "**Checked by.** states the number of material findings listed in ## Material findings."
        );
        assert_eq!(
            Rule::NamesOneOf {
                what: "a story, a brief or the edition"
            }
            .statement(),
            "The filename names a story, a brief or the edition."
        );
        assert_eq!(
            Rule::FindingsOrHeld.statement(),
            "Each revised story or brief has findings/<slug>.md or held/<slug>.md."
        );
        assert_eq!(Rule::Slug.statement(), "The filename is a valid slug.");
        assert_eq!(
            Rule::StoryId.statement(),
            "The filename is a valid story ID."
        );
        assert_eq!(
            Rule::CommissionedOnce.statement(),
            "Each slug is commissioned only once today."
        );
        assert_eq!(
            Rule::LeadsTheEdition.statement(),
            "The edition has a story to lead."
        );
        assert_eq!(
            Rule::HasALongView.statement(),
            "The edition has a long view: long-view/ holds its commission."
        );
        assert_eq!(
            Rule::CorrectsDelivered.statement(),
            "The correction names a delivered story."
        );
        assert_eq!(
            Rule::SinglesOutPublished.statement(),
            "The passage singles out a published story or brief."
        );
        assert_eq!(
            Rule::QuotedFromMemo.statement(),
            "The passage appears in memo.md word for word; only its line wrapping may differ."
        );
        assert_eq!(
            Rule::RoleDirectory.statement(),
            "The skill's directory names a newsroom role."
        );
        assert_eq!(
            Rule::SkillName.statement(),
            "The skill's name starts with a lowercase letter and contains only lowercase letters, digits and hyphens."
        );
        assert_eq!(
            Rule::SkillFrontmatter.statement(),
            "The skill opens with frontmatter giving its name and its description."
        );
        assert_eq!(
            Rule::PluginName.statement(),
            "The frontmatter's name is the plugin's name for the skill: <role> for skills/<role>/shift/SKILL.md, <role>-<name> for any other."
        );
        assert_eq!(
            Rule::NoFilingForm.statement(),
            "A skill states no label or section title the works checks; the works states the form of a filing, a skill states the judgment."
        );
        assert_eq!(
            Rule::ToolFiled {
                tool: "file_budget",
                file: "budget.json"
            }
            .statement(),
            "budget.json is filed with the file_budget tool."
        );
    }

    #[test]
    fn a_filing_section_lists_each_shape_with_its_skeleton_and_rules() {
        const SHAPES: &[Shape] = &[Shape {
            file: "memo.md",
            holds: "the reader's editor's judgment of the edition",
            skeleton: Skeleton::Prose,
            rules: &[Rule::Prose],
        }];
        let filing = Filing {
            write: "memo.md",
            tools: &[],
            shapes: SHAPES,
        };
        let section = filing.section();
        assert_eq!(
            section,
            "# Filing\n\nWrite in the output directory: memo.md.\n\n## memo.md\n\nthe reader's editor's judgment of the edition\n\nRules:\n- The file is nonblank prose.\n"
        );
        assert!(!section.contains("```"));
    }

    #[test]
    fn the_filing_instructions_join_nonempty_parts_on_one_line() {
        for (write, tools, expected) in [
            ("", &[][..], "# Filing\n\n"),
            (
                "memo.md",
                &[][..],
                "# Filing\n\nWrite in the output directory: memo.md.\n\n",
            ),
            (
                "",
                &["file_brief"][..],
                "# Filing\n\nFile through the tools: file_brief.\n\n",
            ),
            (
                "writing.md",
                &["record_source", "file_article"][..],
                "# Filing\n\nWrite in the output directory: writing.md. File through the tools: record_source, file_article.\n\n",
            ),
        ] {
            assert_eq!(
                Filing {
                    write,
                    tools,
                    shapes: &[]
                }
                .section(),
                expected
            );
        }
    }

    #[test]
    fn shapes_appear_in_order_and_a_form_has_a_fenced_block() {
        let filing = Filing {
            write: "",
            tools: &[],
            shapes: &[
                Shape {
                    file: "memo.md",
                    holds: "the judgment",
                    skeleton: Skeleton::Prose,
                    rules: &[Rule::Prose],
                },
                Shape {
                    file: "findings/edition.md",
                    holds: "the findings",
                    skeleton: Skeleton::Findings,
                    rules: &[Rule::ThreeParagraphBox, Rule::SourcesCounted],
                },
            ],
        };
        assert_eq!(
            filing.section(),
            "# Filing\n\n## memo.md\n\nthe judgment\n\nRules:\n- The file is nonblank prose.\n\n## findings/edition.md\n\nthe findings\n\n```\n**What the records establish.** The claims the sources bear out, in one or two sentences a stranger can carry away.\n\n**What they do not.** Where the record stops: the build nobody ran, the count nobody took, the claim you could not examine, each as a fact about the subject and its evidence.\n\n**Checked by.** Standards, against N sources, before publication; M material findings, repaired. Or: Standards, against N sources, before publication; no material findings.\n\n## Material findings\n\n- One sentence saying what the reader would have believed differently, then the passage, its evidence and the smallest repair the evidence supports.\n\nOr, with no material findings, this section is one unbulleted line:\n\nNone.\n\n## Checks that held\n\n- One claim you checked and found standing.\n```\n\nRules:\n- The opening box has exactly three paragraphs.\n- **Checked by.** says against N sources, where N is the number of distinct sources the page cites.\n"
        );
    }

    #[test]
    fn a_rule_problem_restates_its_rule_and_a_tool_problem_names_its_tool() {
        let filing = Filing {
            write: "memo.md",
            tools: &[],
            shapes: &[Shape {
                file: "memo.md",
                holds: "",
                skeleton: Skeleton::Prose,
                rules: &[Rule::Prose],
            }],
        };
        let problem = filing.broke(Rule::Prose, "memo.md is empty");
        assert_eq!(problem.text(), "memo.md is empty");
        assert_eq!(
            problem.restated(),
            "memo.md is empty\nRule: The file is nonblank prose."
        );
        let tool = Problem::Tool {
            tool: "file_budget",
            text: "budget.json is missing".into(),
        };
        assert_eq!(tool.text(), "budget.json is missing");
        assert_eq!(
            tool.restated(),
            "budget.json is missing\nFiled through the file_budget tool."
        );
        let other = Problem::other("cannot read findings/: denied");
        assert_eq!(other.text(), "cannot read findings/: denied");
        assert_eq!(other.restated(), "cannot read findings/: denied");
    }

    #[test]
    fn states_checks_the_rules_of_every_shape_including_their_parameters() {
        let filing = Filing {
            write: "",
            tools: &[],
            shapes: &[
                Shape {
                    file: "memo.md",
                    holds: "",
                    skeleton: Skeleton::Prose,
                    rules: &[Rule::Prose],
                },
                Shape {
                    file: "findings/edition.md",
                    holds: "",
                    skeleton: Skeleton::Findings,
                    rules: &[Rule::EndsWith { title: "Sources" }],
                },
            ],
        };
        assert!(filing.states(Rule::Prose));
        assert!(filing.states(Rule::EndsWith { title: "Sources" }));
        assert!(!filing.states(Rule::EndsWith {
            title: "Material findings"
        }));
        assert!(!filing.states(Rule::Slug));
        assert!(
            !Filing {
                write: "",
                tools: &[],
                shapes: &[]
            }
            .states(Rule::Prose)
        );
    }

    #[cfg(debug_assertions)]
    #[test]
    #[should_panic]
    fn broke_requires_the_filing_to_state_the_rule() {
        Filing {
            write: "",
            tools: &[],
            shapes: &[],
        }
        .broke(Rule::Prose, "memo.md is empty");
    }
}

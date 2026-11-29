//! The source, interview and notebook records held with a published story.

use crate::bindings::Harness;
use crate::handover::{Pointer, SourceDescriptor};
use crate::ids::EditionDate;
use crate::json;
use crate::marks::ArticleMarks;
use crate::roles::Role;
use crate::tools::args;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// A permanent pointer or the name of Gazette's held copy.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum SourceRecord {
    File {
        public_url: String,
        captured_at: String,
        description: String,
        repository: String,
        commit: String,
        path: String,
    },
    Patch {
        public_url: String,
        captured_at: String,
        description: String,
        repository: String,
        patch: String,
        revision: String,
    },
    Issue {
        public_url: String,
        captured_at: String,
        description: String,
        repository: String,
        issue: String,
        operation: String,
    },
    Capture {
        public_url: String,
        captured_at: String,
        description: String,
        file: String,
    },
}

impl SourceRecord {
    pub fn of(descriptor: &SourceDescriptor, copy_sha256: &str) -> SourceRecord {
        let public_url = descriptor.public_url.clone();
        let captured_at = descriptor.captured_at.clone();
        let description = descriptor.description.clone();
        match &descriptor.pointer {
            Some(Pointer::File {
                repository,
                commit,
                path,
            }) => Self::File {
                public_url,
                captured_at,
                description,
                repository: repository.clone(),
                commit: commit.clone(),
                path: path.clone(),
            },
            Some(Pointer::Patch {
                repository,
                patch,
                revision,
            }) => Self::Patch {
                public_url,
                captured_at,
                description,
                repository: repository.clone(),
                patch: patch.clone(),
                revision: revision.clone(),
            },
            Some(Pointer::Issue {
                repository,
                issue,
                operation,
            }) => Self::Issue {
                public_url,
                captured_at,
                description,
                repository: repository.clone(),
                issue: issue.clone(),
                operation: operation.clone(),
            },
            None => Self::Capture {
                public_url,
                captured_at,
                description,
                file: copy_sha256.into(),
            },
        }
    }
}

/// A source as published, including captures that predate the kind field.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Source {
    Record(SourceRecord),
    Earlier(SourceDescriptor),
}

pub fn read_source(bytes: &[u8], what: &str) -> Result<Source, String> {
    let value: serde_json::Value = json::parse(bytes, what)?;
    if value
        .as_object()
        .is_some_and(|object| object.contains_key("kind"))
    {
        json::parse(bytes, what).map(Source::Record)
    } else {
        json::parse(bytes, what).map(Source::Earlier)
    }
}

impl Source {
    pub fn public_url(&self) -> &str {
        match self {
            Self::Earlier(descriptor) => &descriptor.public_url,
            Self::Record(
                SourceRecord::File { public_url, .. }
                | SourceRecord::Patch { public_url, .. }
                | SourceRecord::Issue { public_url, .. }
                | SourceRecord::Capture { public_url, .. },
            ) => public_url,
        }
    }

    pub fn captured_at(&self) -> &str {
        match self {
            Self::Earlier(descriptor) => &descriptor.captured_at,
            Self::Record(
                SourceRecord::File { captured_at, .. }
                | SourceRecord::Patch { captured_at, .. }
                | SourceRecord::Issue { captured_at, .. }
                | SourceRecord::Capture { captured_at, .. },
            ) => captured_at,
        }
    }

    pub fn description(&self) -> &str {
        match self {
            Self::Earlier(descriptor) => &descriptor.description,
            Self::Record(
                SourceRecord::File { description, .. }
                | SourceRecord::Patch { description, .. }
                | SourceRecord::Issue { description, .. }
                | SourceRecord::Capture { description, .. },
            ) => description,
        }
    }

    pub fn token(&self) -> String {
        let (kind, id) = match self {
            Self::Record(SourceRecord::File { commit, .. }) => ("commit", commit),
            Self::Record(SourceRecord::Patch { revision, .. }) => ("revision", revision),
            Self::Record(SourceRecord::Issue { operation, .. }) => ("operation", operation),
            Self::Record(SourceRecord::Capture { .. }) => return "copy held".into(),
            Self::Earlier(descriptor) => {
                return match &descriptor.revision {
                    Some(revision) => format!(
                        "copy held · revision {}",
                        revision.chars().take(7).collect::<String>()
                    ),
                    None => "copy held".into(),
                };
            }
        };
        format!("{kind} {}", id.chars().take(7).collect::<String>())
    }

    pub fn copy(&self) -> Option<&str> {
        match self {
            Self::Earlier(descriptor) => Some(&descriptor.file),
            Self::Record(SourceRecord::Capture { file, .. }) => Some(file),
            _ => None,
        }
    }
}

/// The kind of interview the record labels.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub enum InterviewKind {
    #[serde(rename = "agent interview, in writing")]
    AgentInWriting,
}

/// Who asked an agent, in writing, and which repository and model answered.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct InterviewLabel {
    pub kind: InterviewKind,
    pub date: String,
    pub asked_by: Role,
    pub repository: String,
    pub revision: String,
    pub harness: Harness,
    pub model: String,
    pub questions: u32,
}

/// The harness and model that produced an accepted shift's work.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Launched {
    pub harness: Harness,
    pub model: String,
}

/// A reader's editor passage about this story, linked to its memo's edition.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct MemoEntry {
    pub edition: EditionDate,
    pub harness: Harness,
    pub model: String,
    pub passage: String,
}

/// What the story's other records do not hold: its newsroom and memo passages.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct NotebookRecord {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub roles: Option<BTreeMap<Role, Launched>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub works: Option<String>,
    /// The commit of gazette-craft the day ran from.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub craft: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub key: Option<String>,
    #[serde(default)]
    pub memos: Vec<MemoEntry>,
}

impl NotebookRecord {
    pub fn predates(&self) -> bool {
        self.works.is_none()
    }
}

/// Schemas carried by every commit that writes the paper's README: the
/// source, interview, notebook and marks records.
pub fn schema_files() -> crate::paper::Tree {
    BTreeMap::from([
        (
            "schemas/source.schema.json".into(),
            json::to_bytes(&args::schema_for::<SourceRecord>()),
        ),
        (
            "schemas/interview.schema.json".into(),
            json::to_bytes(&args::schema_for::<InterviewLabel>()),
        ),
        (
            "schemas/notebook.schema.json".into(),
            json::to_bytes(&args::schema_for::<NotebookRecord>()),
        ),
        (
            "schemas/marks.schema.json".into(),
            json::to_bytes(&args::schema_for::<ArticleMarks>()),
        ),
    ])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{bindings::Harness, json, roles::Role};
    #[test]
    fn each_source_shape_serializes_in_the_designs_order() {
        let file = SourceRecord::File {
            public_url: "https://x.invalid/f".into(),
            captured_at: "2026-10-25T00:00:00Z".into(),
            description: "The example config".into(),
            repository: "rad:z4De6Hp2tRvKbzFq85uyybQucNnii".into(),
            commit: "073780f66789a044eb4235bcf7af883eb87e7c69".into(),
            path: "config/docket.example.toml".into(),
        };
        let text = String::from_utf8(json::to_bytes(&file)).unwrap();
        let keys: Vec<_> = [
            "\"kind\"",
            "\"public_url\"",
            "\"captured_at\"",
            "\"description\"",
            "\"repository\"",
            "\"commit\"",
            "\"path\"",
        ]
        .iter()
        .map(|key| text.find(key).unwrap())
        .collect();
        assert!(keys.windows(2).all(|pair| pair[0] < pair[1]), "{text}");
        assert!(text.contains("\"kind\": \"file\""), "{text}");
    }

    #[test]
    fn a_record_without_kind_is_an_earlier_capture_with_its_revision() {
        let earlier = br#"{"public_url":"https://x.invalid/a","captured_at":"2026-10-17T00:00:00Z","description":"A","file":"aa39","revision":"64849807f8913c91a32d1e3c1fdd6cf0a5121594"}"#;
        let source = read_source(earlier, "a.json").unwrap();
        assert_eq!(source.token(), "copy held · revision 6484980");
        assert_eq!(source.copy(), Some("aa39"));
        let capture = br#"{"kind":"capture","public_url":"https://x.invalid/a","captured_at":"t","description":"A","file":"bb"}"#;
        assert_eq!(read_source(capture, "b.json").unwrap().token(), "copy held");
        assert!(read_source(br#"{"kind":"capture","public_url":"https://x.invalid/a","captured_at":"t","description":"A","file":"bb","extra":1}"#, "c.json").is_err());
    }

    #[test]
    fn the_notebook_record_omits_what_it_does_not_hold() {
        let record = NotebookRecord {
            memos: vec![MemoEntry {
                edition: "2026-10-25".parse().unwrap(),
                harness: Harness::Claude,
                model: "claude-opus-5-5".into(),
                passage: "The lead told it.".into(),
            }],
            ..Default::default()
        };
        let value: serde_json::Value = serde_json::from_slice(&json::to_bytes(&record)).unwrap();
        assert_eq!(
            value,
            serde_json::json!({"memos": [{"edition": "2026-10-25", "harness": "claude",
        "model": "claude-opus-5-5", "passage": "The lead told it."}]})
        );
        assert!(record.predates());
    }

    #[test]
    fn the_label_names_its_kind_in_words() {
        let label: InterviewLabel = serde_json::from_value(serde_json::json!({"kind": "agent interview, in writing",
        "date": "2026-10-25", "asked_by": "reporter", "repository": "rad:z4De6Hp2tRvKbzFq85uyybQucNnii",
        "revision": "073780f66789a044eb4235bcf7af883eb87e7c69", "harness": "codex", "model": "gpt-6-astra", "questions": 5})).unwrap();
        assert_eq!(label.asked_by, Role::Reporter);
    }

    #[test]
    fn the_schema_files_state_four_records() {
        let files = schema_files();
        assert_eq!(
            files.keys().collect::<Vec<_>>(),
            [
                "schemas/interview.schema.json",
                "schemas/marks.schema.json",
                "schemas/notebook.schema.json",
                "schemas/source.schema.json"
            ]
        );
        for bytes in files.values() {
            let _: serde_json::Value = serde_json::from_slice(bytes).unwrap();
        }
        // The marks schema states the file the record holds, and refuses a
        // field it does not name, as the works' reading of the file does.
        let marks: serde_json::Value =
            serde_json::from_slice(&files["schemas/marks.schema.json"]).unwrap();
        assert_eq!(marks["additionalProperties"], false, "{marks}");
        let link = &marks["properties"]["links"]["items"];
        assert_eq!(link["additionalProperties"], false, "{marks}");
        assert_eq!(
            link["required"],
            serde_json::json!(["words", "address"]),
            "{marks}"
        );
        assert!(link["properties"]["occurrence"].is_object(), "{marks}");
        assert!(
            serde_json::from_value::<ArticleMarks>(serde_json::json!({"links": [], "extra": 1}))
                .is_err()
        );
        assert!(serde_json::from_value::<ArticleMarks>(serde_json::json!({"links": [{"words": "Radicle", "address": "https://radicle.example", "kind": "source"}]})).is_err());
    }

    #[test]
    fn source_records_export_pointers_and_only_captures_keep_copies() {
        use crate::handover::{Pointer, SourceDescriptor};
        let mut descriptor = SourceDescriptor {
            public_url: "https://x.invalid/a".into(),
            captured_at: "2026-10-25T00:00:00Z".into(),
            description: "The example config".into(),
            file: "working-copy".into(),
            revision: Some("earlier".into()),
            pointer: None,
        };
        for (pointer, token, kind, tail) in [
            (None, "copy held", "capture", vec!["file"]),
            (
                Some(Pointer::File {
                    repository: "rad:zabc".into(),
                    commit: "073780f66789a044eb4235bcf7af883eb87e7c69".into(),
                    path: "config/example.toml".into(),
                }),
                "commit 073780f",
                "file",
                vec!["repository", "commit", "path"],
            ),
            (
                Some(Pointer::Patch {
                    repository: "rad:zabc".into(),
                    patch: "073780f66789a044eb4235bcf7af883eb87e7c69".into(),
                    revision: "c602234d1dd7513c4b74e31050805f455c7166c1".into(),
                }),
                "revision c602234",
                "patch",
                vec!["repository", "patch", "revision"],
            ),
            (
                Some(Pointer::Issue {
                    repository: "rad:zabc".into(),
                    issue: "073780f66789a044eb4235bcf7af883eb87e7c69".into(),
                    operation: "58d98cc04f57b498877b3067f2298db0b2ae6771".into(),
                }),
                "operation 58d98cc",
                "issue",
                vec!["repository", "issue", "operation"],
            ),
        ] {
            descriptor.pointer = pointer;
            let bytes = json::to_bytes(&SourceRecord::of(&descriptor, "copy-hash"));
            let value: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
            assert_eq!(value["kind"], kind);
            let keys: Vec<_> = value
                .as_object()
                .unwrap()
                .keys()
                .map(String::as_str)
                .collect();
            let expected: Vec<_> = ["kind", "public_url", "captured_at", "description"]
                .into_iter()
                .chain(tail)
                .collect();
            assert_eq!(keys, expected);
            let source = read_source(&bytes, "source.json").unwrap();
            assert_eq!(source.token(), token);
            assert_eq!(
                source.copy(),
                if kind == "capture" {
                    Some("copy-hash")
                } else {
                    None
                }
            );
            assert_eq!(source.public_url(), "https://x.invalid/a");
            assert_eq!(source.captured_at(), "2026-10-25T00:00:00Z");
            assert_eq!(source.description(), "The example config");
        }
        for bytes in [b"[]".as_slice(), b"{}", br#"{"kind":"unknown"}"#, b"{"] {
            assert!(
                read_source(bytes, "source.json")
                    .unwrap_err()
                    .contains("source.json")
            );
        }
    }

    #[test]
    fn notebook_schemas_name_dates_roles_and_harnesses() {
        let files = schema_files();
        let notebook: serde_json::Value =
            serde_json::from_slice(&files["schemas/notebook.schema.json"]).unwrap();
        assert!(notebook["properties"]["craft"].is_object(), "{notebook}");
        assert!(
            !notebook["required"]
                .as_array()
                .is_some_and(|required| required.contains(&"craft".into())),
            "{notebook}"
        );
        let memo = &notebook["properties"]["memos"]["items"]["properties"];
        assert_eq!(memo["edition"]["type"], "string");
        assert_eq!(memo["edition"]["format"], "date");
        assert_eq!(
            memo["harness"]["enum"],
            serde_json::json!(["codex", "claude"])
        );
        let interview: serde_json::Value =
            serde_json::from_slice(&files["schemas/interview.schema.json"]).unwrap();
        assert_eq!(
            interview["properties"]["asked_by"]["enum"],
            serde_json::json!([
                "observer",
                "desk",
                "reporter",
                "writer",
                "standards",
                "readers-editor",
                "copy-desk"
            ])
        );
        assert!(
            serde_json::from_value::<NotebookRecord>(serde_json::json!({"extra":true})).is_err()
        );
        let record: NotebookRecord =
            serde_json::from_value(serde_json::json!({"works":"abc"})).unwrap();
        assert!(!record.predates());
        assert!(record.memos.is_empty());
    }
}

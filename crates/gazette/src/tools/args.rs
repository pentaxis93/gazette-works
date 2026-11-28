//! What a role gives each tool, and the conversion into what the runtime keeps.
//! Each argument type is declared beside the persisted type it becomes; the
//! runtime adds what it knows itself.

use crate::article::Article;
use crate::budget::Budget;
use crate::handover::{Makeup, Pointer, Returns, SourceDescriptor};
use crate::ids::Slug;
use crate::marks::Link;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// Retain a source the story rests on. Give the public address a reader can
/// open and say what the source is; the runtime keeps a working copy, records
/// a pointer when the source has a permanent home in a newsroom mirror, and
/// stamps the capture time.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RecordSource {
    /// The HTTPS address where a reader can see the source.
    pub public_url: String,
    /// The source as a reader would name it, such as the migration guide or
    /// the release record.
    pub description: String,
    /// The file you read: a path inside the output directory, or any other
    /// path you can read, which the runtime copies into sources/.
    pub file: String,
    /// The issue or patch this file shows, when it is that object's page or listing: its repository, its id and the revision or operation you read. The runtime records a pointer to it.
    #[serde(default)]
    pub object: Option<RecordedObject>,
}

/// The patch revision or issue operation the role read.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum RecordedObject {
    Patch {
        /// The Radicle repository containing the patch.
        repository: String,
        /// The patch's id.
        patch: String,
        /// The revision read, as a full operation id.
        revision: String,
    },
    Issue {
        /// The Radicle repository containing the issue.
        repository: String,
        /// The issue's id.
        issue: String,
        /// The last operation read, as a full operation id.
        operation: String,
    },
}

impl From<RecordedObject> for Pointer {
    fn from(object: RecordedObject) -> Self {
        match object {
            RecordedObject::Patch {
                repository,
                patch,
                revision,
            } => Self::Patch {
                repository,
                patch,
                revision,
            },
            RecordedObject::Issue {
                repository,
                issue,
                operation,
            } => Self::Issue {
                repository,
                issue,
                operation,
            },
        }
    }
}

impl RecordSource {
    /// The descriptor the runtime keeps, with the capture time it stamped and
    /// the retained copy it named.
    pub fn into_descriptor(
        self,
        captured_at: String,
        file: String,
        pointer: Option<Pointer>,
    ) -> SourceDescriptor {
        SourceDescriptor {
            public_url: self.public_url,
            captured_at,
            description: self.description,
            file,
            pointer,
            revision: None,
        }
    }
}

/// File the article of the story you were commissioned to write. The runtime
/// renders a preview and answers with its path, or with every problem found.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FileArticle {
    /// The article as the page prints it.
    pub article: Article,
}

/// File one of the day's briefs. The answer names the briefs still to file.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FileBrief {
    /// The brief's name on the day, from its commission.
    pub slug: Slug,
    /// The brief as the front page prints it.
    pub article: Article,
}

/// File your revision of a story or brief of the day, replacing the version
/// the writer filed.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ReviseArticle {
    /// The story's or brief's name on the day.
    pub slug: Slug,
    /// The revised article in full.
    pub article: Article,
}

/// The budget filing is the tool's argument type.
pub type FileBudget = Budget;

/// The makeup has no field the runtime supplies, so the persisted type is the
/// argument type.
pub type MakeUp = Makeup;

/// The returns have no field the runtime supplies, so the persisted type is
/// the argument type.
pub type ReturnWork = Returns;

/// File one article's links. Name the article by the key at the head of its
/// page and give every link it carries; filing the same article again
/// replaces its earlier filing. File an article with nothing to link with no
/// links: that says it was read and nothing in it linked. The answer names
/// each link as a reader would and the articles still to file, or every
/// problem with the filing, which saves nothing.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FileMarks {
    /// The article's key, exactly as its page prints it at its head.
    pub article: String,
    /// The article's links, each address at most once.
    pub links: Vec<Link>,
}

/// A type's JSON Schema as a value, without the `$schema` line and with every
/// nested type written out in place, so a harness that reads no references
/// still sees the whole shape.
pub fn schema_for<T: JsonSchema>() -> serde_json::Value {
    let generator = schemars::generate::SchemaSettings::draft2020_12()
        .with(|settings| settings.inline_subschemas = true)
        .into_generator();
    let mut schema =
        serde_json::to_value(generator.into_root_schema_for::<T>()).expect("a schema serializes");
    if let Some(object) = schema.as_object_mut() {
        object.shift_remove("$schema");
    }
    schema
}

/// The names of a schema's top-level properties.
pub fn property_names(schema: &serde_json::Value) -> BTreeSet<String> {
    schema["properties"]
        .as_object()
        .map(|properties| properties.keys().cloned().collect())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(items: &[&str]) -> BTreeSet<String> {
        items.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn a_schema_lists_properties_in_declaration_order() {
        let schema = schema_for::<RecordSource>();
        let keys: Vec<&String> = schema["properties"].as_object().unwrap().keys().collect();
        assert_eq!(keys, ["public_url", "description", "file", "object"]);
    }

    #[test]
    fn every_persisted_field_is_an_argument_or_runtime_supplied() {
        let persisted = property_names(&schema_for::<SourceDescriptor>());
        let mut arguments = property_names(&schema_for::<RecordSource>());
        arguments.remove("object");
        arguments.insert("captured_at".into());
        arguments.insert("revision".into());
        arguments.insert("pointer".into());
        assert_eq!(persisted, arguments);
        assert_eq!(
            property_names(&schema_for::<FileArticle>()),
            names(&["article"])
        );
        assert_eq!(
            property_names(&schema_for::<FileBrief>()),
            names(&["slug", "article"])
        );
        assert_eq!(
            property_names(&schema_for::<Makeup>()),
            names(&["lead", "long_view", "stories", "briefs", "held", "folded"])
        );
        let _: fn(Article) -> FileArticle = |article| FileArticle { article };
    }

    #[test]
    fn argument_schemas_refuse_unknown_fields_and_document_every_field() {
        for schema in [
            schema_for::<RecordSource>(),
            schema_for::<FileArticle>(),
            schema_for::<FileBrief>(),
            schema_for::<ReviseArticle>(),
            schema_for::<Makeup>(),
            schema_for::<Returns>(),
            schema_for::<Budget>(),
            schema_for::<FileMarks>(),
        ] {
            assert_eq!(
                schema["additionalProperties"],
                serde_json::json!(false),
                "{schema}"
            );
            assert!(
                schema["description"]
                    .as_str()
                    .is_some_and(|d| !d.trim().is_empty()),
                "{schema}"
            );
            for (name, property) in schema["properties"].as_object().unwrap() {
                assert!(
                    property["description"]
                        .as_str()
                        .is_some_and(|d| !d.trim().is_empty()),
                    "{name} has no description in {schema}"
                );
            }
            assert!(schema.get("$schema").is_none());
        }
        let slug = schema_for::<Slug>();
        assert_eq!(slug["type"], "string");
        assert_eq!(slug["pattern"], "^[a-z0-9][a-z0-9-]{0,63}$");
    }

    #[test]
    fn schemas_are_inlined_so_a_harness_needs_no_references() {
        for schema in [
            schema_for::<FileArticle>(),
            schema_for::<FileBrief>(),
            schema_for::<ReviseArticle>(),
            schema_for::<Makeup>(),
            schema_for::<Returns>(),
            schema_for::<Budget>(),
            schema_for::<FileMarks>(),
        ] {
            let text = schema.to_string();
            assert!(!text.contains("\"$ref\""), "{text}");
            assert!(!text.contains("\"$defs\""), "{text}");
        }
        let article = schema_for::<FileArticle>();
        assert_eq!(article["properties"]["article"]["type"], "object");
        assert!(
            article["properties"]["article"]["properties"]["body"]["items"]["oneOf"].is_array(),
            "{article}"
        );
    }

    #[test]
    fn a_source_call_accepts_a_tagged_patch_or_issue_and_defaults_to_a_capture() {
        for (kind, object_id, last_operation) in [
            ("patch", "patch", "revision"),
            ("issue", "issue", "operation"),
        ] {
            let value = serde_json::json!({
                "public_url": "https://example.org/a",
                "description": "A record",
                "file": "source.json",
                "object": {"kind": kind, "repository": "rad:zMirror", object_id: "a".repeat(40), last_operation: "b".repeat(40)}
            });
            let args: RecordSource = serde_json::from_value(value.clone()).unwrap();
            assert_eq!(serde_json::to_value(&args).unwrap(), value);
            let pointer = Pointer::from(args.object.unwrap());
            match (kind, pointer) {
                (
                    "patch",
                    Pointer::Patch {
                        repository,
                        patch,
                        revision,
                    },
                ) => {
                    assert_eq!(repository, "rad:zMirror");
                    assert_eq!(patch, "a".repeat(40));
                    assert_eq!(revision, "b".repeat(40));
                }
                (
                    "issue",
                    Pointer::Issue {
                        repository,
                        issue,
                        operation,
                    },
                ) => {
                    assert_eq!(repository, "rad:zMirror");
                    assert_eq!(issue, "a".repeat(40));
                    assert_eq!(operation, "b".repeat(40));
                }
                _ => panic!("the pointer must keep the named object's kind"),
            }
        }
        let args: RecordSource = serde_json::from_value(serde_json::json!({
            "public_url": "https://example.org/a", "description": "A record", "file": "source.json"
        }))
        .unwrap();
        assert_eq!(args.object, None);
    }

    #[test]
    fn a_recorded_source_becomes_a_descriptor_with_the_runtime_fields() {
        let args = RecordSource {
            public_url: "https://example.org/a".into(),
            description: "A record".into(),
            file: "/tmp/a".into(),
            object: None,
        };
        let pointer = Pointer::File {
            repository: "rad:zMirror".into(),
            commit: "a".repeat(40),
            path: "README.md".into(),
        };
        let descriptor = args.into_descriptor(
            "2026-10-16T00:00:00Z".into(),
            "sources/a".into(),
            Some(pointer.clone()),
        );
        assert_eq!(descriptor.captured_at, "2026-10-16T00:00:00Z");
        assert_eq!(descriptor.file, "sources/a");
        assert_eq!(descriptor.public_url, "https://example.org/a");
        assert_eq!(descriptor.description, "A record");
        assert_eq!(descriptor.revision, None);
        assert_eq!(descriptor.pointer, Some(pointer));
    }
}

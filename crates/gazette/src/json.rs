//! Gazette's one stored JSON form and its content hash.

use serde::Serialize;
use serde::de::DeserializeOwned;
use sha2::{Digest, Sha256};

/// Pretty-printed with two-space indentation and a trailing newline. Struct
/// fields keep their declaration order and typed maps are `BTreeMap`s with
/// sorted keys. A `serde_json::Value` keeps the order its keys were inserted in,
/// which the tools' schemas need; so whatever is named by the hash of these
/// bytes is a struct, whose order no caller can change.
pub fn to_bytes<T: Serialize + ?Sized>(value: &T) -> Vec<u8> {
    let mut bytes = Vec::new();
    let formatter = serde_json::ser::PrettyFormatter::with_indent(b"  ");
    let mut serializer = serde_json::Serializer::with_formatter(&mut bytes, formatter);
    value
        .serialize(&mut serializer)
        .expect("Gazette's stored types serialize to JSON");
    bytes.push(b'\n');
    bytes
}

/// SHA-256 of `bytes` as lowercase hex.
pub fn sha256_hex(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

/// Parses JSON, naming `what` in the problem it reports.
pub fn parse<T: DeserializeOwned>(bytes: &[u8], what: &str) -> std::result::Result<T, String> {
    serde_json::from_slice(bytes).map_err(|error| format!("{what} is not valid: {error}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::Serialize;
    use std::collections::BTreeMap;

    #[derive(Serialize)]
    struct Sample {
        zebra: u8,
        apple: BTreeMap<String, &'static str>,
    }

    #[test]
    fn stored_json_is_pretty_ordered_and_ends_with_a_newline() {
        let apple = BTreeMap::from([("b".to_string(), "é"), ("a".to_string(), "x")]);
        let text = String::from_utf8(to_bytes(&Sample { zebra: 1, apple })).unwrap();
        assert_eq!(
            text,
            "{\n  \"zebra\": 1,\n  \"apple\": {\n    \"a\": \"x\",\n    \"b\": \"é\"\n  }\n}\n"
        );
    }

    #[test]
    fn sha256_names_bytes_in_lower_hex() {
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn parse_names_what_did_not_parse() {
        let problem = parse::<BTreeMap<String, u8>>(b"[", "decision.json").unwrap_err();
        assert!(
            problem.starts_with("decision.json is not valid"),
            "{problem}"
        );
    }
}

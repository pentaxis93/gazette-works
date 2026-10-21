//! The fake seed: canned Radicle HTTP API responses and bare repositories
//! served over Git's static ("dumb") HTTP protocol.

use crate::http::{Request, Response, Server};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex};

pub const RID: &str = "rad:z3gqcJUoA1n9HaHKufZs5FCSGazv5";
pub const NODE_ID: &str = "z6MkusZXALaFL46hkVKbJEXNV3VHz3yd2qNBdD6t6rt8RHo2";
pub const DELEGATE: &str = "did:key:z6MkFixtureDelegateIdentity";

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct SeedState {
    pub node_id: String,
    pub inventory: Value,
    pub policies: Value,
    /// Listing pages; a page past the end is empty.
    pub listing: Vec<Value>,
    /// Activity pages keyed `<rid>/<issues|patches>`.
    pub activity: BTreeMap<String, Vec<Value>>,
    /// Paths answered with HTTP 503.
    #[serde(skip)]
    pub failing: Vec<String>,
    /// Answers every listing page with 100 entries.
    #[serde(skip)]
    pub endless_listing: bool,
}

pub struct Seed {
    server: Server,
    state: Arc<Mutex<SeedState>>,
    git: PathBuf,
}

impl Seed {
    pub fn start(git: PathBuf) -> Self {
        fs::create_dir_all(&git).expect("the seed's git root is created");
        let state = Arc::new(Mutex::new(SeedState {
            node_id: NODE_ID.to_string(),
            inventory: json!([]),
            policies: json!([]),
            listing: vec![json!([])],
            activity: BTreeMap::new(),
            failing: Vec::new(),
            endless_listing: false,
        }));
        let (shared, root) = (Arc::clone(&state), git.clone());
        let server = Server::start(
            None,
            Arc::new(move |request: &Request| {
                answer(&shared.lock().expect("seed state"), &root, request)
            }),
        );
        Self { server, state, git }
    }

    pub fn url(&self) -> String {
        format!("http://127.0.0.1:{}", self.server.port())
    }

    pub fn update(&self, change: impl FnOnce(&mut SeedState)) {
        change(&mut self.state.lock().expect("seed state"));
    }

    /// Creates a repository with one commit, lists it in the inventory, the
    /// policies and the listing, and returns its head commit.
    pub fn publish_repository(&self, rid: &str) -> String {
        let work = self.git.join(".work").join(rid);
        fs::create_dir_all(&work).expect("a working clone");
        git(&work, &["init", "-q", "-b", "main"]);
        fs::write(work.join("README.md"), "fixture\n").expect("a file");
        git(&work, &["add", "README.md"]);
        git(
            &work,
            &[
                "-c",
                "user.name=Fixture",
                "-c",
                "user.email=fixture@example.invalid",
                "commit",
                "-q",
                "-m",
                "Start the fixture",
            ],
        );
        let bare = self.git.join(format!("{rid}.git"));
        git(
            &self.git,
            &[
                "clone",
                "-q",
                "--bare",
                work.to_str().expect("UTF-8"),
                bare.to_str().expect("UTF-8"),
            ],
        );
        let head = refresh(&bare);
        self.update(|state| {
            state
                .inventory
                .as_array_mut()
                .expect("an array")
                .push(json!(rid));
            state
                .policies
                .as_array_mut()
                .expect("an array")
                .push(json!({"rid": rid, "policy": {"policy": "allow", "scope": "all"}}));
            state.listing[0]
                .as_array_mut()
                .expect("an array")
                .push(listing(rid, &head));
        });
        head
    }

    /// Creates a tag at the published main head and refreshes HTTP metadata.
    pub fn tag(&self, rid: &str, name: &str) {
        let bare = self.git.join(format!("{rid}.git"));
        git(&bare, &["tag", name, "main"]);
        refresh(&bare);
    }

    /// Adds a commit to the repository and returns the new head.
    pub fn commit(&self, rid: &str) -> String {
        let work = self.git.join(".work").join(rid);
        let readme = work.join("README.md");
        let text = fs::read_to_string(&readme).expect("the fixture file") + "more\n";
        fs::write(&readme, text).expect("a change");
        git(
            &work,
            &[
                "-c",
                "user.name=Fixture",
                "-c",
                "user.email=fixture@example.invalid",
                "commit",
                "-q",
                "-am",
                "Continue the fixture",
            ],
        );
        let bare = self.git.join(format!("{rid}.git"));
        git(
            &work,
            &["push", "-q", bare.to_str().expect("UTF-8"), "main"],
        );
        let head = refresh(&bare);
        self.update(|state| {
            for entry in state.listing[0].as_array_mut().expect("an array") {
                if entry["rid"] == rid {
                    *entry = listing(rid, &head);
                }
            }
        });
        head
    }
}

pub fn listing(rid: &str, head: &str) -> Value {
    json!({
        "rid": rid,
        "seeding": 3,
        "visibility": {"type": "public"},
        "delegates": [{"id": DELEGATE, "alias": "fixture"}],
        "payloads": {"xyz.radicle.project": {"data": {"name": "fixture", "defaultBranch": "main"}}},
        "refs": {"refs": {"refs/heads/main": head}}
    })
}

fn answer(state: &SeedState, git: &Path, request: &Request) -> Response {
    let path = request.path.as_str();
    if state.failing.iter().any(|failing| failing == path) {
        return Response {
            status: 503,
            ..Response::ok(b"upstream unavailable".to_vec())
        };
    }
    let page = request
        .query
        .split('&')
        .find_map(|pair| pair.strip_prefix("page="))
        .and_then(|value| value.parse::<usize>().ok())
        .unwrap_or(0);
    if path == "/api/v1/node" {
        return Response::json(&json!({"id": state.node_id}));
    }
    if path == format!("/api/v1/nodes/{}/inventory", state.node_id) {
        return Response::json(&state.inventory);
    }
    if path == "/api/v1/node/policies/repos" {
        return Response::json(&state.policies);
    }
    if path == "/api/v1/repos" {
        if state.endless_listing {
            return Response::json(&Value::Array(vec![
                json!({"rid": "rad:not-a-repository"});
                100
            ]));
        }
        let mut listing = state.listing.get(page).cloned().unwrap_or(json!([]));
        for item in listing.as_array_mut().into_iter().flatten() {
            let Some(rid) = item.get("rid").and_then(Value::as_str).map(String::from) else {
                continue;
            };
            for kind in ["issues", "patches"] {
                let pointer = format!("/payloads/xyz.radicle.project/meta/{kind}");
                let counted = [item.get(kind), item.pointer(&pointer)]
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_object)
                    .any(|counts| {
                        !counts.is_empty() && counts.values().all(|count| count.as_u64().is_some())
                    });
                if !counted {
                    let count: usize = state
                        .activity
                        .get(&format!("{rid}/{kind}"))
                        .into_iter()
                        .flatten()
                        .filter_map(Value::as_array)
                        .map(Vec::len)
                        .sum();
                    item["payloads"]["xyz.radicle.project"]["meta"][kind] = json!({"open": count});
                }
            }
        }
        return Response::json(&listing);
    }
    if let Some(rest) = path.strip_prefix("/api/v1/repos/") {
        let items = state
            .activity
            .get(rest)
            .and_then(|pages| pages.get(page))
            .cloned()
            .unwrap_or(json!([]));
        return Response::json(&items);
    }
    let file = git.join(path.trim_start_matches('/'));
    match fs::read(&file) {
        Ok(bytes) if file.is_file() => Response::ok(bytes),
        _ => Response::status(404),
    }
}

fn git(dir: &Path, args: &[&str]) -> String {
    let output = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .output()
        .expect("git runs");
    assert!(
        output.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8_lossy(&output.stdout).trim().to_string()
}

fn refresh(bare: &Path) -> String {
    git(bare, &["update-server-info"]);
    git(bare, &["rev-parse", "main"])
}

//! The public site: serves the fake host's `current` release over HTTPS, with
//! faults that serve different bytes, nothing, or an error.

use crate::http::{Request, Response, Server};
use crate::tls::Authority;
use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

pub enum Fault {
    Bytes(Vec<u8>),
    Missing,
    Failure,
}

pub struct Target {
    server: Server,
    faults: Arc<Mutex<BTreeMap<String, Fault>>>,
    /// The release root the fake `ssh` writes and this site serves.
    pub root: PathBuf,
}

impl Target {
    pub fn start(root: PathBuf, authority: &Authority) -> Self {
        fs::create_dir_all(&root).expect("the release root is created");
        let faults: Arc<Mutex<BTreeMap<String, Fault>>> = Arc::new(Mutex::new(BTreeMap::new()));
        let (served, shared) = (root.clone(), Arc::clone(&faults));
        let server = Server::start(
            Some(Arc::clone(&authority.config)),
            Arc::new(move |request: &Request| {
                let path = request.path.trim_start_matches('/');
                match shared.lock().expect("faults").get(path) {
                    Some(Fault::Bytes(bytes)) => return Response::ok(bytes.clone()),
                    Some(Fault::Missing) => return Response::status(404),
                    Some(Fault::Failure) => return Response::status(500),
                    None => {}
                }
                match fs::read(served.join("current").join(path)) {
                    Ok(bytes) => Response::ok(bytes),
                    Err(_) => Response::status(404),
                }
            }),
        );
        Self {
            server,
            faults,
            root,
        }
    }

    pub fn url(&self) -> String {
        format!("https://localhost:{}", self.server.port())
    }

    pub fn fault(&self, path: &str, fault: Fault) {
        self.faults
            .lock()
            .expect("faults")
            .insert(path.to_string(), fault);
    }

    pub fn clear(&self) {
        self.faults.lock().expect("faults").clear();
    }
}

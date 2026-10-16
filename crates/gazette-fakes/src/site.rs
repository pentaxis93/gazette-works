//! The source site's published statistics and public pages, served over
//! HTTP: the statistics as JSON, every page as HTML.

use crate::http::{Response, Server};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

pub struct Site {
    server: Server,
    statistics: Arc<Mutex<Value>>,
    pages: Arc<Mutex<BTreeMap<String, String>>>,
}

impl Site {
    pub fn start() -> Self {
        let statistics = Arc::new(Mutex::new(
            json!({"version":1,"generatedAt":"2026-10-14T23:56:54Z","stats":{"identities":3,"repositories":3,"issues":25,"commits":2764,"patches":54,"releases":0}}),
        ));
        let pages = Arc::new(Mutex::new(BTreeMap::from([(
            "/".into(),
            "<html>Project</html>".into(),
        )])));
        let (stats, html) = (Arc::clone(&statistics), Arc::clone(&pages));
        let server = Server::start(
            None,
            Arc::new(move |request| {
                if request.path == "/stats.json" {
                    Response::json(&stats.lock().expect("site statistics"))
                } else {
                    html.lock()
                        .expect("site pages")
                        .get(&request.path)
                        .map_or_else(
                            || Response::status(404),
                            |body: &String| Response::html(body.as_bytes()),
                        )
                }
            }),
        );
        Self {
            server,
            statistics,
            pages,
        }
    }

    pub fn url(&self) -> String {
        format!("http://127.0.0.1:{}", self.server.port())
    }

    pub fn set_statistics(&self, value: Value) {
        *self.statistics.lock().expect("site statistics") = value;
    }

    pub fn set_page(&self, path: &str, html: &str) {
        self.pages
            .lock()
            .expect("site pages")
            .insert(path.into(), html.into());
    }
}

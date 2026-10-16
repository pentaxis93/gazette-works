//! Serves a prepared seed and site until the process is stopped.

use gazette_fakes::http::{Response, Server};
use gazette_fakes::seed::{Seed, SeedState};
use std::fs;
use std::io::{self, Write};
use std::path::{Component, Path};
use std::sync::Arc;

pub fn main(args: &[String]) -> i32 {
    let [command, option, root] = args else {
        eprintln!("usage: gazette-fakes serve --root DIR");
        return 2;
    };
    if command != "serve" || option != "--root" {
        eprintln!("usage: gazette-fakes serve --root DIR");
        return 2;
    }
    if let Err(error) = run(Path::new(root)) {
        eprintln!("gazette-fakes: cannot serve {root}: {error}");
        return 2;
    }
    0
}

fn run(root: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let state: SeedState = serde_json::from_slice(&fs::read(root.join("seed.json"))?)?;
    let site_root = root.join("site").canonicalize()?;
    let seed = Seed::start(root.to_path_buf());
    seed.update(|current| *current = state);
    let site = Server::start(
        None,
        Arc::new(move |request| {
            let relative = Path::new(request.path.trim_start_matches('/'));
            if relative
                .components()
                .any(|part| !matches!(part, Component::Normal(_)))
            {
                return Response::status(404);
            }
            let mut file = site_root.join(relative);
            if file.is_dir() {
                file.push("index.html");
            }
            match file.canonicalize() {
                Ok(file) if file.starts_with(&site_root) && file.is_file() => {
                    let content_type = match file.extension().and_then(|e| e.to_str()) {
                        Some("html") => "text/html; charset=utf-8",
                        Some("json") => "application/json",
                        Some("xml") => "application/xml",
                        _ => "application/octet-stream",
                    };
                    fs::read(file).map_or_else(
                        |_| Response::status(404),
                        |bytes| Response::typed(content_type, bytes),
                    )
                }
                _ => Response::status(404),
            }
        }),
    );
    {
        let mut stdout = io::stdout().lock();
        writeln!(stdout, "seed={}", seed.url())?;
        writeln!(stdout, "site=http://127.0.0.1:{}", site.port())?;
        stdout.flush()?;
    }
    loop {
        std::thread::park();
    }
}

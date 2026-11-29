//! A minimal HTTP/1.1 server for tests: one request per connection, its
//! method given to the handler, and a HEAD answered without a body.

use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::Arc;
use std::thread;

pub struct Request {
    /// `GET`, `HEAD` or whatever the client sent.
    pub method: String,
    pub path: String,
    pub query: String,
}

pub struct Response {
    pub status: u16,
    /// The `Content-Type` header, when the response names one.
    pub content_type: Option<&'static str>,
    /// The `Location` header of a redirect.
    pub location: Option<String>,
    pub body: Vec<u8>,
}

impl Response {
    pub fn ok(body: impl Into<Vec<u8>>) -> Self {
        Self {
            status: 200,
            content_type: None,
            location: None,
            body: body.into(),
        }
    }

    /// A 302 to `location`.
    pub fn redirect(location: impl Into<String>) -> Self {
        Self {
            location: Some(location.into()),
            ..Self::status(302)
        }
    }

    pub fn typed(content_type: &'static str, body: impl Into<Vec<u8>>) -> Self {
        Self {
            content_type: Some(content_type),
            ..Self::ok(body)
        }
    }

    pub fn html(body: impl Into<Vec<u8>>) -> Self {
        Self::typed("text/html; charset=utf-8", body)
    }

    pub fn json(value: &serde_json::Value) -> Self {
        Self::typed("application/json", value.to_string())
    }

    pub fn status(status: u16) -> Self {
        Self {
            status,
            content_type: None,
            location: None,
            body: Vec::new(),
        }
    }
}

pub type Handler = Arc<dyn Fn(&Request) -> Response + Send + Sync>;

/// A server on 127.0.0.1 that runs until the test process exits.
pub struct Server {
    port: u16,
}

impl Server {
    pub fn start(tls: Option<Arc<rustls::ServerConfig>>, handler: Handler) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").expect("a test port is free");
        let port = listener
            .local_addr()
            .expect("the listener has an address")
            .port();
        thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let (tls, handler) = (tls.clone(), Arc::clone(&handler));
                thread::spawn(move || {
                    let _ = serve(stream, tls, &handler);
                });
            }
        });
        Self { port }
    }

    pub fn port(&self) -> u16 {
        self.port
    }
}

fn serve(
    stream: TcpStream,
    tls: Option<Arc<rustls::ServerConfig>>,
    handler: &Handler,
) -> io::Result<()> {
    match tls {
        None => exchange(stream, handler),
        Some(config) => {
            let connection = rustls::ServerConnection::new(config).map_err(io::Error::other)?;
            let mut stream = rustls::StreamOwned::new(connection, stream);
            exchange(&mut stream, handler)?;
            stream.conn.send_close_notify();
            stream.flush()
        }
    }
}

fn exchange<S: Read + Write>(mut stream: S, handler: &Handler) -> io::Result<()> {
    let mut reader = BufReader::new(&mut stream);
    let mut line = String::new();
    reader.read_line(&mut line)?;
    loop {
        let mut header = String::new();
        if reader.read_line(&mut header)? == 0 || header.trim().is_empty() {
            break;
        }
    }
    drop(reader);
    let mut words = line.split_whitespace();
    let method = words.next().unwrap_or("GET").to_string();
    let target = words.next().unwrap_or("/");
    let (path, query) = target.split_once('?').unwrap_or((target, ""));
    let response = handler(&Request {
        method: method.clone(),
        path: path.to_string(),
        query: query.to_string(),
    });
    let reason = match response.status {
        200 => "OK",
        302 => "Found",
        403 => "Forbidden",
        404 => "Not Found",
        405 => "Method Not Allowed",
        410 => "Gone",
        500 => "Internal Server Error",
        503 => "Service Unavailable",
        _ => "Status",
    };
    let content_type = response
        .content_type
        .map(|value| format!("Content-Type: {value}\r\n"))
        .unwrap_or_default();
    let location = response
        .location
        .as_ref()
        .map(|value| format!("Location: {value}\r\n"))
        .unwrap_or_default();
    write!(
        stream,
        "HTTP/1.1 {} {reason}\r\n{content_type}{location}Content-Length: {}\r\nConnection: close\r\n\r\n",
        response.status,
        response.body.len()
    )?;
    if method != "HEAD" {
        stream.write_all(&response.body)?;
    }
    stream.flush()
}

// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A very small web server on 127.0.0.1 that remembers every request.

use std::collections::BTreeSet;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::Duration;

#[derive(Clone, Debug, Default)]
pub struct Request {
    pub method: String,
    pub path: String,
    pub headers: Vec<(String, String)>,
    pub body: String,
}

impl Request {
    pub fn header(&self, name: &str) -> Option<&str> {
        let found = self.headers.iter().find(|(n, _)| n.eq_ignore_ascii_case(name));
        found.map(|(_, value)| value.as_str())
    }
}

#[derive(Clone, Debug)]
pub struct Response {
    status: u16,
    headers: Vec<(String, String)>,
    body: String,
    delay: Duration,
    rest: (Duration, String),
}

impl Response {
    pub fn html(body: impl Into<String>) -> Self {
        Self {
            status: 200,
            headers: vec![("Content-Type".into(), "text/html; charset=utf-8".into())],
            body: body.into(),
            delay: Duration::ZERO,
            rest: Default::default(),
        }
    }

    pub fn redirect(to: &str) -> Self {
        let mut response = Self::html("").with_header("Location", to);
        response.status = 302;
        response
    }

    pub fn not_found() -> Self {
        let mut response = Self::html("not found");
        response.status = 404;
        response
    }

    pub fn with_header(mut self, name: &str, value: &str) -> Self {
        self.headers.retain(|(n, _)| !n.eq_ignore_ascii_case(name));
        self.headers.push((name.into(), value.into()));
        self
    }

    pub fn after(mut self, delay: Duration) -> Self {
        self.delay = delay;
        self
    }

    /// The document is not complete until this has arrived as well.
    pub fn with_rest(mut self, delay: Duration, text: &str) -> Self {
        self.rest = (delay, text.into());
        self
    }
}

type Handler = dyn Fn(&Request) -> Response + Send + Sync;

pub struct Server {
    port: u16,
    log: Arc<Mutex<Vec<Request>>>,
}

impl Server {
    /// The server runs until the test program ends.
    pub fn start(handler: impl Fn(&Request) -> Response + Send + Sync + 'static) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").expect("a free local port");
        let port = listener.local_addr().expect("a local address").port();
        let log = Arc::new(Mutex::new(Vec::new()));
        let handler: Arc<Handler> = Arc::new(handler);
        let shared = log.clone();
        thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let (handler, log) = (handler.clone(), shared.clone());
                thread::spawn(move || {
                    // A browser may drop a connection at any time. That is not a test failure.
                    let _ = serve(stream, &*handler, &log);
                });
            }
        });
        Self { port, log }
    }

    pub fn url(&self, path: &str) -> String {
        format!("http://127.0.0.1:{}{path}", self.port)
    }

    /// The same server under another name, which makes it another site.
    pub fn other_site_url(&self, path: &str) -> String {
        format!("http://localhost:{}{path}", self.port)
    }

    pub fn host(&self) -> String {
        format!("127.0.0.1:{}", self.port)
    }

    /// Every `host:port` that a browser wanted to reach through this server as a proxy.
    pub fn proxied_hosts(&self) -> BTreeSet<String> {
        let log = self.log.lock().unwrap_or_else(PoisonError::into_inner);
        log.iter().filter(|r| r.method == "CONNECT").map(|r| r.path.clone()).collect()
    }

    /// Requests for one path, without the query.
    pub fn requests(&self, path: &str) -> Vec<Request> {
        let log = self.log.lock().unwrap_or_else(PoisonError::into_inner);
        let same = |r: &&Request| r.path.split('?').next() == Some(path);
        log.iter().filter(same).cloned().collect()
    }
}

fn serve(stream: TcpStream, handler: &Handler, log: &Mutex<Vec<Request>>) -> std::io::Result<()> {
    stream.set_read_timeout(Some(Duration::from_secs(10)))?;
    serve_from(BufReader::new(stream.try_clone()?), stream, handler, log)
}

fn serve_from(
    mut reader: BufReader<TcpStream>,
    stream: TcpStream,
    handler: &Handler,
    log: &Mutex<Vec<Request>>,
) -> std::io::Result<()> {
    let mut line = String::new();
    reader.read_line(&mut line)?;
    let mut words = line.split_whitespace().map(str::to_owned);
    let (Some(method), Some(path)) = (words.next(), words.next()) else {
        return Ok(());
    };
    let mut request = Request { method, path, ..Request::default() };
    loop {
        let mut line = String::new();
        reader.read_line(&mut line)?;
        let Some((name, value)) = line.trim_end().split_once(':') else {
            break;
        };
        request.headers.push((name.to_owned(), value.trim().to_owned()));
    }
    if request.method == "CONNECT" {
        log.lock().unwrap_or_else(PoisonError::into_inner).push(request);
        // Used as a proxy. We are also the server at the other end, whatever its name is.
        stream.try_clone()?.write_all(b"HTTP/1.1 200 x\r\n\r\n")?;
        return serve_from(reader, stream, handler, log);
    }
    let length = request.header("Content-Length").and_then(|v| v.parse().ok()).unwrap_or(0);
    let mut body = vec![0; length];
    reader.read_exact(&mut body)?;
    request.body = String::from_utf8_lossy(&body).into_owned();

    let response = handler(&request);
    log.lock().unwrap_or_else(PoisonError::into_inner).push(request);
    thread::sleep(response.delay);
    send(stream, &response)
}

fn send(mut stream: TcpStream, response: &Response) -> std::io::Result<()> {
    let mut head = format!(
        "HTTP/1.1 {} x\r\nContent-Length: {}\r\nConnection: close\r\n",
        response.status,
        response.body.len() + response.rest.1.len()
    );
    for (name, value) in &response.headers {
        head += &format!("{name}: {value}\r\n");
    }
    stream.write_all(format!("{head}\r\n{}", response.body).as_bytes())?;
    thread::sleep(response.rest.0);
    stream.write_all(response.rest.1.as_bytes())
}

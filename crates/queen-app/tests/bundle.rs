// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Tests of the finished release app, as a user or the benchmark harness starts
//! it. They use their own bundle identifier, so they never touch the data of the
//! real app, and they remove everything that they made.
//!
//! `./check` runs them. They build and open the app, so a plain `cargo test`
//! leaves them out.

use std::fs;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::thread::sleep;
use std::time::{Duration, Instant, SystemTime};

use queen_testkit::{Request, Response, Server};

/// Stands for private data. If it is found on disk, something was kept.
const MARK: &str = "queenmark7f3a91";

struct App {
    exe: PathBuf,
    id: String,
    started: SystemTime,
}

impl App {
    fn build() -> Self {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let root = root.canonicalize().expect("the folder of the source code");
        let id = format!("local.queen.browser.test{}", std::process::id());
        let out = root.join("target/test-bundle");
        let output = Command::new(root.join("scripts/bundle.sh"))
            .args(["--id", &id, "--out"])
            .arg(&out)
            .output()
            .expect("run bundle.sh");
        assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
        let text = String::from_utf8_lossy(&output.stdout);
        let app = text.lines().last().expect("the path of the app");
        let exe = Path::new(app).join("Contents/MacOS/queen-browser");
        Self { exe, id, started: SystemTime::now() }
    }

    /// Starts the app and waits until its window is ready.
    fn open(&self, args: &[&str]) -> Running {
        let mut child = Command::new(&self.exe)
            .arg("--report-ready")
            .args(args)
            .stdout(Stdio::piped())
            .spawn()
            .expect("start the app");
        let mut line = String::new();
        let output = child.stdout.take().expect("output");
        BufReader::new(output).read_line(&mut line).expect("read output");
        assert_eq!(line, "{\"event\":\"window-ready\"}\n");
        Running(child)
    }

    /// Everything that macOS or WebKit could keep for this app.
    fn folders(&self) -> Vec<PathBuf> {
        let library = std::env::home_dir().expect("home").join("Library");
        let id = &self.id;
        [
            format!("Application Support/{id}"),
            format!("Caches/{id}"),
            format!("Containers/{id}"),
            format!("Cookies/{id}.binarycookies"),
            format!("HTTPStorages/{id}"),
            format!("HTTPStorages/{id}.binarycookies"),
            format!("Preferences/{id}.plist"),
            format!("Saved Application State/{id}.savedState"),
            format!("WebKit/{id}"),
        ]
        .iter()
        .map(|path| library.join(path))
        .collect()
    }

    /// Files with the mark in them: in the app's own folders, and in temporary
    /// and cache folders if they changed since the test started.
    fn files_with_mark(&self) -> Vec<PathBuf> {
        let mut found = Vec::new();
        for folder in self.folders() {
            search(&folder, SystemTime::UNIX_EPOCH, &mut found);
        }
        let temporary = std::env::temp_dir();
        search(&temporary, self.started, &mut found);
        // The per-user cache folder is next to the temporary folder.
        if let Some(parent) = temporary.parent() {
            search(&parent.join("C"), self.started, &mut found);
        }
        found
    }
}

impl Drop for App {
    fn drop(&mut self) {
        assert!(self.id.starts_with("local.queen.browser.test"));
        for path in self.folders() {
            // Most of these do not exist.
            let _ = if path.is_dir() { fs::remove_dir_all(&path) } else { fs::remove_file(&path) };
        }
    }
}

struct Running(Child);

impl Running {
    /// Asks the app to end, like the benchmark harness does.
    fn quit(mut self) {
        let id = self.0.id().to_string();
        let asked = Command::new("/bin/kill").args(["-TERM", &id]).status().expect("kill");
        assert!(asked.success());
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(5) {
            if let Some(status) = self.0.try_wait().expect("wait") {
                assert_eq!(status.code(), Some(0), "SIGTERM must end the app normally");
                return;
            }
            sleep(Duration::from_millis(20));
        }
        panic!("the app did not end within 5 seconds of SIGTERM");
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        // Only does something if a test failed half way.
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn search(path: &Path, since: SystemTime, found: &mut Vec<PathBuf>) {
    let Ok(info) = fs::symlink_metadata(path) else { return };
    if info.is_dir() {
        let entries = fs::read_dir(path).into_iter().flatten().flatten();
        entries.for_each(|entry| search(&entry.path(), since, found));
    } else if info.is_file() && info.modified().is_ok_and(|time| time >= since) {
        let wide: Vec<u8> = MARK.encode_utf16().flat_map(u16::to_le_bytes).collect();
        let data = fs::read(path).unwrap_or_default();
        let has = |needle: &[u8]| data.windows(needle.len()).any(|window| window == needle);
        if has(MARK.as_bytes()) || has(&wide) {
            found.push(path.to_owned());
        }
    }
}

/// `/store` keeps the mark in every kind of storage and then asks for `/stored`.
/// `/read` reports what it finds to `/found`.
fn site(request: &Request) -> Response {
    match request.path.split('?').next().unwrap_or_default() {
        "/store" => Response::html(format!(
            "<title>store</title><script>(async () => {{
               localStorage.setItem('m', '{MARK}');
               const db = await new Promise((done) => {{
                 const open = indexedDB.open('m', 1);
                 open.onupgradeneeded = () => open.result.createObjectStore('m');
                 open.onsuccess = () => done(open.result);
               }});
               await new Promise((done) => {{
                 const write = db.transaction('m', 'readwrite');
                 write.objectStore('m').put('{MARK}', 1);
                 write.oncomplete = done;
               }});
               await (await caches.open('m')).put('/m', new Response('{MARK}'));
               await (await fetch('/cached')).text();
               await fetch('/stored');
             }})()</script>"
        ))
        .with_header("Set-Cookie", &format!("m={MARK}; Max-Age=9999")),
        "/tracked" => {
            Response::html("<img src='http://google-analytics.com/x' onerror=\"fetch('/end')\">")
        }
        "/cached" => Response::html(MARK).with_header("Cache-Control", "max-age=9999"),
        "/read" => Response::html(
            "<title>read</title><script>(async () => {
               const databases = (await indexedDB.databases()).length;
               const cached = !!(await caches.match('/m'));
               fetch('/found?' + [localStorage.getItem('m'), databases, cached].join());
             })()</script>",
        ),
        "/stored" | "/found" | "/end" => Response::html("ok"),
        _ => Response::not_found(),
    }
}

/// Waits for the next request for `path` after the first `before` ones.
#[track_caller]
fn wait_request(server: &Server, path: &str, before: usize) -> Request {
    let start = Instant::now();
    loop {
        if let Some(request) = server.requests(path).into_iter().nth(before) {
            return request;
        }
        assert!(start.elapsed() < Duration::from_secs(15), "no request for {path}");
        sleep(Duration::from_millis(20));
    }
}

/// Opens `/read` and returns the cookie that the server got and what the page found.
fn visit(app: &App, server: &Server, options: &[&str]) -> (Running, Option<String>, String) {
    let before = server.requests("/found").len();
    let address = server.url("/read");
    let running = app.open(&[options, &[&address]].concat());
    let found = wait_request(server, "/found", before);
    let page = server.requests("/read").pop().expect("page request");
    let answer = found.path.split_once('?').map(|(_, q)| q.to_owned()).unwrap_or_default();
    (running, page.header("Cookie").map(str::to_owned), answer)
}

#[test]
#[ignore = "builds and opens the release app; ./check runs it"]
fn release_app() {
    let app = App::build();
    let server = Server::start(site);

    println!("unknown options and other addresses are refused");
    for arg in ["--remote-debugging-port=9222", "file:///etc/hosts", "--inspect"] {
        let output = Command::new(&app.exe).arg(arg).output().expect("start");
        assert_eq!(output.status.code(), Some(2), "{arg}");
        assert!(!output.stderr.is_empty() && output.stdout.is_empty(), "{arg}");
    }

    println!("the first page at the first start asks for no tracker");
    let list = concat!(env!("CARGO_MANIFEST_DIR"), "/../../lists/trackers.txt");
    let list = fs::read_to_string(list).expect("list");
    assert!(list.lines().any(|name| name == "google-analytics.com"));
    let proxy = format!("--proxy={}", server.host());
    let running = app.open(&["--temporary-session", &proxy, "http://shop.example/tracked"]);
    wait_request(&server, "/end", 0);
    let hosts = server.proxied_hosts();
    assert!(
        hosts.contains("shop.example:80") && !hosts.contains("google-analytics.com:80"),
        "{hosts:?}"
    );
    running.quit();

    println!("pages without a window are not hidden");
    let output = Command::new(&app.exe)
        .args(["--headless", "--script=return document.visibilityState", &server.url("/read")])
        .output()
        .expect("start");
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(text.contains(r#""result":"visible""#), "{text}");

    println!("a link of another program starts the browser, or opens in the one that runs");
    let bundle = app.exe.ancestors().nth(3).expect("the app");
    for number in 0..2 {
        let mut open = Command::new("/usr/bin/open");
        open.arg("-a").arg(bundle).arg(server.url("/read"));
        let status = open.args(["--args", "--temporary-session"]).status().expect("open");
        assert!(status.success());
        wait_request(&server, "/found", number);
    }
    let running = Command::new("/usr/bin/pgrep").arg("-f").arg(&app.exe).output().expect("pgrep");
    let running = String::from_utf8_lossy(&running.stdout).trim().to_owned();
    assert!(running.parse::<u32>().is_ok(), "not one program, but {running:?}");
    let asked = Command::new("/bin/kill").args(["-TERM", &running]).status().expect("kill");
    assert!(asked.success());

    println!("a temporary session leaves nothing behind");
    let temporary = ["--temporary-session", "--window-size=1440,900"];
    let store = server.url("/store");
    let running = app.open(&[&temporary[..], &[&store, "about:blank"]].concat());
    wait_request(&server, "/stored", 0);
    running.quit();
    assert_eq!(app.files_with_mark(), Vec::<PathBuf>::new());

    println!("the normal session sees nothing of it");
    let (running, cookie, found) = visit(&app, &server, &[]);
    assert_eq!((cookie, found.as_str()), (None, ",0,false"));
    running.quit();

    println!("the normal session keeps its data, so the search above can find it");
    let running = app.open(&[&store]);
    wait_request(&server, "/stored", 1);
    // WebKit writes to disk a moment later.
    sleep(Duration::from_secs(2));
    running.quit();
    assert!(!app.files_with_mark().is_empty(), "the search must work");
    let everything = (Some(format!("m={MARK}")), format!("{MARK},1,true"));
    let (first, cookie, found) = visit(&app, &server, &[]);
    assert_eq!((cookie, found), everything);

    println!("other copies can run next to it and share nothing");
    for options in [&[][..], &temporary[..]] {
        let (other, cookie, found) = visit(&app, &server, options);
        assert_eq!((cookie, found.as_str()), (None, ",0,false"), "{options:?}");
        other.quit();
    }
    first.quit();

    println!("and its data is still complete");
    let (running, cookie, found) = visit(&app, &server, &[]);
    assert_eq!((cookie, found), everything);
    running.quit();
}

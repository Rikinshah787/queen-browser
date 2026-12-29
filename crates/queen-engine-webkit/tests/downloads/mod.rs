// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Files that pages offer.

use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::process::Command;

use super::*;

/// A bench with its own empty folder for downloads.
struct Folder {
    bench: Bench,
    path: PathBuf,
}

impl Folder {
    fn new() -> Self {
        static NUMBER: AtomicU32 = AtomicU32::new(0);
        let number = NUMBER.fetch_add(1, Ordering::Relaxed);
        let name = format!("queen-downloads-{}-{number}", std::process::id());
        let path = std::env::temp_dir().join(name);
        std::fs::create_dir_all(&path).expect("temporary folder");
        let bench = Bench::new();
        bench.engine.set_download_folder(Some(path.clone()));
        Self { bench, path }
    }

    /// The names and contents of all files, in order.
    fn files(&self) -> Vec<(String, String)> {
        let entries = std::fs::read_dir(&self.path).expect("folder").flatten();
        let read = |entry: std::fs::DirEntry| {
            let text = std::fs::read_to_string(entry.path()).expect("file");
            (entry.file_name().to_string_lossy().into_owned(), text)
        };
        let mut files: Vec<_> = entries.map(read).collect();
        files.sort();
        files
    }

    /// Waits for the end of a download, and gives its file and the problem.
    #[track_caller]
    fn wait_end(&self) -> (PathBuf, Option<String>) {
        let is_end = |e: &Event| matches!(e, Event::DownloadEnded { .. });
        let end = self.bench.wait_event("end of the download", is_end);
        let Event::DownloadEnded { file, error, .. } = end else { unreachable!() };
        (file, error)
    }

    fn refusals(&self) -> usize {
        let events = self.bench.events.borrow();
        events.iter().filter(|e| matches!(e, Event::DownloadBlocked { .. })).count()
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

fn file(name: &str, text: &str) -> (String, String) {
    (name.to_owned(), text.to_owned())
}

pub fn one_file_for_each_click() {
    let server = page(
        "<a href=/file.zip>save</a><button onclick=\"
           for (const path of ['/attachment', '/file.zip', '/attachment'])
             document.body.append(Object.assign(document.createElement('iframe'), { src: path }))
           \">many</button>",
    );
    let f = Folder::new();
    let b = &f.bench;
    b.open(&server.url("/"));
    for name in ["file.zip", "file 2.zip"] {
        b.events.borrow_mut().clear();
        b.click("a");
        assert_eq!(f.wait_end(), (f.path.join(name), None));
        let start = b.wait_event("start", |e| matches!(e, Event::DownloadStarted { .. }));
        let Event::DownloadStarted { page, address, file } = start else { unreachable!() };
        assert_eq!((page, address.raw()), (b.page, &server.url("/file.zip")));
        assert_eq!(file, f.path.join(name));
        // macOS checks a file with this mark before it first opens it.
        let mut xattr = Command::new("/usr/bin/xattr");
        let mark = xattr.args(["-p", "com.apple.quarantine"]).arg(&file).output().expect("xattr");
        assert!(mark.status.success(), "{name} has no mark");
    }
    // The page stays.
    assert_eq!(b.address(), server.url("/"));
    b.events.borrow_mut().clear();
    b.click("button");
    f.wait_end();
    assert!(wait_until(|| f.refusals() == 2), "{} refused", f.refusals());
    assert_eq!(f.files().len(), 3, "{:?}", f.files());
}

/// A page cannot fill the folder by itself, but the user's own load may lead to a file.
pub fn only_after_the_user_did_something() {
    let server = page(
        "<title>a</title><iframe src=/file.zip></iframe><a id=a href=/a download></a>
         <script>a.click(); setTimeout(() => location = '/attachment', 300)</script>",
    );
    let f = Folder::new();
    f.bench.open(&server.url("/"));
    assert!(wait_until(|| f.refusals() == 3), "{} refused", f.refusals());
    pump_for(Duration::from_millis(300));
    assert_eq!(f.files(), []);

    f.bench.start(f.bench.page, &server.url("/attachment"));
    assert_eq!(f.wait_end(), (f.path.join("a.html"), None));
    assert_eq!(f.files(), [file("a.html", "x")]);
    // Without a folder nothing is saved.
    f.bench.engine.set_download_folder(None);
    f.bench.start(f.bench.page, &server.url("/attachment"));
    assert!(wait_until(|| f.refusals() == 1));
    assert_eq!(f.files().len(), 1);
}

/// While the server of the next page takes its time, the page on screen could pass off its own
/// files as the one that the user asked for.
pub fn a_page_cannot_use_the_users_load() {
    for html in [
        "<a id=a href=/file.zip download></a><script>setInterval(() => a.click(), 50)</script>",
        "<iframe id=f></iframe><script>
           f.contentDocument.body.innerHTML = '<a href=/file.zip download target=_top></a>';
           setInterval(() => f.contentDocument.querySelector('a').click(), 50)</script>",
        "<script>setInterval(() => location = '/attachment', 50)</script>",
    ] {
        let (server, f) = (page(html), Folder::new());
        // On a slow Mac the next load begins before this one has ended, so its end never comes.
        f.bench.start(f.bench.page, &server.url("/"));
        assert!(wait_until(|| f.refusals() > 2), "{} refused", f.refusals());
        f.bench.start(f.bench.page, &server.url("/slow"));
        pump_for(Duration::from_millis(1500));
        assert_eq!(f.files(), [], "{html}");
    }
}

/// Pages can also make a file themselves, or open a window for it.
pub fn other_ways_to_offer_a_file() {
    let server = page(
        "<a id=blob download=list.csv>x</a><a id=data download=note.txt href='data:,hi%20there'>x</a>
         <a id=shown href='data:text/html,hi'>x</a><a id=link href=/b download=page.html>x</a>
         <a id=window href=/file.zip target=_blank>x</a>
         <script>blob.href = URL.createObjectURL(new Blob(['1,2']))</script>",
    );
    let f = Folder::new();
    let b = &f.bench;
    b.open(&server.url("/"));
    for id in ["#blob", "#data", "#link", "#window"] {
        b.events.borrow_mut().clear();
        b.click(id);
        assert_eq!(f.wait_end().1, None, "{id}");
    }
    let page = "<title>B</title><h1>page b</h1>";
    let wanted = [
        file("file.zip", "x"),
        file("list.csv", "1,2"),
        file("note.txt", "hi there"),
        file("page.html", page),
    ];
    assert_eq!(f.files(), wanted);
    // An address that only a file may have is still never shown.
    b.events.borrow_mut().clear();
    b.click("#shown");
    b.wait_event("block", |e| matches!(e, Event::NavigationBlocked { .. }));
    assert_eq!(f.files().len(), 4);
}

pub fn names_stay_in_the_folder() {
    let server = Server::start(|r| {
        let (_, name) = r.path.split_once('?').unwrap_or_default();
        let value = format!("attachment; filename=\"{name}\"");
        Response::html(name.to_owned()).with_header("Content-Disposition", &value)
    });
    let f = Folder::new();
    for sent in ["../../up.txt", "/etc/up.txt", "..", ".hidden.txt"] {
        f.bench.start(f.bench.page, &server.url(&format!("/file?{sent}")));
        let (file, error) = f.wait_end();
        assert_eq!((file.parent(), error), (Some(&*f.path), None), "{sent}");
        let name = file.file_name().expect("name").to_string_lossy();
        assert!(!name.starts_with('.'), "{sent} is {name}");
    }
    assert_eq!(f.files().len(), 4);
}

/// Sends the first half of a file, waits, and then sends the rest or gives up.
fn slow_file(complete: bool) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").expect("a free local port");
    let address = format!("http://{}/slow.zip", listener.local_addr().expect("address"));
    std::thread::spawn(move || {
        for mut stream in listener.incoming().flatten() {
            let lines = BufReader::new(stream.try_clone().expect("stream")).lines();
            lines.map_while(|line| line.ok().filter(|line| !line.is_empty())).for_each(drop);
            let head =
                "HTTP/1.1 200 x\r\nContent-Type: application/zip\r\nContent-Length: 10\r\n\r\n";
            let _ = stream.write_all(format!("{head}12345").as_bytes());
            std::thread::sleep(Duration::from_millis(500));
            if complete {
                let _ = stream.write_all(b"67890");
            }
        }
    });
    address
}

pub fn a_download_ends_without_its_page() {
    let f = Folder::new();
    f.bench.start(f.bench.page, &slow_file(true));
    f.bench.wait_event("start", |e| matches!(e, Event::DownloadStarted { .. }));
    f.bench.engine.close_page(f.bench.page).expect("close");
    assert_eq!(f.wait_end(), (f.path.join("slow.zip"), None));
    assert_eq!(f.files(), [file("slow.zip", "1234567890")]);
}

pub fn a_failed_download_leaves_nothing() {
    let f = Folder::new();
    f.bench.start(f.bench.page, &slow_file(false));
    let (path, error) = f.wait_end();
    assert_eq!(path, f.path.join("slow.zip"));
    assert!(error.is_some());
    assert_eq!(f.files(), []);
}

/// Another program can take the name in the last moment. Its file must stay as it is.
pub fn never_over_another_file() {
    let server = Server::start(site);
    let f = Folder::new();
    let events = f.bench.events.clone();
    f.bench.engine.set_event_handler(Box::new(move |event| {
        if let Event::DownloadStarted { file, .. } = &event {
            std::fs::write(file, "mine").expect("file");
        }
        events.borrow_mut().push(event);
    }));
    f.bench.start(f.bench.page, &server.url("/file.zip"));
    let (_, error) = f.wait_end();
    assert!(error.is_some());
    assert_eq!(f.files(), [file("file.zip", "mine")]);
}

/// The rule for navigations also holds here.
pub fn a_download_cannot_reach_the_local_network() {
    let server = Server::start(|r| match r.path.split_once('?') {
        Some(("/to", place)) => Response::redirect(place),
        _ if r.path == "/" => Response::html(
            "<a id=away href='/to?http://127.0.0.1:9/secret' download>x</a>
             <a id=direct href='http://127.0.0.1:9/secret' download>x</a>
             <a id=page href='/to?http://files.example/fine.txt' download>x</a>
             <a id=good href='/to?/fine.html' download>x</a>",
        ),
        _ => Response::html("text"),
    });
    let f = Folder::new();
    send_everything_to(&server, &f.bench.engine.view(f.bench.page).expect("view"));
    f.bench.open("http://shop.example/");
    for id in ["#away", "#direct"] {
        f.bench.events.borrow_mut().clear();
        f.bench.click(id);
        let is_block = |e: &Event| {
            let reason = BlockReason::LocalNetwork;
            matches!(e, Event::NavigationBlocked { reason: r, .. } if *r == reason)
        };
        f.bench.wait_event(id, is_block);
        pump_for(Duration::from_millis(500));
        assert!(server.requests("/secret").is_empty());
        assert_eq!(f.files(), [], "{id}");
    }
    f.bench.click("#good");
    assert_eq!(f.wait_end().1, None);
    assert_eq!(f.files(), [file("fine.html", "text")]);
    // WebKit opens a file as a page if another site has it.
    f.bench.events.borrow_mut().clear();
    f.bench.click("#page");
    f.bench.wait_loaded(f.bench.page);
    assert_eq!(f.bench.address(), "http://files.example/fine.txt");
    assert_eq!(f.files().len(), 1);
}

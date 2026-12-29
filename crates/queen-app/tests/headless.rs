// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Starts the program with `--headless`, as a script would.

use std::process::{Command, Stdio};
use std::time::Duration;

use queen_testkit::{Request, Response, Server};
use serde_json::{Value, json};

/// Does something when it has loaded.
fn then(script: &str) -> Response {
    Response::html(format!(
        "first<form action='/built' method=post></form><script>onload = () => {{ {script} }}</script>"
    ))
}

/// Goes on while it still loads.
fn early(to: &str) -> Response {
    Response::html(format!("first<script>location = '{to}'</script>"))
        .with_rest(Duration::from_millis(300), " and more")
}

fn site(r: &Request) -> Response {
    match r.path.as_str() {
        "/other" => {
            let other = r.header("Host").expect("host").replace("127.0.0.1", "localhost");
            then(&format!("location = 'http://{other}/built'"))
        }
        "/timer" => then("setTimeout(() => location = '/built', 1)"),
        "/form" => then("document.forms[0].submit()"),
        "/meta" => Response::html("<meta http-equiv=refresh content='0; url=/built'>first"),
        "/early" => early("/built"),
        "/early-file" => early("/file"),
        "/hash" => then("location.hash = 'x'"),
        "/saves" => then("location = '/file'"),
        "/file" => Response::html("x").with_header("Content-Disposition", "attachment"),
        "/built" => {
            Response::html("<title>built</title><script>document.write('by a script')</script>")
        }
        "/moving" => Response::html(
            "<script>window.n = 0; (function next() { document.body.id = ++n;
             requestAnimationFrame(next) })()</script>"
                .replace("<script>", "<body><script>"),
        ),
        // Nobody can answer these.
        "/asks" => {
            Response::html("<title>asks</title>x<script>alert(1); prompt(2); print()</script>")
        }
        "/on" => Response::html("<title>on</title><script>location = '/built'</script>"),
        // It does all it can to stay, and to be taken for the next page.
        "/stays" => Response::html(
            "<title>stays</title>stays<script>
             setInterval(() => { stop(); location = '/fake' }, 1); onunload = () => { stop() }
             </script>",
        ),
        "/fake" => Response::html("<title>fake</title>fake"),
        "/away" => Response::redirect("/built"),
        "/slow" => Response::html("slow").after(Duration::from_millis(300)),
        "/cookie" => {
            Response::html(r.header("Cookie").unwrap_or("none")).with_header("Set-Cookie", "a=1")
        }
        _ => Response::not_found(),
    }
}

/// The exit code and the answers.
fn run(args: &[&str]) -> (Option<i32>, Vec<Value>) {
    let output = Command::new(env!("CARGO_BIN_EXE_queen-browser"))
        .arg("--headless")
        .args(args)
        .output()
        .expect("start the browser");
    let text = String::from_utf8(output.stdout).expect("text");
    let lines = text.lines().map(|line| serde_json::from_str(line).expect("JSON")).collect();
    (output.status.code(), lines)
}

#[test]
fn reads_pages() {
    let server = Server::start(site);
    let urls = ["/built", "/asks", "/on", "/away", "/slow"].map(|path| server.url(path));
    let args: Vec<_> = urls.iter().map(String::as_str).collect();
    let (code, mut lines) = run(&args);
    assert_eq!((code, lines.len()), (Some(0), 5), "{lines:?}");
    lines.sort_by_key(|line| urls.iter().position(|url| line["address"] == *url));
    let results: Vec<_> = lines.iter().map(|line| line["result"].as_str().expect("text")).collect();
    assert_eq!(results, ["by a script", "x", "by a script", "by a script", "slow"]);
    assert_eq!(lines[3]["final"], server.url("/built"));
    assert_eq!(lines[0]["title"], "built");
}

#[test]
fn reads_the_last_page() {
    let server = Server::start(site);
    let go_on = ["/other", "/timer", "/form", "/meta", "/early"];
    // These only look as if they go on. Nobody may wait for that.
    let stay = ["/hash", "/saves", "/early-file"];
    let urls: Vec<_> = go_on.iter().chain(&stay).map(|path| server.url(path)).collect();
    let args: Vec<_> = urls.iter().map(String::as_str).collect();
    let (code, lines) = run(&args);
    assert_eq!((code, lines.len()), (Some(0), 8), "{lines:?}");
    for line in &lines {
        let address = line["address"].as_str().expect("address");
        let text =
            if stay.iter().any(|path| address.ends_with(path)) { "first" } else { "by a script" };
        assert_eq!(line["result"].as_str().map(str::trim), Some(text), "{line}");
        assert!(line["ms"].as_u64().is_some_and(|ms| ms < 1900), "{line}");
    }
}

#[test]
fn pages_run_as_if_they_were_on_screen() {
    let server = Server::start(site);
    // It counts the frames. In a page that nobody can see, WebKit draws none. A busy Mac may
    // need more than a second for these.
    let script = "--script=const wait = () => new Promise((done) => setTimeout(done, 100));
        for (let n = 0; n < 80 && document.body.id <= 20; n++) await wait();
        return [document.visibilityState, document.body.id > 20, navigator.globalPrivacyControl]";
    let folder = std::env::temp_dir().join(format!("queen-headless-{}", std::process::id()));
    let pictures = format!("--pictures={}", folder.display());
    let (code, lines) = run(&[script, &pictures, &server.url("/moving")]);
    let picture = std::fs::read(folder.join("1.png"));
    let _ = std::fs::remove_dir_all(&folder);
    assert_eq!(code, Some(0));
    assert_eq!(lines[0]["result"], json!(["visible", true, true]));
    assert!(picture.expect("a picture").starts_with(b"\x89PNG"));
}

#[test]
fn failures_are_told() {
    let server = Server::start(site);
    let gone = "http://127.0.0.1:1/";
    let (code, lines) = run(&["--at-once=1", gone, &server.url("/built")]);
    assert_eq!((code, lines.len()), (Some(1), 2));
    assert!(lines[0]["error"].is_string() && lines[1]["result"] == "by a script", "{lines:?}");
    let (code, lines) = run(&["--script=throw new Error('no')", &server.url("/built")]);
    assert!(code == Some(1) && lines[0]["error"].as_str().expect("error").contains("no"));
}

#[test]
fn keeps_nothing() {
    let server = Server::start(site);
    for _ in 0..2 {
        assert_eq!(run(&[&server.url("/cookie")]).1[0]["result"], "none");
    }
}

#[test]
fn a_page_cannot_disturb_the_next_one() {
    let server = Server::start(site);
    for first in ["/stays", "/asks", "/moving"] {
        let urls = [first, "/built", "/away", "/slow"].map(|path| server.url(path));
        let args: Vec<_> = urls.iter().map(String::as_str).collect();
        let (_, lines) = run(&[&["--at-once=1"], &args[..]].concat());
        let of =
            |n: usize| &lines.iter().find(|l| l["address"] == urls[n]).expect("line")["result"];
        assert_eq!([of(1), of(2), of(3)], ["by a script", "by a script", "slow"], "{lines:?}");
        assert!(first != "/stays" || of(0) == "stays", "{lines:?}");
    }
}

/// Scripts and agents do this, and at the first start each program wants to make the block
/// lists.
#[test]
fn many_can_start_at_once() {
    let server = Server::start(site);
    // Here the program finds no lists that are ready.
    let folder = std::env::temp_dir().join(format!("queen-many-{}", std::process::id()));
    let (program, lists) = (folder.join("queen-browser"), folder.join("lists"));
    std::fs::create_dir_all(&lists).expect("temporary folder");
    std::fs::copy(env!("CARGO_BIN_EXE_queen-browser"), &program).expect("copy of the program");
    let start_ten = |trackers: &str| {
        std::fs::write(lists.join("trackers.txt"), trackers).expect("list");
        let start = |_| {
            let mut command = Command::new(&program);
            command.args(["--headless", &server.url("/built")]);
            command.stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().expect("start")
        };
        let all: Vec<_> = (0..10).map(start).collect();
        for one in all {
            let output = one.wait_with_output().expect("the end of the program");
            let text = |bytes| String::from_utf8_lossy(bytes).into_owned();
            // It would also say here that it blocks no trackers.
            assert_eq!(text(&output.stderr), "");
            assert!(text(&output.stdout).contains("by a script"), "{}", text(&output.stdout));
        }
        let files = std::fs::read_dir(folder.join("target/lists")).expect("compiled lists");
        let files = files.map(|file| file.expect("file").path());
        files.map(|file| (std::fs::read(&file).expect("compiled list").len(), file)).collect()
    };

    let mut first: Vec<_> = start_ten("one.example");
    assert_eq!(first.len(), 2);
    // A list that is only half there is made again.
    for (length, file) in &first {
        let half = std::fs::read(file).expect("compiled list")[..length / 2].to_vec();
        std::fs::write(file, half).expect("compiled list");
    }
    let mut again = start_ten("one.example");
    first.sort();
    again.sort();
    assert_eq!(first, again);
    // A new list takes the place of the old one.
    let other = start_ten("other.example");
    assert_eq!((other.len(), other.iter().filter(|one| first.contains(one)).count()), (2, 1));
    std::fs::remove_dir_all(&folder).expect("remove temporary folder");
}

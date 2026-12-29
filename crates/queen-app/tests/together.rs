// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What works only if the window and the engine both do their part.

mod support;

use std::process::ExitCode;
use std::time::Duration;

use objc2_app_kit::NSModalResponseCancel;
use queen_app::window::ToolbarButton;
use queen_engine::Engine;
use queen_testkit::{Request, Response, Server, pump_for, wait_for, wait_until};
use support::{Browser, Folder, run};

fn main() -> ExitCode {
    run(&[
        ("files_are_saved_and_shown", files_are_saved_and_shown),
        ("find_in_a_page", find_in_a_page),
        ("zoom_belongs_to_the_tab", zoom_belongs_to_the_tab),
        ("print_opens_the_panel", print_opens_the_panel),
        ("video_calls_work_only_where_the_user_wants", video_calls_work_only_where_the_user_wants),
        ("window_knows_when_trackers_are_blocked", window_knows_when_trackers_are_blocked),
    ])
}

fn site(request: &Request) -> Response {
    match request.path.as_str() {
        "/links" => Response::html("<title>links</title><a href=/file.zip>file</a>"),
        "/file.zip" => Response::html("content").with_header("Content-Type", "application/zip"),
        "/fruit" => Response::html(
            "<title>fruit</title><p id=first>apple<p>pear<p>apple<script>
               document.addEventListener('selectionchange', () => {
                 const { anchorNode, rangeCount } = getSelection();
                 const place = rangeCount ? anchorNode.parentElement.id || 'later' : 'none';
                 document.title = `${place} ${getSelection()}` })</script>",
        ),
        "/size" => Response::html(
            "<script>const show = () => document.title = innerWidth + ' wide';
               addEventListener('resize', show); show()</script>",
        ),
        "/calls" => Response::html("<script>document.title = typeof RTCPeerConnection</script>"),
        _ => Response::not_found(),
    }
}

/// Also in a private tab, whose files stay when everything else goes.
fn files_are_saved_and_shown() {
    let (server, folder) = (Server::start(site), Folder::new("saved"));
    let b = Browser::start(&[server.url("/links")]);
    b.engine.set_download_folder(Some(folder.0.clone()));
    b.wait_titles(&["links"]);
    let saved = format!("Saved a file from {} in your Downloads folder.", server.host());
    for name in ["file.zip", "file 2.zip"] {
        b.click_page("a");
        assert!(wait_until(|| b.window.message_text().as_ref() == Some(&saved)));
        let text = std::fs::read_to_string(folder.0.join(name));
        assert_eq!(text.expect("the file"), "content");
        b.window.message_bar().click_close();
        assert_eq!(b.window.message_text(), None);
        b.press("N");
        b.type_address(&server.url("/links"));
        assert!(wait_until(|| b.window.tab_titles().last().is_some_and(|title| title == "links")));
    }
    assert!(b.press("w") && b.press("w"));
    b.wait_titles(&["links"]);
    pump_for(Duration::from_millis(300));
    assert!(folder.0.join("file 2.zip").exists());
}

fn find_in_a_page() {
    let server = Server::start(site);
    let b = Browser::start(&[server.url("/fruit")]);
    b.wait_titles(&["fruit"]);
    assert!(b.press("f"));
    let bar = b.window.find_bar();
    for letter in ["a", "p", "p"] {
        b.plain_key(0, letter);
    }
    assert!(wait_until(|| bar.text() == Some(("app".into(), false))));
    b.wait_titles(&["first app"]);
    assert!(b.press("g"));
    b.wait_titles(&["later app"]);
    assert!(b.press("G"));
    b.wait_titles(&["first app"]);
    b.plain_key(0, "x");
    assert!(wait_until(|| bar.text() == Some(("appx".into(), true))), "{:?}", bar.text());
    b.plain_key(53, "\u{1b}");
    assert!(wait_until(|| bar.text().is_none()));
}

fn zoom_belongs_to_the_tab() {
    let server = Server::start(site);
    let b = Browser::start(&[server.url("/size")]);
    b.wait_titles(&["1000 wide"]);
    assert!(b.press("+") && b.press("+"));
    assert_eq!(b.window.toolbar().zoom(), "125%");
    b.wait_titles(&["800 wide"]);
    assert!(b.press("t"));
    b.type_address(&server.url("/size"));
    b.wait_titles(&["800 wide", "1000 wide"]);
    assert_eq!(b.window.toolbar().zoom(), "");
    assert!(b.press("1") && b.press("0"));
    b.wait_titles(&["1000 wide", "1000 wide"]);
}

fn print_opens_the_panel() {
    let server = Server::start(site);
    let b = Browser::start(&[server.url("/links")]);
    b.wait_titles(&["links"]);
    assert!(b.press("p"));
    let window = b.window.native();
    let panel = wait_for("the panel", || window.attachedSheet());
    // Nothing goes to a printer.
    window.endSheet_returnCode(&panel, NSModalResponseCancel);
    assert!(wait_until(|| window.attachedSheet().is_none()));
    assert_eq!(b.window.message_text(), None);
}

fn video_calls_work_only_where_the_user_wants() {
    let server = Server::start(site);
    let b = Browser::start(&[server.url("/calls")]);
    b.wait_titles(&["undefined"]);
    b.wait_site(&server.host());
    b.window.click(ToolbarButton::Shield);
    b.window.shield().click_calls();
    assert!(b.window.message_bar().click_button());
    b.wait_titles(&["function"]);
    b.type_address(&server.other_site_url("/calls"));
    b.wait_titles(&["undefined"]);
}

/// After the first start, that takes some seconds. No false statement before.
fn window_knows_when_trackers_are_blocked() {
    let b = Browser::start(&[]);
    let text = || b.window.start_view().count();
    assert_eq!(b.engine.blocks_trackers().is_none(), text().contains("not blocked yet"));
    assert!(b.engine.wait_for_trackers(), "there is no list");
    assert!(wait_until(|| text() == "No trackers blocked yet"), "{}", text());
}

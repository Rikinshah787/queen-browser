// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Attacks on the window by a page that looks like a public site, a page that crashes in full
//! screen, and the middle mouse button. They are here and not in the app, because the app may
//! not contain the calls for this.

use std::process::ExitCode;
use std::time::Duration;

use objc2_app_kit::{NSEvent, NSEventModifierFlags, NSEventType};
use objc2_core_graphics::{CGEvent, CGEventField};
use queen_app::shell::Command;
use queen_testkit::{Request, Response, Server, pump_for, wait_until};

#[path = "../../queen-app/tests/support/mod.rs"]
mod app;
// The other tests use the rest of it.
#[allow(dead_code)]
mod support;

use app::{Browser, run};
use support::{kill_page, send_everything_to};

fn main() -> ExitCode {
    run(&[
        ("s07_router_opens_from_a_public_page", router_opens_from_a_public_page),
        ("s07_public_page_gains_nothing_from_it", public_page_gains_nothing_from_it),
        ("s07_public_address_stays_refused", public_address_stays_refused),
        ("crash_ends_full_screen", crash_ends_full_screen),
        ("links_open_behind", links_open_behind),
    ])
}

fn site(r: &Request) -> Response {
    let port = r.header("Host").and_then(|h| h.split(':').nth(1)).unwrap_or("80").to_owned();
    let (path, query) = r.path.split_once('?').unwrap_or((&r.path, ""));
    match path {
        "/shop" => Response::html("<title>shop</title>"),
        "/links" => Response::html(
            "<title>links</title><a href=/other style='position:fixed;inset:0'>everywhere</a>",
        ),
        "/video" => Response::html(
            "<button onclick='document.body.requestFullscreen()'
               style='position:fixed;inset:0;width:100%'>x</button><title>video</title>",
        ),
        // Whenever the user leaves, it wants to open a local address of its own.
        "/grab" => Response::html(format!(
            "<title>grab</title><script>
               setInterval(() => {{ location = 'http://127.0.0.1:{port}/stolen' }}, 20)</script>"
        )),
        // Like many routers: the first address leads to a page for signing in.
        "/router" => Response::redirect("/sign-in").after(Duration::from_millis(500)),
        "/sign-in" => Response::html("<title>sign in</title>"),
        "/away" => Response::redirect(query),
        _ => Response::html("<title>other</title>"),
    }
}

/// A browser with one page of a public site.
fn at(server: &Server, path: &str, title: &str) -> Browser {
    let b = Browser::start(&[server.url("/other")]);
    b.wait_titles(&["other"]);
    send_everything_to(server, &b.engine);
    b.type_address(&public(server, path));
    b.wait_titles(&[title]);
    b.wait_address(&public(server, path));
    b
}

fn public(server: &Server, path: &str) -> String {
    server.url(path).replace("127.0.0.1", "shop.example")
}

/// With Command or the middle button, the page on screen stays.
fn links_open_behind() {
    let server = Server::start(site);
    let b = Browser::start(&[server.url("/links")]);
    b.wait_titles(&["links"]);
    let page = b.window.active_page().expect("page");
    let view = b.engine.view(page).expect("view");
    let (none, command) = (NSEventModifierFlags::empty(), NSEventModifierFlags::Command);
    view.mouseDown(&b.mouse(NSEventType::LeftMouseDown, command, &view));
    view.mouseUp(&b.mouse(NSEventType::LeftMouseUp, command, &view));
    b.wait_titles(&["links", "other"]);
    let middle = |kind| {
        let event = b.mouse(kind, none, &view).CGEvent().expect("event");
        CGEvent::set_integer_value_field(Some(&event), CGEventField::MouseEventButtonNumber, 2);
        NSEvent::eventWithCGEvent(&event).expect("event")
    };
    view.otherMouseDown(&middle(NSEventType::OtherMouseDown));
    view.otherMouseUp(&middle(NSEventType::OtherMouseUp));
    b.wait_titles(&["links", "other", "other"]);
    assert_eq!(b.window.active_page(), Some(page));
    view.mouseDown(&b.mouse(NSEventType::LeftMouseDown, none, &view));
    view.mouseUp(&b.mouse(NSEventType::LeftMouseUp, none, &view));
    b.wait_titles(&["other", "other", "other"]);
}

fn router_opens_from_a_public_page() {
    let server = Server::start(site);
    let b = at(&server, "/shop", "shop");
    let page = b.window.active_page();
    b.type_address(&server.url("/router"));
    let arrived = wait_until(|| {
        assert_eq!(b.window.message_text(), None);
        b.window.tab_titles() == ["sign in"]
    });
    assert!(arrived, "{:?}", b.window.tab_titles());
    b.wait_address(&server.url("/sign-in"));
    b.wait_site(&server.host());
    // Once with the public page on screen, and once in a new page.
    assert_ne!(b.window.active_page(), page);
    assert_eq!(server.requests("/router").len(), 2);
    // A local address without a redirect needs no new page.
    let page = b.window.active_page();
    b.type_address(&public(&server, "/shop"));
    b.wait_titles(&["shop"]);
    b.type_address(&server.url("/other"));
    b.wait_titles(&["other"]);
    assert_eq!(b.window.active_page(), page);
}

fn public_page_gains_nothing_from_it() {
    let server = Server::start(site);
    let b = at(&server, "/grab", "grab");
    b.type_address(&server.url("/router"));
    b.wait_titles(&["sign in"]);
    b.wait_address(&server.url("/sign-in"));
    pump_for(Duration::from_millis(300));
    assert!(server.requests("/stolen").is_empty(), "{:?}", server.requests("/stolen"));
    assert!(server.requests("/router").len() <= 3, "{}", server.requests("/router").len());
}

fn public_address_stays_refused() {
    let server = Server::start(site);
    let b = at(&server, "/shop", "shop");
    let page = b.window.active_page();
    let away = public(&server, "/away?") + &server.url("/stolen");
    b.type_address(&away);
    assert!(wait_until(|| b.window.message_text().is_some()));
    b.wait_address(&public(&server, "/shop"));
    pump_for(Duration::from_millis(300));
    assert_eq!((b.window.active_page(), server.requests("/away").len()), (page, 1));
    assert!(server.requests("/stolen").is_empty());
}

fn crash_ends_full_screen() {
    let server = Server::start(site);
    let b = Browser::start(&[server.url("/video")]);
    b.wait_titles(&["video"]);
    let page = b.window.active_page().expect("page");
    let view = b.engine.view(page).expect("view");
    b.user_clicks_page();
    assert!(wait_until(|| b.engine.is_full_screen(page)), "no full screen");
    pump_for(Duration::from_secs(1));
    kill_page(&view);
    let area = b.window.page_area();
    assert!(wait_until(|| view.isDescendantOf(area)), "the page is not back in the window");
    assert_eq!(view.frame(), area.bounds());
    assert_eq!(b.window.full_screen_sign(), None);
    b.shell.run(Command::Reload);
    let loads = || server.requests("/video").len() == 2;
    assert!(wait_until(loads), "the page does not come again");
}

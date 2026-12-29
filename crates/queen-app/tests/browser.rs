// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! End-to-end test: the real shell, window and engine against a local server.
//! It types in the address bar, clicks the buttons and presses the shortcuts.

mod support;

use std::process::ExitCode;
use std::time::Duration;

use objc2_app_kit::NSEventModifierFlags;
use objc2_foundation::NSString;
use queen_app::shell::Command;
use queen_app::window::ToolbarButton;
use queen_testkit::{Request, Response, Server, pump_for, wait_for, wait_until};
use support::{Browser, run};

fn main() -> ExitCode {
    run(&[
        ("open_from_address_bar", open_from_address_bar),
        ("back_forward_reload_buttons", back_forward_reload_buttons),
        ("back_forward_reload_shortcuts", back_forward_reload_shortcuts),
        ("stop_button", stop_button),
        ("tabs_open_switch_close", tabs_open_switch_close),
        ("tab_shortcuts", tab_shortcuts),
        ("page_cannot_take_shortcuts", page_cannot_take_shortcuts),
        ("page_stays_out_of_the_toolbar", page_stays_out_of_the_toolbar),
        ("long_titles_stay_in_their_tab", long_titles_stay_in_their_tab),
        ("host_label_shows_the_real_host", host_label_shows_the_real_host),
        ("no_site_is_named_over_another_page", no_site_is_named_over_another_page),
        ("other_schemes_are_refused", other_schemes_are_refused),
        ("failed_load_explains_itself", failed_load_explains_itself),
        ("typing_is_not_interrupted", typing_is_not_interrupted),
        ("link_to_new_window_opens_a_tab", link_to_new_window_opens_a_tab),
        ("dialogs_do_not_lock_the_browser", dialogs_do_not_lock_the_browser),
    ])
}

fn site(request: &Request) -> Response {
    match request.path.as_str() {
        "/a" => Response::html("<title>A</title>page a"),
        "/b" => Response::html("<title>B</title>page b"),
        "/slow" => Response::html("<title>slow</title>").after(Duration::from_secs(3)),
        "/who" => {
            let own = format!("http://{}/who", request.header("Host").unwrap_or("?"));
            Response::html(format!("<title>{own}</title>"))
        }
        "/moves" => Response::html(
            "<title>first</title><script>setTimeout(() => location = '/b', 700)</script>",
        ),
        "/greedy" => Response::html(
            "<title>greedy</title><input id=i><script>const keys = new Set();
               addEventListener('keydown', (e) => { e.preventDefault();
                 keys.add(e.key); document.title = Array.from(keys).join(' ') }, true);
             </script>",
        ),
        "/long" => Response::html(format!("<title>{}</title>", "long title ".repeat(30))),
        "/huge" => Response::html(
            "<title>huge</title><div style='position:fixed;inset:-5000px;background:red;z-index:9999'>
             </div><script>document.title = 'fullscreen ' + !!document.fullscreenEnabled;
             scrollTo(0, -5000); try { resizeTo(9000, 9000); moveTo(0, 0) } catch {}</script>",
        ),
        "/link" => Response::html("<title>link</title><a target=_blank href=/b>open</a>"),
        "/alert" => Response::html(
            "<title>alert</title><button onclick=\"for (;;) if (confirm('Your bank says hi'))
             { document.title = 'yes'; break }\">x</button>",
        ),
        _ => Response::not_found(),
    }
}

fn open_from_address_bar() {
    let server = Server::start(site);
    let b = Browser::start(&[]);
    assert_eq!(b.window.tab_titles(), ["New tab"]);
    assert!(b.window.is_typing_address(), "a new tab is ready for typing");
    // Without a scheme, an address on this Mac opens with http.
    b.type_address(&format!("{}/a", server.host()));
    b.wait_titles(&["A"]);
    b.wait_address(&server.url("/a"));
    assert!(!b.window.is_typing_address(), "the page has the keyboard now");
    assert_eq!(server.requests("/a").len(), 1);
}

fn back_forward_reload_buttons() {
    let server = Server::start(site);
    let b = Browser::start(&[server.url("/a")]);
    b.wait_titles(&["A"]);
    b.type_address(&server.url("/b"));
    b.wait_titles(&["B"]);

    b.window.click(ToolbarButton::Back);
    b.wait_titles(&["A"]);
    b.wait_address(&server.url("/a"));
    b.window.click(ToolbarButton::Forward);
    b.wait_titles(&["B"]);
    b.wait_address(&server.url("/b"));

    let before = server.requests("/b").len();
    pump_for(Duration::from_millis(200));
    b.window.click(ToolbarButton::ReloadOrStop);
    assert!(wait_until(|| server.requests("/b").len() == before + 1), "reload asks the server");
}

fn back_forward_reload_shortcuts() {
    let server = Server::start(site);
    let b = Browser::start(&[server.url("/a")]);
    b.wait_titles(&["A"]);
    b.type_address(&server.url("/b"));
    b.wait_titles(&["B"]);
    assert!(b.press("["));
    b.wait_titles(&["A"]);
    assert!(b.press("]"));
    b.wait_titles(&["B"]);
    let before = server.requests("/b").len();
    assert!(b.press("r"));
    assert!(wait_until(|| server.requests("/b").len() == before + 1));
}

fn stop_button() {
    let server = Server::start(site);
    let b = Browser::start(&[server.url("/a")]);
    b.wait_titles(&["A"]);
    pump_for(Duration::from_millis(200));
    b.type_address(&server.url("/slow"));
    assert!(wait_until(|| !server.requests("/slow").is_empty()));
    b.window.click(ToolbarButton::ReloadOrStop);
    pump_for(Duration::from_millis(3500));
    assert_eq!(b.window.tab_titles(), ["A"], "the slow page must not appear after Stop");
}

fn tabs_open_switch_close() {
    let server = Server::start(site);
    let b = Browser::start(&[server.url("/a")]);
    b.wait_titles(&["A"]);
    b.shell.run(Command::NewTab);
    b.type_address(&server.url("/b"));
    b.wait_titles(&["A", "B"]);
    assert_eq!(b.window.active_tab(), Some(1));
    b.wait_address(&server.url("/b"));

    b.window.click_tab(0);
    assert_eq!(b.window.active_tab(), Some(0));
    assert_eq!(b.window.address_text(), server.url("/a"));

    b.window.click_tab_close(0);
    assert_eq!(b.window.tab_titles(), ["B"]);
    assert_eq!(b.window.address_text(), server.url("/b"));
    b.window.click_tab_close(0);
    assert!(!b.window.native().isVisible(), "closing the last tab closes the window");
}

fn tab_shortcuts() {
    let server = Server::start(site);
    let b = Browser::start(&[server.url("/a"), server.url("/b")]);
    b.wait_titles(&["A", "B"]);
    assert_eq!(b.window.active_tab(), Some(0));
    assert!(b.press("t"));
    assert_eq!((b.window.tab_titles().len(), b.window.active_tab()), (3, Some(2)));
    for (key, active) in [("}", 0), ("{", 2), ("2", 1), ("9", 2), ("1", 0)] {
        assert!(b.press(key));
        assert_eq!(b.window.active_tab(), Some(active), "{key}");
    }
    assert!(b.press("w"));
    assert_eq!((b.window.tab_titles().len(), b.window.active_tab()), (2, Some(0)));
}

fn page_cannot_take_shortcuts() {
    let server = Server::start(site);
    let b = Browser::start(&[server.url("/greedy")]);
    b.wait_titles(&["greedy"]);
    let plain = |key| b.window.native().sendEvent(&b.key(0, key, NSEventModifierFlags::empty()));
    // The page does get normal keys, and swallows them.
    b.click_page("#i");
    assert!(wait_until(|| {
        plain("a");
        b.window.tab_titles() == ["a"]
    }));
    assert!(b.press("t"));
    assert_eq!(b.window.tab_titles().len(), 2);
    assert!(b.press("w"));
    // The next key that it sees is this one, and it has seen no other.
    plain("b");
    b.wait_titles(&["a b"]);
}

fn page_stays_out_of_the_toolbar() {
    let server = Server::start(site);
    let b = Browser::start(&[server.url("/huge")]);
    b.wait_titles(&["fullscreen false"]);
    pump_for(Duration::from_millis(200));
    let (content, toolbar) = b.window.areas();
    assert!(toolbar.size.height > 30.0 && content.size.height > 500.0, "{toolbar:?} {content:?}");
    assert!(content.origin.y + content.size.height <= toolbar.origin.y, "{toolbar:?} {content:?}");
    let page = b.engine.view(b.window.active_page().expect("page")).expect("view");
    let page = page.convertRect_toView(page.bounds(), None);
    assert_eq!(page, content, "the page fills its own area and nothing else");
    // A page cannot resize or move the window.
    assert_eq!(b.window.native().frame().size.width, 1000.0);
}

fn host_label_shows_the_real_host() {
    let server = Server::start(site);
    let b = Browser::start(&[server.url("/a")]);
    b.wait_titles(&["A"]);
    b.wait_site(&server.host());
    // The next page is slow. Until it is here, the label names the page on screen.
    b.type_address(&server.other_site_url("/slow"));
    pump_for(Duration::from_millis(500));
    assert_eq!(b.window.site_text(), format!("Not secure: {}", server.host()));
    b.wait_titles(&["slow"]);
    let host = server.host().replace("127.0.0.1", "localhost");
    b.wait_site(&host);
    // A user name that looks like a site is not shown.
    let trick = server.url("/a").replace("http://", "http://bank.example@");
    b.type_address(&trick);
    b.wait_titles(&["A"]);
    b.wait_site(&server.host());
    b.wait_address(&server.url("/a"));
}

fn long_titles_stay_in_their_tab() {
    let server = Server::start(site);
    let long = server.url("/long");
    let b = Browser::start(&[long.clone(), server.url("/a")]);
    assert!(wait_until(|| b.window.tab_titles().concat().contains("long title")));
    for _ in 0..12 {
        b.window.native().layoutIfNeeded();
        assert!(b.window.tab_contents_fit(), "{} tabs", b.window.tab_titles().len());
        b.shell.run(Command::NewTab);
        b.type_address(&long);
    }
    assert_eq!(b.window.native().frame().size.width, 1000.0);
}

/// The window is checked many times while pages of two sites replace each other.
/// The label may be empty for a moment, but never name the other site.
fn no_site_is_named_over_another_page() {
    let server = Server::start(site);
    let b = Browser::start(&[server.url("/who")]);
    let label = |url: &str| format!("Not secure: {}", url.split('/').nth(2).unwrap_or_default());
    let (one, two) = (server.url("/who"), server.other_site_url("/who"));
    b.wait_titles(&[&one]);
    let mut seen = 0;
    for next in [&two, &one, &two, &one, &two, &one] {
        b.type_address(next);
        let done = wait_until(|| {
            let (title, site) = (b.window.tab_titles().concat(), b.window.site_text());
            if title.starts_with("http") && !site.is_empty() {
                assert_eq!(site, label(&title));
                seen += 1;
            }
            title == **next && site == label(next)
        });
        assert!(done, "{next} did not open");
    }
    assert!(seen > 6);
}

fn other_schemes_are_refused() {
    let server = Server::start(site);
    let b = Browser::start(&[server.url("/a")]);
    b.wait_titles(&["A"]);
    for text in ["javascript:document.title='bad'", "file:///etc/hosts", "data:text/html,bad"] {
        b.type_address(text);
        let message = b.window.message_text().unwrap_or_default();
        assert!(message.contains("not allowed"), "{text}: {message:?}");
        pump_for(Duration::from_millis(100));
        assert_eq!(b.window.tab_titles(), ["A"]);
    }
}

fn failed_load_explains_itself() {
    let b = Browser::start(&["http://127.0.0.1:1111/".into()]);
    let message = wait_for("message", || b.window.message_text());
    assert_eq!(message, "No connection to 127.0.0.1:1111.");
    assert_eq!(b.window.address_text(), "http://127.0.0.1:1111/", "ready to correct");
    assert_eq!(b.window.site_text(), "");
}

fn typing_is_not_interrupted() {
    let server = Server::start(site);
    let b = Browser::start(&[server.url("/moves")]);
    b.wait_titles(&["first"]);
    assert!(b.press("l"));
    let editor = b.window.native().firstResponder().expect("focus");
    let editor = editor.downcast_ref::<objc2_app_kit::NSText>().expect("editor");
    editor.setString(&NSString::from_str("half typed"));
    b.wait_titles(&["B"]);
    assert_eq!(b.window.address_text(), "half typed");
    // Escape brings back the address of the page.
    b.window.native().sendEvent(&b.key(53, "\u{1b}", NSEventModifierFlags::empty()));
    b.wait_address(&server.url("/b"));
}

fn link_to_new_window_opens_a_tab() {
    let server = Server::start(site);
    let b = Browser::start(&[server.url("/link"), server.url("/a")]);
    b.wait_titles(&["link", "A"]);
    b.click_page("a");
    b.wait_titles(&["link", "B", "A"]);
    assert_eq!(b.window.active_tab(), Some(1));
}

fn dialogs_do_not_lock_the_browser() {
    let server = Server::start(site);
    let b = Browser::start(&[server.url("/alert")]);
    b.wait_titles(&["alert"]);
    b.click_page("button");
    let (heading, text) = wait_for("dialog", || b.window.dialog().texts());
    assert_eq!((heading, text.as_str()), (format!("{} says", server.host()), "Your bank says hi"));
    // The page asks again and again, but the rest of the browser works.
    b.window.dialog().click_cancel();
    wait_for("second dialog", || b.window.dialog().texts());
    assert!(b.press("t"));
    assert_eq!(b.window.dialog().texts(), None, "a dialog belongs to its tab");
    b.type_address(&server.url("/a"));
    b.wait_titles(&["alert", "A"]);
    b.window.click_tab(0);
    wait_for("dialog again", || b.window.dialog().texts());
    b.window.dialog().click_ok();
    b.wait_titles(&["yes", "A"]);
}

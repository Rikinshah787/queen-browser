// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! End-to-end test: the real shell, window and engine against a local server.
//! It types in the address bar, clicks the buttons and presses the shortcuts.

mod support;

use std::process::ExitCode;
use std::time::Duration;

use objc2::{MainThreadMarker, MainThreadOnly};
use objc2_app_kit::{
    NSApplication, NSBitmapImageRep, NSColorSpace, NSEventModifierFlags, NSPasteboard, NSScreen,
    NSView, NSWindowButton,
};
use objc2_foundation::{NSIntersectionRect, NSPoint, NSRect, NSSize, NSString};
use queen_app::shell::{Command, Message, Site, ViewModel, Window};
use queen_app::tabs::Find;
use queen_app::window::{Commands, ToolbarButton, install_menu};
use queen_testkit::{Request, Response, Server, pump_for, wait_for, wait_until};
use support::{Browser, Folder, run};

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
        ("questions_are_answered_with_the_keyboard", questions_are_answered_with_the_keyboard),
        ("tabs_take_the_place_of_the_title_bar", tabs_take_the_place_of_the_title_bar),
        ("full_screen_gives_the_tabs_all_the_space", full_screen_gives_the_tabs_all_the_space),
        ("mouse_reaches_every_control", mouse_reaches_every_control),
        ("new_tab_shows_the_start_view", new_tab_shows_the_start_view),
        ("suggestions_while_typing", suggestions_while_typing),
        ("bookmarks_in_a_new_tab", bookmarks_in_a_new_tab),
        ("history_menu_opens_the_last_pages", history_menu_opens_the_last_pages),
        ("sites_have_their_own_icons", sites_have_their_own_icons),
        ("frames_of_other_sites_cannot_ask", frames_of_other_sites_cannot_ask),
        ("window_opens_on_a_screen", window_opens_on_a_screen),
        ("control_tab_switches_tabs", control_tab_switches_tabs),
        ("address_shows_site_and_rest", address_shows_site_and_rest),
        ("find_bar", find_bar),
        ("messages_have_a_button", messages_have_a_button),
        ("shield_panel", shield_panel),
        ("blocked_trackers_as_a_picture", blocked_trackers_as_a_picture),
        ("private_tabs_keep_their_promise", private_tabs_keep_their_promise),
        ("place_for_the_assistant", place_for_the_assistant),
        ("every_button_has_a_name", every_button_has_a_name),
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
        "/trackers" => Response::html(
            "<title>trackers</title><img src=https://ad.doubleclick.net/1>
             <img src=https://www.google-analytics.com/2>",
        ),
        "/link" => Response::html("<title>link</title><a target=_blank href=/b>open</a>"),
        "/icon" => Response::html(
            "<title>icon</title><link rel=icon href=/green.svg><script>setInterval(() => {
             if (navigator.userActivation.isActive) document.title = 'clicked' }, 10)</script>",
        ),
        "/green.svg" => Response::html(
            "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 1 1'>
             <rect width='1' height='1' fill='lime'/></svg>",
        )
        .with_header("Content-Type", "image/svg+xml"),
        "/now" => Response::html("<script>alert('Now')</script><title>now</title>"),
        "/asks" => Response::html(
            "<title>asks</title><script>
             setTimeout(() => fetch('/answer?' + prompt('Password?')), 500)</script>",
        ),
        around if around.starts_with("/around?") => Response::html(format!(
            "<title>around</title><iframe src='{}'></iframe>",
            &around["/around?".len()..]
        )),
        // Counts the visits, once in its storage and once in a cookie.
        "/count" => Response::html(
            "<title></title><script>const cookie = document.cookie.match(/n=(\\d+)/);
               const visits = [Number(localStorage.n || 0) + 1, Number(cookie ? cookie[1] : 0) + 1];
               localStorage.n = visits[0]; document.cookie = 'n=' + visits[1] + '; max-age=9999';
               document.title = visits.join(' ')</script>",
        ),
        "/alert" => Response::html(
            "<title>alert</title><button onclick=\"for (;;) if (confirm('Your bank says hi'))
             { document.title = 'yes'; break }\">x</button>",
        ),
        "/name" => Response::html(
            "<title>name</title><button onclick=\"setTimeout(() => {
             document.title = prompt('Your name?') }, 200)\">x</button>",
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
    b.wait_titles(&["fullscreen true"]);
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
    b.plain_key(53, "\u{1b}");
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
    b.answer(false);
    wait_for("second dialog", || b.window.dialog().texts());
    assert!(b.press("t"));
    assert_eq!(b.window.dialog().texts(), None, "a dialog belongs to its tab");
    b.type_address(&server.url("/a"));
    b.wait_titles(&["alert", "A"]);
    b.window.click_tab(0);
    wait_for("dialog again", || b.window.dialog().texts());
    b.answer(true);
    b.wait_titles(&["yes", "A"]);
}

fn questions_are_answered_with_the_keyboard() {
    let server = Server::start(site);
    let b = Browser::start(&[server.url("/alert")]);
    b.wait_titles(&["alert"]);
    let dialog = b.window.dialog();
    let page = || b.engine.view(b.window.active_page().expect("page")).expect("view");
    let is_in_page = || {
        let first = b.window.native().firstResponder();
        first.is_some_and(|first| {
            first.downcast_ref::<NSView>().is_some_and(|first| first.isDescendantOf(&page()))
        })
    };
    // Escape says no, and this page asks again.
    b.click_page("button");
    assert!(wait_until(|| dialog.is_ready()));
    assert!(!is_in_page(), "the page still has the keyboard");
    b.plain_key(53, "\u{1b}");
    assert!(!dialog.is_ready(), "Escape does nothing");
    // Return says yes. macOS lets it press this button only in the window that the user is
    // working in, and a test does not take the keyboard from the user.
    let default = b.window.native().defaultButtonCell();
    assert!(default.is_some_and(|cell| cell.title().to_string() == "OK"));
    b.answer(true);
    b.wait_titles(&["yes"]);
    assert!(is_in_page(), "the page does not have the keyboard again");

    // The answer to a prompt can be typed at once.
    b.type_address(&server.url("/name"));
    b.wait_titles(&["name"]);
    b.click_page("button");
    assert!(wait_until(|| dialog.is_ready()));
    dialog.input().currentEditor().expect("a cursor").setString(&NSString::from_str("Ada"));
    b.plain_key(36, "\r");
    b.wait_titles(&["Ada"]);
    assert!(is_in_page(), "the page does not have the keyboard again");

    // Whoever types an address goes on.
    b.click_page("button");
    assert!(b.press("l"));
    assert!(wait_until(|| dialog.is_ready()));
    assert!(b.window.is_typing_address(), "the question took the keyboard");
    b.answer(false);
    b.wait_titles(&["null"]);
    assert!(b.window.is_typing_address(), "the page took the keyboard");
}

/// The place of a view in the window.
fn place(view: &NSView) -> NSRect {
    view.convertRect_toView(view.bounds(), None)
}

fn tabs_take_the_place_of_the_title_bar() {
    let server = Server::start(site);
    let b = Browser::start(&[server.url("/a")]);
    b.wait_titles(&["A"]);
    let window = b.window.native();
    window.layoutIfNeeded();
    let strip = b.window.tab_strip();
    let (row, tab) = (place(&strip.view), place(&strip.title(0).expect("tab")));
    // On a small screen macOS makes the window lower than we asked for.
    let top = window.frame().size.height;
    assert_eq!(row.origin.y + row.size.height, top, "the tabs start at the top: {row:?}");
    for button in [NSWindowButton::CloseButton, NSWindowButton::ZoomButton] {
        let button = place(&window.standardWindowButton(button).expect("button"));
        let middle = |area: NSRect| area.origin.y + area.size.height / 2.0;
        assert!((middle(button) - middle(row)).abs() < 1.5, "{button:?} {row:?}");
        assert!(button.origin.x + button.size.width + 4.0 < tab.origin.x, "{button:?} {tab:?}");
    }
    // The empty part belongs to nobody, so it moves the window.
    let empty = NSPoint::new(700.0, row.origin.y + row.size.height / 2.0);
    let hit = window.contentView().expect("content").hitTest(empty);
    assert!(hit.is_none_or(|view| view.mouseDownCanMoveWindow()));
}

/// Only what happens around it. A test should not fill the screen of a developer.
fn full_screen_gives_the_tabs_all_the_space() {
    let b = Browser::start(&[]);
    let window = b.window.native();
    let left = || {
        window.layoutIfNeeded();
        place(&b.window.tab_strip().title(0).expect("tab")).origin.x
    };
    let (normal, toolbar) = (left(), window.toolbar().expect("toolbar"));
    let window = window.downcast_ref::<queen_engine_webkit::native::ShellWindow>().expect("ours");
    window.full_screen(true);
    assert!(left() < 40.0 && !toolbar.isVisible());
    window.full_screen(false);
    assert!(left() == normal && toolbar.isVisible());
}

/// Real clicks, at the places where a person would click. The tabs are where macOS has
/// its title bar, and the address is a field that nobody sees until it is used.
fn mouse_reaches_every_control() {
    let server = Server::start(site);
    let b = Browser::start(&[server.url("/a"), server.url("/b")]);
    b.wait_titles(&["A", "B"]);
    b.window.native().layoutIfNeeded();
    let tab = |index| b.window.tab_strip().title(index).expect("tab");
    for index in [1, 0] {
        b.click_view(&tab(index));
        assert!(wait_until(|| b.window.active_tab() == Some(index)), "tab {index}");
    }
    b.wait_address(&server.url("/a"));
    b.click_view(b.window.toolbar().pill());
    assert!(b.window.is_typing_address(), "a click on the address starts typing");
    let editor = b.window.native().firstResponder().expect("focus");
    let editor = editor.downcast_ref::<objc2_app_kit::NSText>().expect("editor");
    // The next click goes to the editor of macOS, which puts the cursor there.
    assert_eq!(editor.selectedRange().length, server.url("/a").len(), "everything is selected");
}

/// What the engine says about its list of trackers. It can be missing or late in a test.
fn show_blocking(b: &Browser, blocks_trackers: Option<bool>) {
    b.window.show(&ViewModel { blocks_trackers, ..b.window.shown() });
}

fn new_tab_shows_the_start_view() {
    let server = Server::start(site);
    let b = Browser::start(&[]);
    let start = b.window.start_view();
    assert!(start.is_open() && b.window.is_typing_address());
    assert!(b.window.toolbar().pill().isHidden(), "one field is enough");
    show_blocking(&b, Some(true));
    assert_eq!(start.count(), "No trackers blocked yet");
    show_blocking(&b, Some(false));
    assert!(start.count().starts_with("Trackers are not blocked."));
    b.type_address(&server.url("/slow"));
    assert!(wait_until(|| !server.requests("/slow").is_empty()));
    // The address is on its way, and the user sees which one.
    assert!(!start.is_open() && !b.window.toolbar().pill().isHidden());
    assert_eq!(b.window.address_text(), server.url("/slow"));
    b.wait_titles(&["slow"]);
    assert!(start.view.isHidden(), "the page is on screen");
    b.shell.run(Command::NewPrivateTab);
    assert!(start.is_open() && start.bookmarks().is_empty());
    assert_eq!(b.window.tab_titles(), ["slow", "Private tab"]);
}

/// Real keys, from the letter to the page that opens.
fn suggestions_while_typing() {
    let (server, folder) = (Server::start(site), Folder::new("typing"));
    let b = Browser::start_in(Some(&folder.0), &[server.url("/a")], (1000.0, 700.0));
    b.wait_titles(&["A"]);
    b.wait_address(&server.url("/a"));
    b.type_address(&server.url("/b"));
    b.wait_titles(&["B"]);
    let wait_visits = |count| {
        let text = || std::fs::read_to_string(folder.0.join("history")).unwrap_or_default();
        assert!(wait_until(|| text().lines().count() == count), "{}", text());
    };
    wait_visits(2);

    let paths = || -> Vec<_> {
        b.window.suggestions().texts().into_iter().map(|[_, _, path]| path).collect()
    };
    assert!(b.press("l"));
    for letter in ["1", "2", "7"] {
        b.plain_key(0, letter);
    }
    // The first row says what Enter does.
    assert_eq!(b.window.suggestions().texts()[0], ["127", "Search with DuckDuckGo", ""]);
    let found = ["".into(), "/b".into(), "/a".into()];
    assert_eq!((b.window.address_text(), paths()), ("127".into(), found.to_vec()));
    b.plain_key(125, "\u{F701}");
    b.plain_key(125, "\u{F701}");
    assert_eq!(b.window.address_text(), server.url("/a"), "the second one is chosen");
    b.plain_key(53, "\u{1b}");
    assert_eq!((b.window.address_text(), paths().len()), ("127".into(), 0));
    assert!(b.window.is_typing_address(), "the first Escape only closes the list");
    b.plain_key(0, ".");
    b.plain_key(125, "\u{F701}");
    b.plain_key(126, "\u{F700}");
    assert_eq!(b.window.address_text(), "127.", "back to what was typed");
    b.plain_key(125, "\u{F701}");
    b.plain_key(125, "\u{F701}");
    b.plain_key(36, "\r");
    b.wait_titles(&["A"]);
    assert!(paths().is_empty());

    // A click works, too. The last visit comes first.
    wait_visits(3);
    assert!(b.press("l"));
    b.plain_key(0, "1");
    assert_eq!(paths(), ["", "/a", "/b"]);
    b.window.native().layoutIfNeeded();
    let (host, _) = b.window.suggestions().host(2).expect("the second page");
    b.click_view(host);
    b.wait_titles(&["B"]);
}

fn bookmarks_in_a_new_tab() {
    let server = Server::start(site);
    let b = Browser::start(&[server.url("/a")]);
    b.wait_titles(&["A"]);
    b.wait_address(&server.url("/a"));
    b.window.click(ToolbarButton::Star);
    assert!(b.press("t"));
    let start = b.window.start_view();
    assert_eq!(start.bookmarks(), ["A"]);
    b.window.native().layoutIfNeeded();
    let row = start.rows().subviews().firstObject().expect("a row");
    let middle = |view: &NSView| place(view).origin.x + place(view).size.width / 2.0;
    assert!((middle(&row) - middle(&start.field)).abs() < 1.0);
    assert!(!row.hasAmbiguousLayout(), "macOS may also put it beside the middle");
    // The seventh begins a second row, and the first row stays as it is.
    let bookmark = b.window.shown().bookmarks[0].clone();
    let show = |count| {
        let bookmarks = vec![bookmark.clone(); count].into();
        b.window.show(&ViewModel { bookmarks, ..b.window.shown() });
        b.window.native().layoutIfNeeded();
        start.rows().subviews().iter().map(|row| place(&row).size.width).collect::<Vec<_>>()
    };
    let one = show(6);
    assert_eq!(show(7), [one[0], one[0]]);
    // In the smallest window, six of them get smaller, and none is cut off.
    show(6);
    b.window.native().setContentSize(NSSize::new(480.0, 420.0));
    b.window.native().layoutIfNeeded();
    let row = place(&start.rows().subviews().firstObject().expect("a row"));
    assert!(row.origin.x > 0.0 && row.origin.x + row.size.width < 480.0, "{row:?}");
    start.click_bookmark(0);
    b.wait_titles(&["A", "A"]);
    b.wait_site(&server.host());
    assert_eq!(server.requests("/a").len(), 2);
    assert!(b.press("d"));
    assert!(b.press("t"));
    assert!(start.bookmarks().is_empty());
}

fn history_menu_opens_the_last_pages() {
    let (server, folder) = (Server::start(site), Folder::new("menu"));
    let mtm = MainThreadMarker::new().expect("main thread");
    install_menu(&Commands::default(), mtm);
    let b = Browser::start_in(Some(&folder.0), &[server.url("/a")], (1000.0, 700.0));
    let bar = NSApplication::sharedApplication(mtm).mainMenu().expect("menu bar");
    let menu = bar.itemWithTitle(&NSString::from_str("History")).and_then(|item| item.submenu());
    let menu = menu.expect("menu");
    let titles = || menu.itemArray().iter().map(|i| i.title().to_string()).collect::<Vec<_>>();
    // A visit counts when the address is sure, and that is a moment after the title.
    let first = ["Back", "Forward", "", "A", "", "Clear History…"];
    assert!(wait_until(|| titles() == first), "{:?}", titles());
    b.type_address(&server.url("/b"));
    let all = ["Back", "Forward", "", "B", "A", "", "Clear History…"];
    assert!(wait_until(|| titles() == all), "{:?}", titles());
    menu.performActionForItemAtIndex(4);
    b.wait_address(&server.url("/a"));
    b.shell.run(Command::NewPrivateTab);
    assert_eq!(titles(), ["Back", "Forward", "", "Clear History…"]);
}

fn sites_have_their_own_icons() {
    let server = Server::start(site);
    let b = Browser::start(&[server.url("/a")]);
    b.wait_titles(&["A"]);
    // The colour in the middle of the icon.
    let color = |tab| {
        let picture = b.window.tab_strip().title(tab)?.image()?.TIFFRepresentation()?;
        let picture = NSBitmapImageRep::imageRepWithData(&picture)?;
        let middle = picture.colorAtX_y(picture.pixelsWide() / 2, picture.pixelsHigh() / 2)?;
        let middle = middle.colorUsingColorSpace(&NSColorSpace::sRGBColorSpace())?;
        Some((middle.redComponent(), middle.greenComponent()))
    };
    let green = |tab| color(tab).is_some_and(|(red, green)| green > 0.9 && red < 0.1);
    // This page names no icon, and there is none at the usual place.
    assert!(wait_until(|| server.requests("/favicon.ico").len() == 1));
    assert!(color(0).is_some() && !green(0), "the letter");
    b.shell.run(Command::NewTab);
    b.type_address(&server.other_site_url("/icon"));
    b.wait_titles(&["A", "icon"]);
    assert!(wait_until(|| green(1)), "{:?}, {}", color(1), server.requests("/green.svg").len());
    assert!(!green(0), "it belongs to the other site");
    // Our script must not count as a click of the user.
    pump_for(Duration::from_millis(300));
    b.wait_titles(&["A", "icon"]);
}

/// The user could be in the middle of a password for the page around the frame.
fn frames_of_other_sites_cannot_ask() {
    let server = Server::start(site);
    let frame = server.other_site_url("/asks");
    let b = Browser::start(&[server.url(&format!("/around?{frame}"))]);
    b.wait_titles(&["around"]);
    let (window, dialog) = (b.window.native(), b.window.dialog());
    let page = b.engine.view(b.window.active_page().expect("page")).expect("view");
    assert!(window.makeFirstResponder(Some(&page)));
    let answer = wait_for("an answer", || server.requests("/answer").pop());
    assert_eq!(answer.path, "/answer?null");
    assert_eq!(dialog.texts(), None);
    assert!(window.firstResponder().is_some_and(|first| *first == **page), "it has the keyboard");
    // A frame of the same site can, and so can the page itself, also while it loads.
    for (path, what) in [("/around?/asks", "Password?"), ("/now", "Now")] {
        b.type_address(&server.url(path));
        assert!(wait_until(|| dialog.texts().is_some_and(|(_, text)| text == what)), "{path}");
    }
}

/// The rules for its place are in `layout.rs`.
fn window_opens_on_a_screen() {
    let b = Browser::start(&[]);
    let window = b.window.native();
    assert!(window.frameAutosaveName().is_empty(), "a test keeps nothing on this Mac");
    let size = NSSize::new(700.0, 400.0);
    window.setFrame_display(NSRect::new(NSPoint::new(-9000.0, 9000.0), size), false);
    b.window.put_on_a_screen();
    let place = window.frame();
    let shown = |screen: NSRect| NSIntersectionRect(place, screen) == place;
    let screens = NSScreen::screens(window.mtm());
    assert!(screens.iter().any(|screen| shown(screen.visibleFrame())), "{place:?}");
    assert_eq!(place.size, size);
}

fn control_tab_switches_tabs() {
    let server = Server::start(site);
    let b = Browser::start(&[server.url("/greedy"), server.url("/b")]);
    b.wait_titles(&["greedy", "B"]);
    // macOS offers keys with Control to the window in front first, as it does with Command.
    let press = |text: &str, flags| b.window.native().performKeyEquivalent(&b.key(48, text, flags));
    let control = NSEventModifierFlags::Control;
    assert!(press("\t", control));
    assert_eq!(b.window.active_tab(), Some(1));
    assert!(press("\u{19}", control | NSEventModifierFlags::Shift));
    assert_eq!(b.window.active_tab(), Some(0));
    assert_eq!(b.window.tab_titles()[0], "greedy", "the page did not see the key");
}

fn view_of(host: &str, address: &str) -> ViewModel {
    let site = Some(Site { host: host.into(), encrypted: true });
    ViewModel { site, address: address.into(), address_version: 100, ..ViewModel::default() }
}

fn address_shows_site_and_rest() {
    let b = Browser::start(&[]);
    let toolbar = b.window.toolbar();
    let texts = || (b.window.site_text(), toolbar.rest().stringValue().to_string());
    let mut view = view_of("a.test", "https://a.test/tea?x=1");
    b.window.show(&view);
    assert_eq!(texts(), ("a.test".into(), "/tea?x=1".into()));
    assert!(toolbar.private().isHidden() && toolbar.zoom().is_empty());
    // While the next page loads, the site on screen stays in front.
    (view.address, view.address_pending) = ("https://b.test/".into(), true);
    (view.private, view.zoom) = (true, Some(110));
    b.window.show(&view);
    assert_eq!(texts(), ("a.test".into(), "  →  https://b.test/".into()));
    assert!(!toolbar.private().isHidden() && toolbar.zoom() == "110%");
}

fn find_bar() {
    let b = Browser::start(&[]);
    let bar = b.window.find_bar();
    let mut view = view_of("a.test", "https://a.test/");
    b.window.show(&view);
    assert_eq!(bar.text(), None);
    view.find = Some(Find { text: "tea".into(), missing: false });
    b.window.show(&view);
    b.window.focus_find();
    assert!(bar.field.currentEditor().is_some());
    assert_eq!(bar.text(), Some(("tea".into(), false)));
    view.find = Some(Find { text: "tea".into(), missing: true });
    b.window.show(&view);
    assert_eq!(bar.text(), Some(("tea".into(), true)));
    b.window.native().layoutIfNeeded();
    let (bar, page) = (place(&bar.view), place(b.window.page_area()));
    assert!(bar.origin.x > page.origin.x && bar.origin.y > page.origin.y, "{bar:?} {page:?}");
    assert!(bar.origin.x + bar.size.width < page.size.width, "{bar:?} {page:?}");
}

fn messages_have_a_button() {
    let b = Browser::start(&[]);
    let mut view = view_of("a.test", "https://a.test/");
    view.message = Some(Message::new("Hello").with_button("Open", Command::ToggleAssistant));
    b.window.show(&view);
    assert_eq!(b.window.message_text().as_deref(), Some("Hello"));
    let assistant = b.window.assistant_area();
    assert!(assistant.isHiddenOrHasHiddenAncestor());
    assert!(b.window.message_bar().click_button());
    assert!(!assistant.isHiddenOrHasHiddenAncestor(), "the button did its work");
    view.message = Some(Message::new("Bye"));
    b.window.show(&view);
    assert!(!b.window.message_bar().click_button(), "this one has no button");
    view.message = None;
    b.window.show(&view);
    assert_eq!(b.window.message_text(), None);
}

fn shield_panel() {
    let server = Server::start(site);
    let b = Browser::start(&[server.url("/a")]);
    b.wait_titles(&["A"]);
    b.wait_site(&server.host());
    let shield = b.window.shield();
    assert_eq!(shield.texts(), None);
    b.window.click(ToolbarButton::Shield);
    for (blocks, what) in
        [(None, "Trackers are not blocked yet."), (Some(false), "Trackers are not blocked.")]
    {
        show_blocking(&b, blocks);
        let [_, _, count, why] = shield.texts().expect("the panel is open");
        assert!(count == what && why.starts_with("The list of trackers"), "{count} {why}");
        b.click_view(&shield.trackers);
        assert_eq!(shield.switches(), (false, false), "the switch is off and cannot be used");
        assert_eq!(b.window.message_text(), None);
    }
    show_blocking(&b, Some(true));
    let [site, connection, count, hosts] = shield.texts().expect("the panel is open");
    assert_eq!((site, hosts), (server.host(), String::new()));
    assert!(connection.starts_with("Not secure") && count.starts_with("No trackers"));
    assert_eq!(shield.switches(), (true, false), "trackers are blocked, and calls are, too");
    shield.click_trackers();
    shield.click_calls();
    assert_eq!(shield.switches(), (false, true));
    // It counts for the next document.
    assert!(b.window.message_text().is_some_and(|text| text.contains("reload")));
    let before = server.requests("/a").len();
    assert!(b.window.message_bar().click_button());
    assert!(wait_until(|| shield.texts().is_none()), "the new document closes it");
    assert_eq!(server.requests("/a").len(), before + 1);
    b.wait_site(&server.host());
    // Escape closes it, although the page has the cursor. So does a click beside it.
    b.window.click(ToolbarButton::Shield);
    assert_eq!(shield.switches(), (false, true));
    b.plain_key(53, "\u{1b}");
    assert!(wait_until(|| shield.texts().is_none()));
    b.window.click(ToolbarButton::Shield);
    b.click_view(b.window.page_area());
    assert!(wait_until(|| shield.texts().is_none()));

    let mut view = view_of("a.test", "https://a.test/");
    (view.shield, view.blocks_trackers) = (true, Some(true));
    view.blocked = (0..15).map(|n| format!("t{n}.test")).collect();
    b.window.show(&view);
    let [_, connection, count, hosts] = shield.texts().expect("the panel is open");
    assert_eq!(connection, "The connection is encrypted.");
    assert_eq!(count, "15 trackers blocked on this page:");
    assert!(hosts.starts_with("t0.test\nt1.test\n") && hosts.ends_with("\nand 7 more"));
}

fn blocked_trackers_as_a_picture() {
    let server = Server::start(site);
    let b = Browser::start(&[]);
    assert!(b.engine.wait_for_trackers(), "there is no list");
    let clipboard = NSPasteboard::pasteboardWithUniqueName();
    assert!(b.window.clipboard.set(clipboard.clone()).is_ok(), "not the one of the user");
    b.type_address(&server.url("/a"));
    b.wait_site(&server.host());
    b.window.click(ToolbarButton::Shield);
    assert!(!b.window.shield().click_copy(), "there is nothing to copy");
    b.type_address(&server.url("/trackers"));
    assert!(wait_until(|| b.window.shown().blocked.len() == 2));
    b.window.click(ToolbarButton::Shield);
    assert!(b.window.shield().click_copy());
    let picture = clipboard.dataForType(&NSString::from_str("public.png")).expect("a picture");
    let picture = NSBitmapImageRep::imageRepWithData(&picture).expect("a picture");
    assert_eq!((picture.pixelsWide(), picture.pixelsHigh()), (2400, 1350));
    let is_white = |x, y| {
        let color = picture.colorAtX_y(x, y).expect("a colour");
        color.greenComponent() > 0.9
    };
    // The list is as long as its two names.
    assert_eq!(
        [(20, 20), (2200, 150), (2200, 500)].map(|(x, y)| is_white(x, y)),
        [false, true, false]
    );
    assert!(b.window.shield().texts().is_none());
    assert!(b.window.message_text().is_some_and(|text| text.contains("clipboard")));
    clipboard.clearContents();
}

/// Every part of the text on the start view of a private tab.
fn private_tabs_keep_their_promise() {
    let (server, folder) = (Server::start(site), Folder::new("promise"));
    let b = Browser::start_in(Some(&folder.0), &[server.url("/count")], (1000.0, 700.0));
    b.wait_titles(&["1 1"]);
    // A page counts as visited when it has confirmed its address, a moment after its title.
    b.wait_site(&server.host());
    b.type_address(&server.url("/count"));
    b.wait_titles(&["2 2"]);
    b.wait_site(&server.host());
    let open = |titles: &[&str]| {
        assert!(b.press("N"));
        b.type_address(&server.url("/count"));
        b.wait_titles(titles);
    };
    // Cookies and site data: not those of the normal tabs, the same in all private tabs,
    // and gone with the last of them.
    open(&["2 2", "1 1"]);
    open(&["2 2", "1 1", "2 2"]);
    b.window.click_tab_close(1);
    open(&["2 2", "2 2", "3 3"]);
    b.window.click_tab_close(2);
    b.window.click_tab_close(1);
    open(&["2 2", "1 1"]);
    // The history has only the two visits of the normal tab. The site saw all six.
    let history = std::fs::read_to_string(folder.0.join("history")).expect("history");
    assert_eq!(history.lines().count(), 2, "{history}");
    assert_eq!(server.requests("/count").len(), 6);
}

fn place_for_the_assistant() {
    let server = Server::start(site);
    let b = Browser::start(&[server.url("/a")]);
    b.wait_titles(&["A"]);
    let widths = || {
        b.window.native().layoutIfNeeded();
        let page = b.engine.view(b.window.active_page().expect("page")).expect("view");
        (b.window.areas().0.size.width, page.frame().size.width)
    };
    assert_eq!(widths(), (1000.0, 1000.0));
    assert!(b.press("j"));
    assert_eq!(widths(), (659.0, 659.0), "the page makes room");
    assert_eq!(place(b.window.assistant_area()).size.width, 340.0);
    b.window.click(ToolbarButton::Ask);
    assert_eq!(widths(), (1000.0, 1000.0));
}

/// VoiceOver reads these names.
fn every_button_has_a_name() {
    let server = Server::start(site);
    let b = Browser::start(&[server.url("/a")]);
    b.wait_titles(&["A"]);
    // The list of suggestions exists from the first letter on.
    assert!(b.press("l"));
    b.plain_key(0, "a");
    let mut buttons = Vec::new();
    let mut views = vec![b.window.native().contentView().expect("content")];
    while let Some(view) = views.pop() {
        views.extend(view.subviews());
        buttons.extend(view.downcast::<objc2_app_kit::NSButton>().ok());
    }
    assert!(buttons.len() > 20, "{}", buttons.len());
    for button in buttons.iter().filter(|button| !button.isHiddenOrHasHiddenAncestor()) {
        let name = button.toolTip().or(Some(button.title())).unwrap_or_default();
        assert!(!name.to_string().is_empty(), "{button:?}");
    }
}

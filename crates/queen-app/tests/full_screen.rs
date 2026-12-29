// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Pages in full screen: only after a click, never without our sign, and never in the way of
//! something that needs the user. These tests fill the screen for some seconds.

mod support;

use std::process::ExitCode;
use std::rc::Rc;
use std::time::Duration;

use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2_app_kit::{
    NSApplication, NSEventModifierFlags, NSPanel, NSView, NSWindow, NSWindowNumberListOptions,
};
use objc2_foundation::NSRect;
use queen_app::assistant::Assistant;
use queen_app::shell::Command;
use queen_app::window::{Commands, install_menu};
use queen_testkit::{Request, Response, Server, pump_for, wait_until};
use support::{Browser, run};

fn main() -> ExitCode {
    run(&[
        ("needs_the_user", needs_the_user),
        ("sign_and_escape", sign_and_escape),
        ("ends_for_the_user", ends_for_the_user),
    ])
}

/// The button fills the screen, and the title says what the page knows about it. In full
/// screen, the page soon does what is in the address after `?`. After the end it tries to come
/// back without a click, and is "normal" only when WebKit has refused that.
fn site(request: &Request) -> Response {
    let then = request.path.split_once('?').map_or("", |(_, then)| then);
    Response::html(format!(
        "<title>start</title>
         <button onclick='fill()' style='position:fixed;inset:0;width:100%'>fill</button>
         <script>const fill = () => document.documentElement.requestFullscreen();
           onkeydown = (event) => event.preventDefault();
           document.onfullscreenchange = () => {{
             if (document.fullscreenElement) {{
               document.title = 'full'; setTimeout(() => {{ {then} }}, 1000);
             }} else fill().catch(() => document.title = 'normal');
           }};
           document.title = 'normal';</script>"
    ))
}

struct Case {
    b: Browser,
    site: String,
    frame: NSRect,
    parts: usize,
}

impl Case {
    fn start(address: &str) -> Self {
        Self::open(address, "normal")
    }

    fn open(address: &str, title: &str) -> Self {
        let b = Browser::start(&[address.to_owned()]);
        b.wait_titles(&[title]);
        let (frame, parts) = (b.window.native().frame(), b.window.page_area().subviews().len());
        let site = address.split('/').nth(2).expect("host").to_owned();
        Self { b, site, frame, parts }
    }

    /// The page in front.
    fn view(&self) -> Retained<NSView> {
        self.b.engine.view(self.b.window.active_page().expect("page")).expect("view")
    }

    fn page_window(&self) -> Retained<NSWindow> {
        self.view().window().expect("window")
    }

    fn is_in_our_window(&self) -> bool {
        self.view().isDescendantOf(self.b.window.page_area())
    }

    fn sign_is_in_front(&self) -> bool {
        let mtm = MainThreadMarker::new().expect("main thread");
        // The windows of this program that are on screen now, the one in front first.
        let all = NSWindow::windowNumbersWithOptions(NSWindowNumberListOptions::empty(), mtm);
        let all: Vec<_> = all.iter().flatten().map(|number| number.integerValue()).collect();
        let app = NSApplication::sharedApplication(mtm);
        let front = all.first().and_then(|number| app.windowWithWindowNumber(*number));
        front.is_some_and(|window| window.downcast_ref::<NSPanel>().is_some())
            && all.contains(&self.page_window().windowNumber())
    }

    #[track_caller]
    fn fill(&self) {
        // While macOS still closes the last full screen, it refuses the next one at once.
        let is_full = wait_until(|| {
            self.b.user_clicks_page();
            pump_for(Duration::from_millis(400));
            !self.is_in_our_window()
        });
        assert!(is_full, "no full screen");
        let full = "full".to_owned();
        assert!(wait_until(|| self.b.window.tab_titles().contains(&full)));
        let sign = format!("{} is in full screen. Press Esc to leave.", self.site);
        assert_eq!(self.b.window.full_screen_sign(), Some(sign));
    }

    /// The page has the keyboard.
    fn has_keyboard(&self) -> bool {
        let first = self.b.window.native().firstResponder().expect("focus");
        first.downcast_ref::<NSView>() == Some(&*self.view())
    }

    /// The page knows that it has ended, and could not come back without a click.
    #[track_caller]
    fn page_is_done(&self) {
        let normal = "normal".to_owned();
        assert!(wait_until(|| self.b.window.tab_titles().contains(&normal)));
    }

    /// Full screen has ended, and everything is where it was.
    #[track_caller]
    fn is_healthy(&self, tabs: usize) {
        let (window, area) = (self.b.window.native(), self.b.window.page_area());
        let view = self.view();
        let ok = wait_until(|| self.is_in_our_window() && view.frame() == area.bounds());
        assert!(ok, "the page is not back in the window: {:?}", view.frame());
        // Until then macOS shows how the screen changes.
        assert!(wait_until(|| window.isOnActiveSpace()), "the user does not see our window");
        assert!(!view.isHiddenOrHasHiddenAncestor());
        assert_eq!(self.b.window.full_screen_sign(), None);
        // WebKit takes the still picture of the page away a moment later.
        let parts = self.parts + tabs - 1;
        assert!(wait_until(|| area.subviews().len() == parts), "something was left behind");
        assert_eq!(window.frame(), self.frame);
        assert!(window.isVisible() && self.b.window.areas().1.size.height > 30.0);
    }
}

fn needs_the_user() {
    let server = Server::start(|_| {
        Response::html(
            "<title>start</title><button onclick='setTimeout(fill, 500)'>x</button>
             <script>let refused = 0;
               const fill = () => document.documentElement.requestFullscreen().then(
                 () => document.title = 'full', () => document.title = `refused ${++refused}`);
               fill(); setTimeout(fill, 300)</script>",
        )
    });
    let c = Case::open(&server.url("/"), "refused 2");
    c.is_healthy(1);
    // Neither at once nor later. WebKit begins, because for WebKit this is a real click.
    c.b.click_page("button");
    assert!(wait_until(|| c.b.window.tab_titles() != ["refused 2"]));
    pump_for(Duration::from_secs(1));
    assert!(!c.b.engine.is_full_screen(c.b.window.active_page().expect("page")));
    c.is_healthy(1);
}

fn sign_and_escape() {
    let server = Server::start(site);
    // The second page is so busy that it can never answer a key press.
    for then in ["", "while(true);"] {
        let c = Case::start(&server.url(&format!("/?{then}")));
        c.fill();
        assert!(wait_until(|| c.sign_is_in_front()), "the sign is not over the page");
        if then.is_empty() {
            assert!(wait_until(|| c.b.window.full_screen_sign().is_none()), "the sign stays");
            // It comes again for each letter, because a false page could ask for a password.
            c.page_window().sendEvent(&c.b.key(0, "a", NSEventModifierFlags::empty()));
            assert!(c.b.window.full_screen_sign().is_some());
        } else {
            pump_for(Duration::from_secs(2));
        }
        assert!(!c.is_in_our_window(), "it has ended without us");
        let escape = c.b.key(53, "\u{1b}", NSEventModifierFlags::empty());
        c.page_window().sendEvent(&escape);
        c.is_healthy(1);
        assert!(c.has_keyboard(), "the keyboard is lost");
        if then.is_empty() {
            c.page_is_done();
        }
    }
}

fn ends_for_the_user() {
    let server = Server::start(site);
    let c = Case::start(&server.url("/?confirm()"));
    c.fill();
    let dialog = c.b.window.dialog();
    assert!(wait_until(|| dialog.is_ready()), "no question");
    c.is_healthy(1);
    // The question has the keyboard, and then the page has it again.
    c.b.plain_key(36, "\r");
    assert!(dialog.texts().is_none(), "Return does not reach the question");
    assert!(c.has_keyboard(), "the keyboard is lost");
    c.page_is_done();

    use Command::{Find, FocusAddress, ToggleAssistant, ToggleShield};
    let c = Case::start(&server.url("/"));
    let (engine, window) = (c.b.engine.clone(), c.b.window.clone());
    let mtm = MainThreadMarker::new().expect("main thread");
    // This model never answers.
    let assistant = Assistant::new(engine, window, Rc::new(|_, _| {}), Rc::new(|_| None), mtm);
    for command in [ToggleShield, Find, ToggleAssistant, FocusAddress] {
        c.fill();
        c.b.shell.run(command);
        c.is_healthy(1);
        c.page_is_done();
    }
    assert!(c.b.window.is_typing_address(), "the page has taken the keyboard");
    // The assistant is open now. While it works, the user must see it.
    c.fill();
    assistant.panel.type_and_ask("Open the first link");
    c.is_healthy(1);
    c.b.shell.run(ToggleAssistant);

    c.fill();
    c.b.shell.run(Command::NewTab);
    c.is_healthy(2);
    c.page_is_done();

    // This page wants to keep all keys, but Cmd+W closes its tab. Then the other is in front.
    let commands = Commands::default();
    install_menu(&commands, mtm);
    commands.connect(&c.b.shell);
    c.b.window.click_tab(0);
    c.fill();
    let close = c.b.key(13, "w", NSEventModifierFlags::Command);
    assert!(c.page_window().performKeyEquivalent(&close));
    pump_for(Duration::from_secs(1));
    c.is_healthy(1);
}

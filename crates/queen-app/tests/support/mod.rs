// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Uses the real shell, window and engine like a person does.

// Each test program uses only a part of this.
#![allow(dead_code)]

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::rc::Rc;

use objc2::{MainThreadMarker, MainThreadOnly};
use objc2_app_kit::{
    NSApplication, NSApplicationActivationPolicy, NSEvent, NSEventModifierFlags, NSEventType,
    NSScreen, NSView,
};
use objc2_foundation::{NSPoint, NSString};
use queen_app::settings::Settings;
use queen_app::shell::Shell;
use queen_app::window::{BrowserWindow, Commands};
use queen_engine::{Engine, InputEvent, SessionKind, WebAddress};
use queen_engine_webkit::WebKitEngine;
use queen_testkit::{run_all, wait_for, wait_until};

/// An empty folder that goes away after the test.
pub struct Folder(pub PathBuf);

impl Folder {
    pub fn new(name: &str) -> Self {
        let folder = std::env::temp_dir().join(format!("queen-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&folder).expect("test folder");
        Self(folder)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

pub fn run(tests: &'static [(&'static str, fn())]) -> ExitCode {
    let mtm = MainThreadMarker::new().expect("main thread");
    // No Dock icon, and the tests never take the keyboard focus from the user.
    NSApplication::sharedApplication(mtm)
        .setActivationPolicy(NSApplicationActivationPolicy::Accessory);
    run_all(tests)
}

pub struct Browser {
    pub engine: Rc<WebKitEngine>,
    pub window: Rc<BrowserWindow>,
    pub shell: Rc<Shell>,
}

impl Browser {
    pub fn start(addresses: &[String]) -> Self {
        Self::start_with_size(addresses, (1000.0, 700.0))
    }

    pub fn start_with_size(addresses: &[String], size: (f64, f64)) -> Self {
        Self::start_in(None, addresses, size)
    }

    /// With a folder, the browser keeps history and bookmarks there. Its session is still a
    /// temporary one.
    pub fn start_in(folder: Option<&Path>, addresses: &[String], size: (f64, f64)) -> Self {
        let mtm = MainThreadMarker::new().expect("main thread");
        let engine = Rc::new(WebKitEngine::new(mtm));
        let session = engine.open_session(SessionKind::Temporary).expect("session");
        let commands = Commands::default();
        let window = BrowserWindow::new(engine.clone(), commands.clone(), Some(size), || {}, mtm);
        let shell = Shell::new(engine.clone(), window.clone(), session, Settings::default());
        commands.connect(&shell);
        // A new window opens on the screen of the app in front, and that one may show nothing.
        // WebKit gives such a page no full screen.
        if let Some(first) = NSScreen::screens(mtm).firstObject() {
            window.native().setFrameOrigin(first.visibleFrame().origin);
        }
        if let Some(folder) = folder {
            assert!(shell.keep_in(folder, None).is_empty());
        }
        let addresses: Vec<_> =
            addresses.iter().map(|a| WebAddress::parse(a).expect("address")).collect();
        // In the same order as in the app.
        shell.start(&addresses, None);
        window.open_behind();
        Self { engine, window, shell }
    }

    pub fn key(
        &self,
        code: u16,
        text: &str,
        flags: NSEventModifierFlags,
    ) -> objc2::rc::Retained<NSEvent> {
        let text = NSString::from_str(text);
        let window = self.window.native().windowNumber();
        NSEvent::keyEventWithType_location_modifierFlags_timestamp_windowNumber_context_characters_charactersIgnoringModifiers_isARepeat_keyCode(
            NSEventType::KeyDown, NSPoint::ZERO, flags, 0.0, window, None, &text, &text, false, code,
        )
        .expect("key event")
    }

    /// Sends a key to whatever has the keyboard focus in the window.
    pub fn plain_key(&self, code: u16, text: &str) {
        self.window.native().sendEvent(&self.key(code, text, NSEventModifierFlags::empty()));
    }

    /// Something that the mouse does in the middle of a view.
    pub fn mouse(
        &self,
        kind: NSEventType,
        flags: NSEventModifierFlags,
        view: &NSView,
    ) -> objc2::rc::Retained<NSEvent> {
        let area = view.convertRect_toView(view.bounds(), None);
        let middle = NSPoint::new(
            area.origin.x + area.size.width / 2.0,
            area.origin.y + area.size.height / 2.0,
        );
        let window = self.window.native().windowNumber();
        NSEvent::mouseEventWithType_location_modifierFlags_timestamp_windowNumber_context_eventNumber_clickCount_pressure(
            kind, middle, flags, 0.0, window, None, 0, 1, 1.0,
        )
        .expect("mouse event")
    }

    /// Clicks in the middle of one of our own views, like a person with a mouse.
    pub fn click_view(&self, view: &NSView) {
        let event = |kind| self.mouse(kind, NSEventModifierFlags::empty(), view);
        // A button waits for the end of the click, so the end must be there before the start.
        let window = self.window.native();
        let app = NSApplication::sharedApplication(window.mtm());
        app.postEvent_atStart(&event(NSEventType::LeftMouseUp), true);
        window.sendEvent(&event(NSEventType::LeftMouseDown));
    }

    /// Presses Command and a key, like macOS does it for the window in front.
    pub fn press(&self, key: &str) -> bool {
        let shift = matches!(key, "{" | "}" | "T" | "N" | "G");
        let mut flags = NSEventModifierFlags::Command;
        if shift {
            flags |= NSEventModifierFlags::Shift;
        }
        self.window.native().performKeyEquivalent(&self.key(0, key, flags))
    }

    /// Types an address like a person: Cmd+L, the text, Enter.
    pub fn type_address(&self, text: &str) {
        assert!(self.press("l"));
        assert!(self.window.is_typing_address(), "Cmd+L puts the cursor in the address bar");
        let editor = self.window.native().firstResponder().expect("focus");
        let editor = editor.downcast_ref::<objc2_app_kit::NSText>().expect("the address editor");
        editor.setString(&NSString::from_str(text));
        self.window.native().sendEvent(&self.key(36, "\r", NSEventModifierFlags::empty()));
    }

    #[track_caller]
    pub fn wait_titles(&self, titles: &[&str]) {
        let ok = wait_until(|| self.window.tab_titles() == titles);
        assert!(ok, "tabs are {:?}, not {titles:?}", self.window.tab_titles());
    }

    #[track_caller]
    pub fn wait_address(&self, address: &str) {
        let ok = wait_until(|| self.window.address_text() == address);
        assert!(ok, "address is {:?}, not {address:?}", self.window.address_text());
    }

    /// The page in front is known by its title. Its host may follow a moment later;
    /// until then the label must be empty, and never name another site.
    #[track_caller]
    pub fn wait_site(&self, host: &str) {
        let expected = format!("Not secure: {host}");
        let ok = wait_until(|| {
            let text = self.window.site_text();
            assert!(text.is_empty() || text == expected, "{text:?} is not {expected:?}");
            !text.is_empty()
        });
        assert!(ok, "the label stayed empty");
    }

    /// Answers the question on screen when its buttons work.
    #[track_caller]
    pub fn answer(&self, ok: bool) {
        let dialog = self.window.dialog();
        assert!(wait_until(|| dialog.is_ready()), "no question is ready");
        if ok { dialog.click_ok() } else { dialog.click_cancel() }
    }

    /// A click of the user in the middle of the page in front.
    pub fn user_clicks_page(&self) {
        let page = self.window.active_page().expect("page");
        let view = self.engine.view(page).expect("view");
        let (size, window) = (view.bounds().size, view.window().expect("window"));
        let middle = NSPoint::new(size.width / 2.0, size.height / 2.0);
        let middle = view.convertPoint_toView(middle, None);
        let event = |kind| {
            NSEvent::mouseEventWithType_location_modifierFlags_timestamp_windowNumber_context_eventNumber_clickCount_pressure(
                kind, middle, NSEventModifierFlags::empty(), 0.0, window.windowNumber(), None, 0, 1, 1.0,
            )
            .expect("mouse event")
        };
        view.mouseDown(&event(NSEventType::LeftMouseDown));
        view.mouseUp(&event(NSEventType::LeftMouseUp));
    }

    /// Clicks an element of the page in front, like the assistant does.
    pub fn click_page(&self, selector: &str) {
        let page = self.window.active_page().expect("page");
        let found = wait_for(selector, || {
            let frame = self.engine.page_state(page).ok()?.main_frame?;
            let slot = Rc::new(std::cell::RefCell::new(None));
            let put = slot.clone();
            let reply = Box::new(move |found| *put.borrow_mut() = Some(found));
            self.engine.find_elements(page, frame, selector, 1, reply);
            let found = wait_for("elements", || slot.borrow_mut().take());
            found.ok()?.into_iter().next()
        });
        self.engine.send_input(page, InputEvent::Click(found.rect.center())).expect("click");
    }
}

impl Drop for Browser {
    fn drop(&mut self) {
        self.window.native().close();
    }
}

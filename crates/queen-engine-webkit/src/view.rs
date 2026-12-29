// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Our web view: WKWebView with a shorter right-click menu, which also counts how
//! often the user clicked or pressed a key.

use std::cell::{Cell, OnceCell};
use std::time::{Duration, Instant};

use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_app_kit::{NSEvent, NSMenu, NSUserInterfaceItemIdentification};
use objc2_foundation::{NSPoint, NSRect, NSSize};
use objc2_web_kit::{WKWebView, WKWebViewConfiguration};

use crate::delegate::Delegate;

/// Menu items that would send the selected text to another company, or that do
/// nothing because we do not support downloads yet.
const REMOVED_ITEMS: [&str; 5] = [
    "WKMenuItemIdentifierSearchWeb",
    "WKMenuItemIdentifierTranslate",
    "WKMenuItemIdentifierDownloadImage",
    "WKMenuItemIdentifierDownloadLinkedFile",
    "WKMenuItemIdentifierDownloadMedia",
];

#[derive(Default)]
pub struct Ivars {
    /// Clicks and key presses so far.
    inputs: Cell<u64>,
    last_input: Cell<Option<Instant>>,
    /// WebKit itself keeps only a weak reference. A view can live a little longer than
    /// its page, and without a delegate WebKit would allow it every navigation.
    delegate: OnceCell<Retained<Delegate>>,
}

define_class!(
    // SAFETY: WKWebView may be subclassed, and we do not implement `Drop`.
    #[unsafe(super(WKWebView))]
    #[thread_kind = MainThreadOnly]
    #[name = "QueenPageView"]
    #[ivars = Ivars]
    pub struct PageView;

    impl PageView {
        // SAFETY: The signature matches `-[NSView willOpenMenu:withEvent:]`.
        #[unsafe(method(willOpenMenu:withEvent:))]
        fn will_open_menu(&self, menu: &NSMenu, event: &NSEvent) {
            // SAFETY: Calls the same method of the superclass with the same arguments.
            let _: () = unsafe { msg_send![super(self), willOpenMenu: menu, withEvent: event] };
            for item in menu.itemArray().iter() {
                let id = item.identifier().map(|id| id.to_string()).unwrap_or_default();
                if REMOVED_ITEMS.contains(&id.as_str()) {
                    menu.removeItem(&item);
                }
            }
        }

        // SAFETY: The signature matches `-[NSResponder mouseDown:]`.
        #[unsafe(method(mouseDown:))]
        fn mouse_down(&self, event: &NSEvent) {
            self.count_input();
            // SAFETY: Calls the same method of the superclass with the same argument.
            let _: () = unsafe { msg_send![super(self), mouseDown: event] };
        }

        // SAFETY: The signature matches `-[NSResponder rightMouseDown:]`.
        #[unsafe(method(rightMouseDown:))]
        fn right_mouse_down(&self, event: &NSEvent) {
            self.count_input();
            // SAFETY: Calls the same method of the superclass with the same argument.
            let _: () = unsafe { msg_send![super(self), rightMouseDown: event] };
        }

        // SAFETY: The signature matches `-[NSResponder otherMouseDown:]`.
        #[unsafe(method(otherMouseDown:))]
        fn other_mouse_down(&self, event: &NSEvent) {
            self.count_input();
            // SAFETY: Calls the same method of the superclass with the same argument.
            let _: () = unsafe { msg_send![super(self), otherMouseDown: event] };
        }

        // SAFETY: The signature matches `-[NSResponder keyDown:]`.
        #[unsafe(method(keyDown:))]
        fn key_down(&self, event: &NSEvent) {
            self.count_input();
            // SAFETY: Calls the same method of the superclass with the same argument.
            let _: () = unsafe { msg_send![super(self), keyDown: event] };
        }
    }
);

impl PageView {
    pub fn new(configuration: &WKWebViewConfiguration, mtm: MainThreadMarker) -> Retained<Self> {
        let frame = NSRect::new(NSPoint::ZERO, NSSize::new(1200.0, 800.0));
        let this = Self::alloc(mtm).set_ivars(Ivars::default());
        // SAFETY: The designated initializer of WKWebView, with the right types.
        unsafe { msg_send![super(this), initWithFrame: frame, configuration: configuration] }
    }

    fn count_input(&self) {
        self.ivars().inputs.set(self.ivars().inputs.get() + 1);
        self.ivars().last_input.set(Some(Instant::now()));
    }

    /// Uses this delegate for as long as the view lives.
    pub fn set_delegate(&self, delegate: Retained<Delegate>) {
        let delegate = self.ivars().delegate.get_or_init(|| delegate);
        // SAFETY: On the main thread. The delegate lives as long as this view.
        unsafe {
            self.setNavigationDelegate(Some(ProtocolObject::from_ref(&**delegate)));
            self.setUIDelegate(Some(ProtocolObject::from_ref(&**delegate)));
        }
    }

    /// The user clicked or pressed a key here a moment ago.
    pub fn was_just_used(&self) -> bool {
        let last = self.ivars().last_input.get();
        last.is_some_and(|at| at.elapsed() < Duration::from_secs(5))
    }

    /// Clicks and key presses so far.
    pub fn inputs(&self) -> u64 {
        self.ivars().inputs.get()
    }
}

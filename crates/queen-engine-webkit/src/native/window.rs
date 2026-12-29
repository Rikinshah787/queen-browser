// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use std::cell::RefCell;
use std::rc::Rc;

use objc2::rc::Retained;
use objc2::runtime::{NSObjectProtocol, ProtocolObject};
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_app_kit::{NSBackingStoreType, NSEvent, NSWindow, NSWindowDelegate, NSWindowStyleMask};
use objc2_foundation::{NSNotification, NSPoint, NSRect, NSSize};

type OnFullScreen = Rc<dyn Fn(bool)>;

pub struct Ivars {
    /// Gets every key press that has Command or Control in it, before the page does.
    on_shortcut: Box<dyn Fn(&NSEvent) -> bool>,
    on_close: Box<dyn Fn()>,
    on_full_screen: RefCell<Option<OnFullScreen>>,
}

define_class!(
    // SAFETY: NSWindow may be subclassed, and we do not implement `Drop`.
    #[unsafe(super(NSWindow))]
    #[thread_kind = MainThreadOnly]
    #[name = "QueenShellWindow"]
    #[ivars = Ivars]
    /// A window that offers shortcuts to the browser before the page sees them,
    /// so a page cannot take over Cmd+T, Cmd+W or Cmd+L.
    pub struct ShellWindow;

    impl ShellWindow {
        // SAFETY: The signature matches `-[NSWindow performKeyEquivalent:]`.
        #[unsafe(method(performKeyEquivalent:))]
        fn perform_key_equivalent(&self, event: &NSEvent) -> bool {
            (self.ivars().on_shortcut)(event)
                // SAFETY: Calls the same method of the superclass with the same argument.
                || unsafe { msg_send![super(self), performKeyEquivalent: event] }
        }

        // SAFETY: The signature matches `-[NSWindow close]`.
        #[unsafe(method(close))]
        fn close_window(&self) {
            // SAFETY: Calls the same method of the superclass.
            let _: () = unsafe { msg_send![super(self), close] };
            (self.ivars().on_close)();
        }
    }

    // SAFETY: NSObjectProtocol has no extra rules.
    unsafe impl NSObjectProtocol for ShellWindow {}

    // SAFETY: The signatures match the protocol.
    unsafe impl NSWindowDelegate for ShellWindow {
        #[unsafe(method(windowWillEnterFullScreen:))]
        fn will_enter_full_screen(&self, _notification: &NSNotification) {
            self.full_screen(true);
        }

        #[unsafe(method(windowWillExitFullScreen:))]
        fn will_exit_full_screen(&self, _notification: &NSNotification) {
            self.full_screen(false);
        }
    }
);

impl ShellWindow {
    pub fn new(
        size: NSSize,
        on_shortcut: impl Fn(&NSEvent) -> bool + 'static,
        on_close: impl Fn() + 'static,
        mtm: MainThreadMarker,
    ) -> Retained<Self> {
        Self::with_style(NSWindowStyleMask::empty(), size, on_shortcut, on_close, mtm)
    }

    /// `more` is added to the usual style. If it is added later, macOS builds the frame of the
    /// window twice.
    pub fn with_style(
        more: NSWindowStyleMask,
        size: NSSize,
        on_shortcut: impl Fn(&NSEvent) -> bool + 'static,
        on_close: impl Fn() + 'static,
        mtm: MainThreadMarker,
    ) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(Ivars {
            on_shortcut: Box::new(on_shortcut),
            on_close: Box::new(on_close),
            on_full_screen: RefCell::default(),
        });
        let style = more
            | NSWindowStyleMask::Titled
            | NSWindowStyleMask::Closable
            | NSWindowStyleMask::Miniaturizable
            | NSWindowStyleMask::Resizable;
        // SAFETY: The designated initializer of NSWindow. `releasedWhenClosed` must be off,
        // because `Retained` already releases the window.
        unsafe {
            let this: Retained<Self> = msg_send![
                super(this),
                initWithContentRect: NSRect::new(NSPoint::ZERO, size),
                styleMask: style,
                backing: NSBackingStoreType::Buffered,
                defer: false
            ];
            this.setReleasedWhenClosed(false);
            // The window is its own delegate. It keeps only a weak reference to it.
            this.setDelegate(Some(ProtocolObject::from_ref(&*this)));
            this
        }
    }

    /// Called with true before the window fills the screen, and with false before it is a
    /// normal window again.
    pub fn on_full_screen(&self, f: impl Fn(bool) + 'static) {
        *self.ivars().on_full_screen.borrow_mut() = Some(Rc::new(f));
    }

    /// Does what happens when the window goes to full screen or comes back.
    pub fn full_screen(&self, full: bool) {
        let f = self.ivars().on_full_screen.borrow().clone();
        if let Some(f) = f {
            f(full);
        }
    }
}

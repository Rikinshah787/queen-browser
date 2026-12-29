// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use objc2::rc::Retained;
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_app_kit::{NSBackingStoreType, NSEvent, NSWindow, NSWindowStyleMask};
use objc2_foundation::{NSPoint, NSRect, NSSize};

pub struct Ivars {
    /// Gets every key press that has Command in it, before the page does.
    on_shortcut: Box<dyn Fn(&NSEvent) -> bool>,
    on_close: Box<dyn Fn()>,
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
);

impl ShellWindow {
    pub fn new(
        size: NSSize,
        on_shortcut: impl Fn(&NSEvent) -> bool + 'static,
        on_close: impl Fn() + 'static,
        mtm: MainThreadMarker,
    ) -> Retained<Self> {
        let this = Self::alloc(mtm)
            .set_ivars(Ivars { on_shortcut: Box::new(on_shortcut), on_close: Box::new(on_close) });
        let style = NSWindowStyleMask::Titled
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
            this
        }
    }
}

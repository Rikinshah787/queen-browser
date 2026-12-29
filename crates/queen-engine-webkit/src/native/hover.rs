// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use std::cell::RefCell;
use std::rc::Rc;

use objc2::rc::Retained;
use objc2::{AnyThread, DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_app_kit::{NSBox, NSEvent, NSTrackingArea, NSTrackingAreaOptions};
use objc2_foundation::NSRect;

type OnHover = Rc<dyn Fn(&HoverBox, bool)>;

#[derive(Default)]
pub struct Ivars {
    on_hover: RefCell<Option<OnHover>>,
}

define_class!(
    // SAFETY: NSBox may be subclassed, and we do not implement `Drop`.
    #[unsafe(super(NSBox))]
    #[thread_kind = MainThreadOnly]
    #[name = "QueenHoverBox"]
    #[ivars = Ivars]
    /// A box that tells when the pointer comes and goes.
    pub struct HoverBox;

    impl HoverBox {
        // SAFETY: The signature matches `-[NSResponder mouseEntered:]`.
        #[unsafe(method(mouseEntered:))]
        fn mouse_entered(&self, _event: &NSEvent) {
            self.hover(true);
        }

        // SAFETY: The signature matches `-[NSResponder mouseExited:]`.
        #[unsafe(method(mouseExited:))]
        fn mouse_exited(&self, _event: &NSEvent) {
            self.hover(false);
        }
    }
);

impl HoverBox {
    pub fn new(mtm: MainThreadMarker) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(Ivars::default());
        // SAFETY: The designated initializer of NSBox.
        let this: Retained<Self> = unsafe { msg_send![super(this), initWithFrame: NSRect::ZERO] };
        let options = NSTrackingAreaOptions::MouseEnteredAndExited
            | NSTrackingAreaOptions::ActiveInActiveApp
            | NSTrackingAreaOptions::InVisibleRect;
        // SAFETY: The box has both methods, and it owns the area, so it lives longer.
        let area = unsafe {
            NSTrackingArea::initWithRect_options_owner_userInfo(
                NSTrackingArea::alloc(),
                NSRect::ZERO,
                options,
                Some(&this),
                None,
            )
        };
        this.addTrackingArea(&area);
        this
    }

    /// Called with true when the pointer comes, and with false when it goes.
    pub fn on_hover(&self, f: impl Fn(&Self, bool) + 'static) {
        *self.ivars().on_hover.borrow_mut() = Some(Rc::new(f));
    }

    /// Does what happens when the pointer comes or goes.
    pub fn hover(&self, inside: bool) {
        let f = self.ivars().on_hover.borrow().clone();
        if let Some(f) = f {
            f(self, inside);
        }
    }
}

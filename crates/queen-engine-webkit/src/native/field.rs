// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use std::cell::RefCell;
use std::rc::Rc;

use objc2::rc::Retained;
use objc2::runtime::{NSObjectProtocol, ProtocolObject, Sel};
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
use objc2_app_kit::{
    NSControl, NSControlTextEditingDelegate, NSEvent, NSTextField, NSTextFieldDelegate, NSTextView,
};
use objc2_foundation::NSRect;

#[derive(Default)]
pub struct Ivars {
    on_cancel: RefCell<Option<Rc<dyn Fn()>>>,
}

define_class!(
    // SAFETY: NSTextField may be subclassed, and we do not implement `Drop`.
    #[unsafe(super(NSTextField))]
    #[thread_kind = MainThreadOnly]
    #[name = "QueenAddressField"]
    #[ivars = Ivars]
    /// A text field that selects everything on the first click and reports Escape.
    pub struct AddressField;

    impl AddressField {
        // SAFETY: The signature matches `-[NSResponder mouseDown:]`.
        #[unsafe(method(mouseDown:))]
        fn mouse_down(&self, event: &NSEvent) {
            let was_editing = self.currentEditor().is_some();
            // SAFETY: Calls the same method of the superclass with the same argument.
            let _: () = unsafe { msg_send![super(self), mouseDown: event] };
            let nothing_selected =
                self.currentEditor().is_some_and(|editor| editor.selectedRange().length == 0);
            if !was_editing && nothing_selected {
                self.select_all();
            }
        }
    }

    // SAFETY: NSObjectProtocol has no extra rules.
    unsafe impl NSObjectProtocol for AddressField {}

    // SAFETY: The signature matches the protocol.
    unsafe impl NSControlTextEditingDelegate for AddressField {
        #[unsafe(method(control:textView:doCommandBySelector:))]
        fn do_command(&self, _control: &NSControl, _editor: &NSTextView, command: Sel) -> bool {
            let cancelled = command == sel!(cancelOperation:);
            let on_cancel = self.ivars().on_cancel.borrow().clone();
            if let Some(on_cancel) = on_cancel
                && cancelled
            {
                on_cancel();
            }
            cancelled
        }
    }

    // SAFETY: Every method of the protocol is optional.
    unsafe impl NSTextFieldDelegate for AddressField {}
);

impl AddressField {
    pub fn new(mtm: MainThreadMarker) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(Ivars::default());
        // SAFETY: The designated initializer of NSTextField.
        let this: Retained<Self> = unsafe { msg_send![super(this), initWithFrame: NSRect::ZERO] };
        // SAFETY: The field is its own delegate. AppKit keeps only a weak reference.
        unsafe { this.setDelegate(Some(ProtocolObject::from_ref(&*this))) };
        this
    }

    /// Called when the user presses Escape in the field.
    pub fn on_cancel(&self, f: impl Fn() + 'static) {
        *self.ivars().on_cancel.borrow_mut() = Some(Rc::new(f));
    }

    /// Puts the cursor in the field and selects its text.
    pub fn select_all(&self) {
        // SAFETY: A nil sender is valid.
        unsafe { self.selectText(None) };
    }
}

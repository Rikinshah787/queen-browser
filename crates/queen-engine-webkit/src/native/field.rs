// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObjectProtocol, ProtocolObject, Sel};
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
use objc2_app_kit::{
    NSColor, NSControl, NSControlTextEditingDelegate, NSEvent, NSFont, NSFontAttributeName,
    NSForegroundColorAttributeName, NSTextField, NSTextFieldDelegate, NSTextView,
};
use objc2_foundation::{NSAttributedString, NSDictionary, NSNotification, NSRect, NSString};

/// What the user does in a text field.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FieldEvent {
    /// The cursor came into the field, or left it.
    Focus(bool),
    /// The user changed the text.
    Change,
    Enter,
    /// Escape.
    Cancel,
    Up,
    Down,
}

type OnEvent = Rc<dyn Fn(FieldEvent) -> bool>;

#[derive(Default)]
pub struct Ivars {
    on_event: RefCell<Option<OnEvent>>,
    /// The keyboard has just come here, and not from `select_all`.
    fresh: Cell<bool>,
}

define_class!(
    // SAFETY: NSTextField may be subclassed, and we do not implement `Drop`.
    #[unsafe(super(NSTextField))]
    #[thread_kind = MainThreadOnly]
    #[name = "QueenAddressField"]
    #[ivars = Ivars]
    /// A text field that selects everything on the first click and tells what the user
    /// does in it.
    pub struct AddressField;

    impl AddressField {
        // SAFETY: The signature matches `-[NSResponder mouseDown:]`.
        #[unsafe(method(mouseDown:))]
        fn mouse_down(&self, event: &NSEvent) {
            // The window gives us the keyboard before it tells us about the click.
            let first = self.ivars().fresh.take();
            // SAFETY: Calls the same method of the superclass with the same argument.
            let _: () = unsafe { msg_send![super(self), mouseDown: event] };
            let nothing_selected =
                self.currentEditor().is_some_and(|editor| editor.selectedRange().length == 0);
            if first && nothing_selected {
                self.select_all();
            }
        }

        // SAFETY: The signature matches `-[NSResponder becomeFirstResponder]`.
        #[unsafe(method(becomeFirstResponder))]
        fn become_first_responder(&self) -> bool {
            // SAFETY: Calls the same method of the superclass.
            let became: bool = unsafe { msg_send![super(self), becomeFirstResponder] };
            if became {
                self.ivars().fresh.set(true);
                self.tell(FieldEvent::Focus(true));
            }
            became
        }
    }

    // SAFETY: NSObjectProtocol has no extra rules.
    unsafe impl NSObjectProtocol for AddressField {}

    // SAFETY: The signatures match the protocol.
    unsafe impl NSControlTextEditingDelegate for AddressField {
        #[unsafe(method(controlTextDidChange:))]
        fn did_change(&self, _notification: &NSNotification) {
            self.tell(FieldEvent::Change);
        }

        #[unsafe(method(controlTextDidEndEditing:))]
        fn did_end(&self, _notification: &NSNotification) {
            self.tell(FieldEvent::Focus(false));
        }

        #[unsafe(method(control:textView:doCommandBySelector:))]
        fn do_command(&self, _control: &NSControl, _editor: &NSTextView, command: Sel) -> bool {
            let events = [
                (sel!(insertNewline:), FieldEvent::Enter),
                (sel!(cancelOperation:), FieldEvent::Cancel),
                (sel!(moveUp:), FieldEvent::Up),
                (sel!(moveDown:), FieldEvent::Down),
            ];
            let event = events.iter().find(|(name, _)| *name == command);
            event.is_some_and(|(_, event)| self.tell(*event))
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

    /// Called for everything that the user does in the field. The answer counts only for
    /// keys: true means that the key is used up. The function must not own the field.
    pub fn on_event(&self, f: impl Fn(FieldEvent) -> bool + 'static) {
        *self.ivars().on_event.borrow_mut() = Some(Rc::new(f));
    }

    /// Called when the user presses Escape in the field. It replaces `on_event`.
    pub fn on_cancel(&self, f: impl Fn() + 'static) {
        self.on_event(move |event| {
            let cancelled = event == FieldEvent::Cancel;
            if cancelled {
                f();
            }
            cancelled
        });
    }

    fn tell(&self, event: FieldEvent) -> bool {
        let f = self.ivars().on_event.borrow().clone();
        f.is_some_and(|f| f(event))
    }

    /// What the field shows while it is empty, in the font that it has now.
    pub fn set_hint(&self, text: &str, color: &NSColor) {
        let font = self.font().unwrap_or_else(|| NSFont::systemFontOfSize(13.0));
        // SAFETY: Both are constants of AppKit.
        let names = unsafe { [NSForegroundColorAttributeName, NSFontAttributeName] };
        let values: [&AnyObject; 2] = [color, &font];
        let look = NSDictionary::from_slices(&names, &values);
        let text = NSString::from_str(text);
        // SAFETY: The values are a colour and a font, as the names ask for.
        let hint = unsafe { NSAttributedString::new_with_attributes(&text, &look) };
        self.setPlaceholderAttributedString(Some(&hint));
    }

    /// Puts the cursor in the field and selects its text.
    pub fn select_all(&self) {
        // SAFETY: A nil sender is valid.
        unsafe { self.selectText(None) };
        self.ivars().fresh.set(false);
    }
}

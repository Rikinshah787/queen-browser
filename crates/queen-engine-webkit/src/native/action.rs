// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use std::rc::Rc;

use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObject, Sel};
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
use objc2_app_kit::{NSControl, NSEventModifierFlags, NSMenuItem};
use objc2_foundation::NSString;

pub struct Ivars(Rc<dyn Fn()>);

define_class!(
    // SAFETY: NSObject has no rules for subclasses, and we do not implement `Drop`.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "QueenActionTarget"]
    #[ivars = Ivars]
    struct ActionTarget;

    impl ActionTarget {
        // SAFETY: An action method takes the sender and returns nothing.
        #[unsafe(method(run:))]
        fn run(&self, _sender: Option<&AnyObject>) {
            // The action can remove the control, and this object with it. The copy keeps the
            // function alive until it returns.
            let f = self.ivars().0.clone();
            f();
        }
    }
);

fn target(f: impl Fn() + 'static, mtm: MainThreadMarker) -> Retained<ActionTarget> {
    let this = ActionTarget::alloc(mtm).set_ivars(Ivars(Rc::new(f)));
    // SAFETY: `init` of NSObject has no arguments and always works.
    unsafe { msg_send![super(this), init] }
}

/// AppKit does not keep targets alive, so the owner keeps its target.
fn keep(owner: &AnyObject, target: &ActionTarget) {
    static KEY: u8 = 0;
    // SAFETY: Both objects are valid, and the address of `KEY` is a unique key. The runtime
    // retains the target and releases it together with the owner.
    unsafe {
        objc2::ffi::objc_setAssociatedObject(
            std::ptr::from_ref(owner).cast_mut(),
            (&raw const KEY).cast(),
            std::ptr::from_ref(target).cast_mut().cast(),
            objc2::ffi::OBJC_ASSOCIATION_RETAIN_NONATOMIC,
        );
    }
}

/// Calls `f` when the user uses the control.
pub fn on_action(control: &NSControl, f: impl Fn() + 'static) {
    let target = target(f, control.mtm());
    keep(control, &target);
    // SAFETY: The target has a `run:` method and lives as long as the control.
    unsafe {
        control.setTarget(Some(&target));
        control.setAction(Some(sel!(run:)));
    }
}

/// Uses a control as if the user had clicked it. Disabled controls do nothing.
pub fn click(control: &NSControl) {
    // `performClick` does not ask this for a switch.
    if control.isEnabled() {
        // SAFETY: A nil sender is valid.
        unsafe { control.performClick(None) };
    }
}

fn new_item(title: &str, action: Sel, key: &str, mtm: MainThreadMarker) -> Retained<NSMenuItem> {
    // SAFETY: Every action that this file passes takes one object and returns nothing.
    unsafe {
        NSMenuItem::initWithTitle_action_keyEquivalent(
            NSMenuItem::alloc(mtm),
            &NSString::from_str(title),
            Some(action),
            &NSString::from_str(key),
        )
    }
}

/// A menu item with a Command shortcut that calls `f`. An empty key means none.
pub fn menu_item(
    title: &str,
    key: &str,
    shift: bool,
    f: impl Fn() + 'static,
    mtm: MainThreadMarker,
) -> Retained<NSMenuItem> {
    let item = new_item(title, sel!(run:), key, mtm);
    if shift {
        item.setKeyEquivalentModifierMask(
            NSEventModifierFlags::Command | NSEventModifierFlags::Shift,
        );
    }
    let target = target(f, mtm);
    keep(&item, &target);
    // SAFETY: The target has a `run:` method and lives as long as the item.
    unsafe { item.setTarget(Some(&target)) };
    item
}

/// Actions that AppKit sends to whatever has the keyboard focus.
#[derive(Clone, Copy, Debug)]
pub enum StandardAction {
    Undo,
    Redo,
    Cut,
    Copy,
    Paste,
    SelectAll,
    About,
    Hide,
    HideOthers,
    ShowAll,
    Minimize,
    Quit,
}

pub fn standard_menu_item(
    title: &str,
    key: &str,
    action: StandardAction,
    mtm: MainThreadMarker,
) -> Retained<NSMenuItem> {
    let action = match action {
        StandardAction::Undo => sel!(undo:),
        StandardAction::Redo => sel!(redo:),
        StandardAction::Cut => sel!(cut:),
        StandardAction::Copy => sel!(copy:),
        StandardAction::Paste => sel!(paste:),
        StandardAction::SelectAll => sel!(selectAll:),
        StandardAction::About => sel!(orderFrontStandardAboutPanel:),
        StandardAction::Hide => sel!(hide:),
        StandardAction::HideOthers => sel!(hideOtherApplications:),
        StandardAction::ShowAll => sel!(unhideAllApplications:),
        StandardAction::Minimize => sel!(performMiniaturize:),
        StandardAction::Quit => sel!(terminate:),
    };
    new_item(title, action, key, mtm)
}

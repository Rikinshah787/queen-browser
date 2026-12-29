// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Links that the user opens in other programs, for example in a mail.

use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_app_kit::{NSApplication, NSApplicationDelegate, NSWorkspace};
use objc2_foundation::{NSArray, NSBundle, NSObject, NSObjectProtocol, NSString, NSURL};

define_class!(
    // SAFETY: NSObject has no rules for subclasses, and we do not implement `Drop`.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "QueenAppDelegate"]
    #[ivars = Box<dyn Fn(String)>]
    struct AppDelegate;

    // SAFETY: NSObjectProtocol has no safety requirements.
    unsafe impl NSObjectProtocol for AppDelegate {}

    // SAFETY: The signature matches the protocol.
    unsafe impl NSApplicationDelegate for AppDelegate {
        #[unsafe(method(application:openURLs:))]
        fn open(&self, _app: &NSApplication, links: &NSArray<NSURL>) {
            for link in links.iter().filter_map(|link| link.absoluteString()) {
                (self.ivars())(link.to_string());
            }
        }
    }
);

/// Calls `f` for each link that macOS gives to this program, also for the one that started it.
/// Anyone can write such a link, so `f` must check it.
pub fn on_open_link(f: impl Fn(String) + 'static, mtm: MainThreadMarker) {
    let this = AppDelegate::alloc(mtm).set_ivars(Box::new(f));
    // SAFETY: `init` of NSObject has no arguments and always works.
    let this: Retained<AppDelegate> = unsafe { msg_send![super(this), init] };
    NSApplication::sharedApplication(mtm).setDelegate(Some(ProtocolObject::from_ref(&*this)));
    // The app does not keep its delegate, which must live as long as the program.
    std::mem::forget(this);
}

/// macOS asks the user whether this app should open all web links from now on.
pub fn ask_to_be_default_browser() {
    let app = NSBundle::mainBundle().bundleURL();
    // This one question is also about `https`.
    NSWorkspace::sharedWorkspace()
        .setDefaultApplicationAtURL_toOpenURLsWithScheme_completionHandler(
            &app,
            &NSString::from_str("http"),
            None,
        );
}

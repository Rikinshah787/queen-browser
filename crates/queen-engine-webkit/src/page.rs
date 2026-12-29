// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! One page: its view, its delegate and what we know about its document.

use std::cell::{Cell, RefCell};
use std::time::{Duration, Instant};

use objc2::rc::Retained;
use objc2::runtime::{NSObjectProtocol, ProtocolObject};
use objc2::{MainThreadMarker, MainThreadOnly, msg_send, sel};
use objc2_foundation::{
    NSKeyValueObservingOptions, NSNumber, NSObjectNSKeyValueObserverRegistration, NSProcessInfo,
    NSString,
};
use objc2_web_kit::{
    WKContentWorld, WKNavigation, WKPreferences, WKUserContentController, WKUserScript,
    WKUserScriptInjectionTime, WKWebViewConfiguration, WKWebsiteDataStore,
};
use queen_engine::{NavigationCause, NavigationRequest, Reach, SessionId, WebAddress};
use serde_json::json;

use crate::delegate::Delegate;
use crate::frames::Frames;
use crate::view::PageView;

const MESSAGE_NAME: &str = "queen";
pub const FULL_SCREEN: &str = "fullscreenState";
const OBSERVED: [&str; 7] =
    ["title", "URL", "loading", "canGoBack", "canGoForward", "hasOnlySecureContent", FULL_SCREEN];

/// A load that the browser itself started.
#[derive(Clone)]
pub struct Requested {
    pub navigation: Retained<WKNavigation>,
    /// False if it can only end with another document.
    pub can_stay: bool,
    /// WebKit has begun to load it.
    pub begun: bool,
    /// Not known for `back` and `forward`.
    pub address: Option<WebAddress>,
}

pub struct Page {
    pub session: SessionId,
    pub view: Retained<PageView>,
    pub frames: RefCell<Frames>,
    /// The last new window: how much input there was then, and when it was.
    pub last_window: Cell<Option<(u64, Instant)>>,
    pub opened_by_page: bool,
    /// The last load that the browser itself started, until it ends.
    pub requested: RefCell<Option<Requested>>,
    /// The last address of the load that is under way. A redirect comes from there.
    pub on_the_way: RefCell<Option<WebAddress>>,
    /// Since when the page may go to another one, until WebKit says that this has begun.
    pub leaving: Cell<Option<Instant>>,
    /// The document on screen has not answered for a while.
    pub unconfirmed: Cell<bool>,
    /// How many loads have started.
    pub loads: Cell<u64>,
    /// How many documents have been on screen. Tells old answers from new ones.
    pub commits: Cell<u64>,
    /// The address of the document on screen, as told by the document itself.
    pub address: RefCell<Option<WebAddress>>,
    /// The tracker list is on this page now.
    pub guarded: Cell<bool>,
    /// The names on the tracker list that the document on screen tried to load.
    pub blocked: RefCell<Vec<&'static str>>,
    /// The click or key press, counted from 1, after which the page last started something,
    /// and the one for which it last saved a file.
    asked: Cell<u64>,
    saved: Cell<u64>,
    delegate: Retained<Delegate>,
    pub scripts: Retained<WKUserContentController>,
    preferences: Retained<WKPreferences>,
}

impl Page {
    /// `configuration` comes from [`configuration`], or from WebKit for a window
    /// that another page opens. Then it holds the store of that page's session and
    /// the link between both pages.
    pub fn new(
        session: SessionId,
        configuration: &WKWebViewConfiguration,
        world: &WKContentWorld,
        delegate: Retained<Delegate>,
        opened_by_page: bool,
        in_window: bool,
        mtm: MainThreadMarker,
    ) -> Self {
        // SAFETY: Plain constructors and setters of WebKit's configuration objects, on the
        // main thread. The script handler is removed again in `Drop`.
        let (scripts, preferences) = unsafe {
            // Each page has its own, also if WebKit gave us a copy of the opener's
            // configuration. Otherwise the messages of one page would reach the other.
            let scripts = WKUserContentController::new(mtm);
            configuration.setUserContentController(&scripts);
            // These stay the opener's. With others, WebKit crashes when a page opens a window
            // for `about:blank`.
            let preferences = configuration.preferences();
            // Windows may open only after the user does something.
            preferences.setJavaScriptCanOpenWindowsAutomatically(false);
            // A full-screen page can draw a false address bar. See `allow_full_screen`.
            preferences.setElementFullscreenEnabled(in_window);
            scripts.addScriptMessageHandler_contentWorld_name(
                ProtocolObject::from_ref(&*delegate),
                world,
                &NSString::from_str(MESSAGE_NAME),
            );
            (scripts, preferences)
        };

        let view = PageView::new(configuration, mtm);
        view.set_delegate(delegate.clone());
        // SAFETY: On the main thread. The observers are removed in `Drop`, while both objects are alive.
        unsafe {
            // For this, WebKit takes a picture of each page that the user leaves. That is slow,
            // and nobody swipes where there is no window.
            view.setAllowsBackForwardNavigationGestures(in_window);
            view.setAllowsMagnification(true);
            // A preview would load a page outside our tabs.
            view.setAllowsLinkPreview(false);
            view.setInspectable(crate::engine::DEVELOPER_TOOLS);
            for key in OBSERVED {
                view.addObserver_forKeyPath_options_context(
                    &delegate,
                    &NSString::from_str(key),
                    NSKeyValueObservingOptions::empty(),
                    std::ptr::null_mut(),
                );
            }
        }
        Self {
            session,
            view,
            frames: RefCell::default(),
            last_window: Cell::new(None),
            opened_by_page,
            requested: RefCell::default(),
            on_the_way: RefCell::default(),
            leaving: Cell::new(None),
            unconfirmed: Cell::new(false),
            loads: Cell::new(0),
            commits: Cell::new(0),
            address: RefCell::default(),
            guarded: Cell::new(false),
            blocked: RefCell::default(),
            // A page opens a window only after a click, and that can lead to a file.
            asked: Cell::new(opened_by_page.into()),
            saved: Cell::new(0),
            delegate,
            scripts,
            preferences,
        }
    }

    /// Turns video call connections (WebRTC) on or off for the documents that come from now
    /// on. `calls.js` does the same, but WebKit runs no script in the first, empty document
    /// of a frame, and the page can take what it needs from there. This setting is private.
    pub fn allow_calls(&self, allow: bool) {
        if self.preferences.respondsToSelector(sel!(_setPeerConnectionEnabled:)) {
            let key = NSString::from_str("peerConnectionEnabled");
            // SAFETY: On the main thread. The setting exists, and it takes a number object.
            let _: () = unsafe {
                msg_send![&self.preferences, setValue: &*NSNumber::new_bool(allow), forKey: &*key]
            };
        }
    }

    /// A page that comes back from memory has missed the last changes of the settings. WebKit
    /// sends all of them again when one changes, so this changes a harmless one twice.
    pub fn repeat_settings(&self) {
        // SAFETY: Plain getters and setters, on the main thread.
        unsafe {
            let now = self.preferences.tabFocusesLinks();
            self.preferences.setTabFocusesLinks(!now);
            self.preferences.setTabFocusesLinks(now);
        }
    }

    /// Our scripts for every document that loads from now on. `agent.js` runs in the isolated
    /// `world`. `calls.js` runs where the page's own scripts run, to take something away
    /// from them. It needs the sites that may keep it.
    pub fn set_scripts(&self, world: &WKContentWorld, calls: &[String]) {
        let mtm = self.view.mtm();
        let calls = format!("{}({})", include_str!("calls.js"), json!(calls));
        // SAFETY: Plain constructors and setters, on the main thread.
        unsafe {
            self.scripts.removeAllUserScripts();
            let pages = WKContentWorld::pageWorld(mtm);
            for (source, world) in [(include_str!("agent.js"), world), (&calls, &pages)] {
                let script =
                    WKUserScript::initWithSource_injectionTime_forMainFrameOnly_inContentWorld(
                        WKUserScript::alloc(mtm),
                        &NSString::from_str(source),
                        WKUserScriptInjectionTime::AtDocumentStart,
                        false,
                        world,
                    );
                self.scripts.addUserScript(&script);
            }
        }
    }
}

/// The settings of a page that the browser itself opens.
pub fn configuration(
    store: &WKWebsiteDataStore,
    mtm: MainThreadMarker,
) -> Retained<WKWebViewConfiguration> {
    // SAFETY: Plain constructors, getters and setters of WebKit's configuration objects, on
    // the main thread.
    unsafe {
        let configuration = WKWebViewConfiguration::new(mtm);
        configuration.setWebsiteDataStore(store);
        configuration.setApplicationNameForUserAgent(Some(&NSString::from_str(&safari_name())));

        let page = configuration.defaultWebpagePreferences();
        // Asks sites not to sell or share data (GPC). New in macOS 27, and the bindings do
        // not have it yet.
        let _: () = msg_send![&page, setGlobalPrivacyControlEnabled: true];
        configuration
    }
}

impl Page {
    /// Remembers a load that the browser started.
    pub fn request(
        &self,
        navigation: Option<Retained<WKNavigation>>,
        address: Option<WebAddress>,
        can_stay: bool,
    ) {
        *self.requested.borrow_mut() =
            navigation.map(|navigation| Requested { navigation, can_stay, begun: false, address });
    }

    /// True if this is the last load that the browser started. Then it has ended.
    pub fn end_request(&self, navigation: Option<&WKNavigation>) -> bool {
        let mut requested = self.requested.borrow_mut();
        let ended = matches!((navigation, &*requested),
            (Some(a), Some(b)) if std::ptr::eq(a, &*b.navigation));
        if ended {
            *requested = None;
        }
        ended
    }

    /// How close to the user the one who wants this navigation is. `None` if it is the
    /// user, who may open everything.
    ///
    /// WebKit does not tell a redirect of the user's load from a navigation that the page
    /// on screen starts meanwhile: both name that page as their source. So both get only
    /// the rights of that page. The window code can load the address again in a new
    /// page, where nobody else can start anything.
    pub fn reach_of(&self, request: &NavigationRequest) -> Option<Reach> {
        let requested = self.requested.borrow();
        let new = requested.as_ref().filter(|load| request.main_frame && !load.begun);
        let to = WebAddress::parse(request.address.raw()).ok();
        // For the history we do not know the address, but it was allowed when it was new.
        let history =
            matches!(request.cause, NavigationCause::BackForward | NavigationCause::Reload);
        if new.is_some_and(|load| load.address.as_ref().map_or(history, |a| to.as_ref() == Some(a)))
        {
            return None;
        }
        let before = self.on_the_way.borrow().as_ref().map(WebAddress::reach);
        let before = before.filter(|_| request.main_frame);
        if history {
            // A page may go back or reload by itself, but the server can then send it
            // somewhere else.
            return before;
        }
        if request.from.is_none() && self.commits.get() == 0 && !self.opened_by_page {
            // Nothing is on screen, so this can only be a redirect.
            return Some(before.unwrap_or(Reach::Public));
        }
        // A document without a site of its own, like one in a sandbox, counts as the page.
        let on_screen = || self.address.borrow().as_ref().map(WebAddress::reach);
        let from = request.from.as_ref().map(WebAddress::reach).or_else(on_screen);
        let from = from.unwrap_or(Reach::Public);
        Some(before.map_or(from, |before| from.min(before)))
    }

    /// One window for each click or key press. VoiceOver and the assistant can click without
    /// either, so a window is also fine if the last one was 2 seconds ago: for WebKit, a click
    /// counts for 1 second at most, and it has already refused windows that nobody asked for.
    pub fn may_open_window(&self) -> bool {
        let (inputs, now) = (self.view.inputs(), Instant::now());
        let allowed = self
            .last_window
            .get()
            .is_none_or(|(before, at)| before != inputs || now - at > Duration::from_secs(2));
        if allowed {
            self.last_window.set(Some((inputs, now)));
        }
        allowed
    }
}

impl Page {
    /// The page starts something. If the user did something here just before, it is for that.
    pub fn note_start(&self) {
        if self.view.was_just_used() {
            self.asked.set(self.view.inputs() + 1);
        }
    }

    /// One file for each click or key press. The server may take its time to answer. An
    /// `answer` to a load that the user started in the browser itself may always be a file.
    pub fn may_save(&self, answer: bool) -> bool {
        let asked = self.asked.get();
        let by_user = || self.requested.borrow().as_ref().is_some_and(|load| load.begun);
        self.saved.replace(asked) < asked || (answer && by_user())
    }
}

impl Drop for Page {
    fn drop(&mut self) {
        // The delegate stays. It refuses everything for a page that the engine does not know.
        // SAFETY: On the main thread. Each observer was added exactly once in `new`.
        unsafe {
            for key in OBSERVED {
                self.view.removeObserver_forKeyPath(&self.delegate, &NSString::from_str(key));
            }
            self.view.stopLoading();
            self.scripts.removeAllScriptMessageHandlers();
            self.scripts.removeAllUserScripts();
        }
        self.view.removeFromSuperview();
    }
}

/// Sites send old or broken pages to a WebKit browser that they do not know, so
/// we add the same words as Safari on this Mac. This also avoids standing out.
fn safari_name() -> String {
    let version = NSProcessInfo::processInfo().operatingSystemVersion();
    format!("Version/{}.{} Safari/605.1.15", version.majorVersion, version.minorVersion)
}

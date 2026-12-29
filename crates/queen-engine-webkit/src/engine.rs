// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The implementation of `queen_engine::Engine`.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::ffi::CString;
use std::path::PathBuf;
use std::ptr::NonNull;
use std::rc::{Rc, Weak};
use std::time::{Duration, Instant};

use block2::RcBlock;
use objc2::rc::Retained;
use objc2::{DefinedClass, MainThreadMarker, Message};
use objc2_app_kit::NSView;
use objc2_foundation::{NSError, NSString, NSURL, NSURLRequest};
use objc2_web_kit::{
    WKContentRuleList, WKContentWorld, WKDownload, WKFindConfiguration, WKFindResult, WKFrameInfo,
    WKNavigation, WKWebView, WKWebViewConfiguration, WKWebsiteDataStore,
};
use queen_engine::*;

use crate::delegate::Delegate;
use crate::download::Downloads;
use crate::frames::Frame;
use crate::native::after;
use crate::page::{self, Page};
use crate::pending::{PendingChooser, PendingDialog};
use crate::reply::Once;
use crate::session::Proxy;
use crate::{block, elements, input, print, script, session, snapshot, trackers};

/// How long the page on screen may delay a load that the user started.
const BEGIN_LIMIT: Duration = Duration::from_secs(2);

/// How long `LoadFinished` waits for the address of the document.
const ADDRESS_LIMIT: Duration = Duration::from_secs(5);
/// After this, a document that has not told its address counts as unconfirmed.
const CONFIRM_LIMIT: Duration = Duration::from_millis(500);

/// Only debug builds let Safari's Web Inspector attach to a page.
pub const DEVELOPER_TOOLS: bool = cfg!(debug_assertions);

const ELEMENT_LIMIT: Duration = Duration::from_secs(5);
const FIND_LIMIT: Duration = Duration::from_secs(5);

/// A page can invent hosts without end, so the count of blocked trackers stops here.
const MAX_BLOCKED: usize = 1000;

type Policy = dyn Fn(&NavigationRequest) -> NavigationDecision;
type OnFullScreen = Rc<dyn Fn(PageId)>;

/// System WebKit behind the engine interface.
pub struct WebKitEngine(Rc<Inner>);

struct Session {
    store: Retained<WKWebsiteDataStore>,
    name: Option<SessionName>,
}

pub struct Inner {
    this: Weak<Inner>,
    mtm: MainThreadMarker,
    world: Retained<WKContentWorld>,
    blocked: Retained<WKContentRuleList>,
    /// Missing until WebKit has compiled it.
    trackers: RefCell<Option<Retained<WKContentRuleList>>>,
    exceptions: RefCell<Exceptions>,
    pub downloads: Downloads,
    next_id: Cell<u64>,
    handler: RefCell<Rc<dyn Fn(Event)>>,
    policy: RefCell<Rc<Policy>>,
    /// Hears of every change if pages may fill the screen.
    on_full_screen: RefCell<Option<OnFullScreen>>,
    // Dialogs and choosers come before the pages, so that they are answered first
    // when the engine is dropped.
    dialogs: RefCell<HashMap<DialogId, (PageId, PendingDialog)>>,
    choosers: RefCell<HashMap<FileChooserId, (PageId, PendingChooser)>>,
    pages: RefCell<HashMap<PageId, Rc<Page>>>,
    sessions: RefCell<HashMap<SessionId, Session>>,
    proxy: RefCell<Option<Proxy>>,
}

impl WebKitEngine {
    pub fn new(mtm: MainThreadMarker) -> Self {
        // SAFETY: On the main thread, with a valid name.
        let world = unsafe { WKContentWorld::worldWithName(&NSString::from_str("queen"), mtm) };
        let engine = Self(Rc::new_cyclic(|this| Inner {
            this: this.clone(),
            mtm,
            world,
            blocked: block::local_network(mtm),
            trackers: RefCell::default(),
            exceptions: RefCell::default(),
            downloads: Downloads::default(),
            next_id: Cell::new(1),
            handler: RefCell::new(Rc::new(|_| {})),
            policy: RefCell::new(Rc::new(|_| NavigationDecision::Allow)),
            on_full_screen: RefCell::default(),
            dialogs: RefCell::default(),
            choosers: RefCell::default(),
            pages: RefCell::default(),
            sessions: RefCell::default(),
            proxy: RefCell::default(),
        }));
        let weak = engine.0.this.clone();
        trackers::when_ready(mtm, move |list| {
            let Some(engine) = weak.upgrade() else { return };
            *engine.trackers.borrow_mut() = list.map(|list| list.retain());
            for page in engine.pages.borrow().values() {
                engine.guard(page, page.address.borrow().as_ref());
            }
            // Now `blocks_trackers` has another answer.
            let pages: Vec<_> = engine.pages.borrow().keys().copied().collect();
            pages.into_iter().for_each(|page| engine.emit(Event::StateChanged { page }));
        });
        engine
    }

    /// Waits until trackers are blocked. That takes some seconds after the list has changed,
    /// and no time after that. False if there is no list.
    pub fn wait_for_trackers(&self) -> bool {
        trackers::wait()
    }

    /// Loads all pages through an HTTP proxy, also in sessions that open later. If it does not
    /// answer, nothing loads. False if macOS does not accept the address.
    pub fn use_proxy(&self, host: &str, port: u16) -> bool {
        let (host, port) = (CString::new(host), CString::new(port.to_string()));
        let proxy = host.ok().zip(port.ok()).and_then(|(host, port)| session::proxy(&host, &port));
        let Some(proxy) = proxy else { return false };
        for session in self.0.sessions.borrow().values() {
            session::use_proxy(&session.store, &proxy);
        }
        *self.0.proxy.borrow_mut() = Some(proxy);
        true
    }

    /// Lets pages that open from now on fill the screen after the user did something. The caller
    /// must tell the user which site it is, because such a page can draw a false address bar.
    /// `changed` is called when it begins and ends.
    pub fn allow_full_screen(&self, changed: impl Fn(PageId) + 'static) {
        *self.0.on_full_screen.borrow_mut() = Some(Rc::new(changed));
    }

    /// True from the moment when it begins until it begins to end.
    pub fn is_full_screen(&self, page: PageId) -> bool {
        self.0.page(page).is_ok_and(|page| page.view.is_full_screen())
    }

    /// True when it has also ended on screen.
    pub fn is_full_screen_over(&self, page: PageId) -> bool {
        self.0.page(page).is_ok_and(|page| page.view.is_full_screen_over())
    }

    pub fn leave_full_screen(&self, page: PageId) {
        if let Ok(page) = self.0.page(page) {
            page.view.leave_full_screen();
        }
    }

    /// The native view of a page. Only the window code needs this, to put the
    /// page on screen. The view stays owned by the engine.
    pub fn view(&self, page: PageId) -> Result<Retained<NSView>> {
        let page = self.0.page(page)?;
        Ok(Retained::into_super(Retained::into_super(page.view.clone())))
    }
}

// Called by the delegate and by the `Engine` methods below. No `RefCell` stays
// borrowed while an event handler, a policy or WebKit runs, because each of them
// can call back into the engine.
impl Inner {
    fn next(&self) -> u64 {
        let id = self.next_id.get();
        self.next_id.set(id + 1);
        id
    }

    fn page(&self, id: PageId) -> Result<Rc<Page>> {
        self.pages.borrow().get(&id).cloned().ok_or(EngineError::NoSuchPage)
    }

    pub fn emit(&self, event: Event) {
        let handler = self.handler.borrow().clone();
        handler(event);
    }

    /// The address rule first, then the policy of the host application.
    pub fn allows(&self, request: NavigationRequest, download: bool, new_window: bool) -> bool {
        let page = request.page;
        // A closed page can still try something for a moment.
        let Ok(from) = self.page(page) else { return false };
        let raw = request.address.raw();
        let mut decision = check_address(raw);
        let to = WebAddress::parse(raw).ok();
        if let (Some(to), Some(reach)) = (&to, from.reach_of(&request)) {
            decision = check_reach(reach, to);
        }
        // Many sites make a file in the page itself. It can be saved, but never shown.
        if download && ["blob:", "data:"].iter().any(|scheme| raw.starts_with(scheme)) {
            decision = NavigationDecision::Allow;
        }
        if decision == NavigationDecision::Allow {
            let policy = self.policy.borrow().clone();
            decision = policy(&request);
        }
        let NavigationDecision::Block(reason) = decision else {
            from.note_start();
            if download {
                return self.may_save(page, request.address, None, request.main_frame);
            }
            if request.main_frame && !new_window {
                // The next document can get its own process, with the settings of this moment.
                self.guard_calls(&from, to.as_ref());
                if request.cause == NavigationCause::BackForward {
                    // A page that WebKit kept in memory comes back without a response.
                    self.guard(&from, to.as_ref());
                }
                self.expect_leaving(page, &from, to.as_ref());
                *from.on_the_way.borrow_mut() = to;
            }
            return true;
        };
        self.emit(Event::NavigationBlocked {
            page,
            address: request.address,
            main_frame: request.main_frame,
            reason,
        });
        false
    }

    /// WebKit tells that a load has begun only some time after we have allowed it. For another
    /// site, it needs a new process first. Meanwhile the page on screen is not the last one.
    fn expect_leaving(&self, id: PageId, page: &Page, to: Option<&WebAddress>) {
        let stays = |to: &WebAddress| {
            let now = page.address.borrow();
            to.has_fragment() && now.as_ref().is_some_and(|now| now.same_document(to))
        };
        if to.is_some_and(stays) || page.leaving.get().is_some() {
            return;
        }
        let start = Some(Instant::now());
        page.leaving.set(start);
        let weak = self.this.clone();
        after(BEGIN_LIMIT, move || {
            let Some(engine) = weak.upgrade() else { return };
            let Ok(page) = engine.page(id) else { return };
            // SAFETY: A plain getter, on the main thread.
            if page.leaving.get() != start || unsafe { page.view.isLoading() } {
                return;
            }
            // The page has stopped it, and WebKit does not report that.
            let message = "the page did not go on".into();
            engine.failed(id, None, false, LoadError { kind: LoadErrorKind::Cancelled, message });
        });
    }

    /// If this file may be saved. Otherwise it tells the host application.
    pub fn may_save(
        &self,
        id: PageId,
        address: Untrusted<String>,
        file_name: Option<Untrusted<String>>,
        main_frame: bool,
    ) -> bool {
        let Ok(page) = self.page(id) else { return false };
        // Only a server suggests a name. Without one, a link in the page wants to save a file.
        let answer = main_frame && file_name.is_some();
        if self.downloads.folder.borrow().is_some() && page.may_save(answer) {
            return true;
        }
        let expected = main_frame || page.view.was_just_used();
        self.emit(Event::DownloadBlocked { page: id, address, file_name, expected });
        false
    }

    pub fn save(&self, page: PageId, download: &WKDownload) {
        self.downloads.start(self.this.clone(), page, download);
    }

    /// A document from this address is about to replace the one on screen.
    pub fn arrives(&self, id: PageId, address: &str) {
        if let Ok(page) = self.page(id) {
            self.guard(&page, WebAddress::parse(address).ok().as_ref());
        }
    }

    /// Allows video calls if the user wants them on the site at `address`. A window shares
    /// this with the page that opened it, so the last load in one of the two decides. A page
    /// that is already there keeps what it has.
    fn guard_calls(&self, page: &Page, address: Option<&WebAddress>) {
        let sites = &self.exceptions.borrow().calls;
        // `about:blank` belongs to the site that opened it.
        if !address.is_some_and(WebAddress::is_blank) {
            page.allow_calls(address.is_some_and(|address| address.is_covered_by(sites)));
        }
    }

    /// Puts the tracker list on a page, or takes it off if the user wants no blocking on the
    /// site at `address`.
    fn guard(&self, page: &Page, address: Option<&WebAddress>) {
        let list = self.trackers.borrow();
        let Some(list) = &*list else { return };
        let sites = &self.exceptions.borrow().trackers;
        let on = !address.is_some_and(|address| address.is_covered_by(sites));
        if page.guarded.replace(on) == on {
            return;
        }
        // SAFETY: Plain setters, on the main thread.
        unsafe {
            if on {
                page.scripts.addContentRuleList(list);
            } else {
                page.scripts.removeContentRuleList(list);
            }
        }
    }

    /// An element could not load something from `host`. If that is a tracker on our list, it
    /// was blocked.
    pub fn element_failed(&self, id: PageId, main: bool, document: String, host: &str) {
        let Some(tracker) = trackers::find(host) else { return };
        let count = move |engine: &Self, page: &Page| {
            // WebKit blocks nothing in the pages of the tracker's own site.
            let site = tracker.rmatch_indices('.').nth(1).map_or(0, |(dot, _)| dot + 1);
            let site = [tracker[site..].to_owned()];
            let own = page.address.borrow().as_ref().is_some_and(|a| a.is_covered_by(&site));
            let mut blocked = page.blocked.borrow_mut();
            let known = blocked.contains(&tracker) || blocked.len() >= MAX_BLOCKED;
            if page.guarded.get() && !own && !known {
                blocked.push(tracker);
                drop(blocked);
                engine.emit(Event::StateChanged { page: id });
            }
        };
        if main {
            // As in `frame_added`: the message can come from a document that is gone.
            return self.ask_document(id, move |engine, page, on_screen| {
                if on_screen == document {
                    count(engine, page);
                }
            });
        }
        if let Ok(page) = self.page(id)
            && page.frames.borrow().has(&document)
        {
            count(self, &page);
        }
    }

    pub fn failed(
        &self,
        id: PageId,
        navigation: Option<&WKNavigation>,
        committed: bool,
        error: LoadError,
    ) {
        let Ok(page) = self.page(id) else { return };
        let requested = page.end_request(navigation);
        // If the page on screen did not load to its end, the reason can be that the next one is
        // on its way.
        if !committed {
            *page.on_the_way.borrow_mut() = None;
            page.leaving.set(None);
            self.guard(&page, page.address.borrow().as_ref());
            self.guard_calls(&page, page.address.borrow().as_ref());
        }
        self.emit(Event::LoadFailed { page: id, committed, requested, error });
    }

    /// WebKit does not tell us when a load needed no new document. We see only that
    /// nothing is loading any more. If the load failed, that is reported right after
    /// this, so we look again a moment later.
    fn look_for_quiet_end(&self, id: PageId) {
        let ended = move |engine: &Self| {
            let page = engine.page(id).ok()?;
            // SAFETY: A plain getter, on the main thread.
            let loading = unsafe { page.view.isLoading() };
            let requested = page.requested.borrow().clone();
            requested.filter(|requested| requested.can_stay && !loading)
        };
        let Some(before) = ended(self) else { return };
        let weak = self.this.clone();
        after(Duration::ZERO, move || {
            let Some(engine) = weak.upgrade() else { return };
            if ended(&engine).is_some_and(|now| now.navigation == before.navigation) {
                if let Ok(page) = engine.page(id) {
                    page.end_request(Some(&before.navigation));
                }
                engine.emit(Event::LoadedInPlace { page: id });
            }
        });
    }

    /// The page on screen can stop a load before it begins, or be too busy to let it
    /// begin. WebKit reports neither. This does not depend on the network: a load
    /// begins before anything is sent.
    fn expect_begin(&self, id: PageId, page: &Page) {
        let requested = page.requested.borrow().clone();
        // Without a page on screen, nothing can be in the way.
        let Some(requested) = requested.filter(|_| page.commits.get() > 0) else { return };
        let weak = self.this.clone();
        after(BEGIN_LIMIT, move || {
            let Some(engine) = weak.upgrade() else { return };
            let Ok(page) = engine.page(id) else { return };
            let waiting = page
                .requested
                .borrow()
                .as_ref()
                .is_some_and(|now| now.navigation == requested.navigation && !now.begun);
            if waiting {
                let message = "the page on screen did not let it begin".into();
                let error = LoadError { kind: LoadErrorKind::Cancelled, message };
                engine.failed(id, Some(&requested.navigation), false, error);
            }
        });
    }

    pub fn load_started(&self, id: PageId, navigation: Option<&WKNavigation>) {
        let Ok(page) = self.page(id) else { return };
        if let (Some(requested), Some(navigation)) = (&mut *page.requested.borrow_mut(), navigation)
            && std::ptr::eq(&*requested.navigation, navigation)
        {
            requested.begun = true;
        }
        page.leaving.set(None);
        page.loads.set(page.loads.get() + 1);
        self.emit(Event::LoadStarted { page: id });
    }

    /// A new document is on screen. We do not know its address yet, and show none.
    ///
    /// `WKWebView.URL` must not be used for this, nor the history list. Both can
    /// already name a newer load that has only been asked for, and then a page
    /// would get the name of another site. Only the document itself is right.
    pub fn committed(&self, id: PageId, navigation: Option<&WKNavigation>) {
        let Ok(page) = self.page(id) else { return };
        page.end_request(navigation);
        *page.on_the_way.borrow_mut() = None;
        page.leaving.set(None);
        page.view.leave_full_screen();
        if !self.exceptions.borrow().calls.is_empty() {
            page.repeat_settings();
        }
        page.commits.set(page.commits.get() + 1);
        page.frames.borrow_mut().clear();
        page.blocked.borrow_mut().clear();
        *page.address.borrow_mut() = None;
        page.unconfirmed.set(false);
        self.cancel_requests(id);
        self.warn_if_unconfirmed(id, page.commits.get());
        self.emit(Event::Committed { page: id });
    }

    /// The load is reported as finished only when the address is known, so that
    /// nobody has to handle "finished, but where?". If the document gives no answer
    /// in time, it is reported without an address.
    pub fn finished(&self, id: PageId) {
        let Ok(page) = self.page(id) else { return };
        if page.address.borrow().is_some() {
            return self.emit(Event::LoadFinished { page: id });
        }
        // A busy page may answer much later, so somebody must wait less long than we do.
        let (load, commit, told) =
            (page.loads.get(), page.commits.get(), Rc::new(Cell::new(false)));
        let tell = move |engine: &Self| {
            let Ok(page) = engine.page(id) else { return };
            // If another load has started, the end of that one is what matters now.
            let current = page.loads.get() == load && page.commits.get() == commit;
            if !told.replace(true) && current {
                engine.emit(Event::LoadFinished { page: id });
            }
        };
        let (weak, late) = (self.this.clone(), tell.clone());
        after(ADDRESS_LIMIT, move || {
            if let Some(engine) = weak.upgrade() {
                late(&engine);
            }
        });
        self.ask_document(id, move |engine, _, _| tell(engine));
    }

    /// Asks the document on screen for its address and number. The answer counts only
    /// if no other document has replaced it by then.
    fn ask_document(&self, id: PageId, then: impl FnOnce(&Self, &Page, &str) + 'static) {
        let Ok(page) = self.page(id) else { return };
        let (weak, commit) = (self.this.clone(), page.commits.get());
        let reply = Box::new(move |result: Result<String>| {
            let Some(engine) = weak.upgrade() else { return };
            let Ok(page) = engine.page(id) else { return };
            if page.commits.get() != commit {
                return;
            }
            let text = result.unwrap_or_default();
            let (document, address) = text.split_once(' ').unwrap_or_default();
            if let Ok(address) = WebAddress::parse(address) {
                engine.set_address(&page, id, address);
            }
            then(&engine, &page, document);
        });
        script::document(&page.view, &self.world, reply);
    }

    fn warn_if_unconfirmed(&self, id: PageId, commit: u64) {
        let weak = self.this.clone();
        after(CONFIRM_LIMIT, move || {
            let Some(engine) = weak.upgrade() else { return };
            let Ok(page) = engine.page(id) else { return };
            if page.commits.get() == commit && page.address.borrow().is_none() {
                page.unconfirmed.set(true);
                engine.emit(Event::StateChanged { page: id });
            }
        });
    }

    fn set_address(&self, page: &Page, id: PageId, address: WebAddress) {
        let changed = page.address.borrow().as_ref() != Some(&address);
        if changed {
            self.guard(page, Some(&address));
            *page.address.borrow_mut() = Some(address);
            page.unconfirmed.set(false);
            self.emit(Event::StateChanged { page: id });
        }
    }

    pub fn full_screen_changed(&self, id: PageId) {
        // A page can bring the assistant to press a button, but only the user may start this.
        if let Ok(page) = self.page(id)
            && page.view.ivars().by_assistant.get()
        {
            page.view.leave_full_screen();
        }
        let changed = self.on_full_screen.borrow().clone();
        if let Some(changed) = changed {
            changed(id);
        }
    }

    pub fn crashed(&self, id: PageId) {
        if let Ok(page) = self.page(id) {
            page.view.leave_full_screen();
            // WebKit does not tell us if it was the one who ended it.
            self.full_screen_changed(id);
            page.frames.borrow_mut().clear();
            self.cancel_requests(id);
            self.emit(Event::PageCrashed { page: id });
        }
    }

    /// The title, address, loading state or history changed.
    pub fn page_changed(&self, id: PageId, address: bool) {
        // A document can change its own address without a load. This is only a hint
        // to ask it: the address that WebKit reports here can be one that is still
        // loading.
        if address && self.page(id).is_ok_and(|page| page.commits.get() > 0) {
            self.ask_document(id, |_, _, _| {});
        }
        self.look_for_quiet_end(id);
        self.emit(Event::StateChanged { page: id });
    }

    pub fn frame_added(
        &self,
        id: PageId,
        info: Retained<WKFrameInfo>,
        main: bool,
        document: String,
        origin: Untrusted<String>,
    ) {
        if !main {
            return self.add_frame(id, info, main, document, origin);
        }
        // Another site has another process, so this message can be late and come from a
        // document that is gone. Only the document that is on screen now may be the
        // main frame, so we ask that one who it is.
        self.ask_document(id, move |engine, _, on_screen| {
            if on_screen == document {
                engine.add_frame(id, info, main, document, origin);
            }
        });
    }

    fn add_frame(
        &self,
        id: PageId,
        info: Retained<WKFrameInfo>,
        main: bool,
        document: String,
        origin: Untrusted<String>,
    ) {
        let Ok(page) = self.page(id) else { return };
        let frame = FrameId::from_raw(self.next());
        let added = page.frames.borrow_mut().add(Frame { id: frame, main, document, info });
        if added {
            self.emit(Event::FrameAdded { page: id, frame, origin, main });
        }
    }

    pub fn frame_removed(&self, id: PageId, document: &str) {
        let Ok(page) = self.page(id) else { return };
        let removed = page.frames.borrow_mut().remove(document);
        if let Some(frame) = removed {
            self.emit(Event::FrameRemoved { page: id, frame });
        }
    }

    fn add_page(
        &self,
        session: SessionId,
        configuration: &WKWebViewConfiguration,
        opened_by_page: bool,
    ) -> PageId {
        let id = PageId::from_raw(self.next());
        let delegate = Delegate::new(self.this.clone(), id, self.mtm);
        let in_window = self.on_full_screen.borrow().is_some();
        let (world, mtm) = (&self.world, self.mtm);
        let page =
            Page::new(session, configuration, world, delegate, opened_by_page, in_window, mtm);
        // SAFETY: On the main thread, before the page loads anything.
        unsafe { page.scripts.addContentRuleList(&self.blocked) };
        page.set_scripts(&self.world, &self.exceptions.borrow().calls);
        self.guard(&page, None);
        if !opened_by_page {
            self.guard_calls(&page, None);
        }
        self.pages.borrow_mut().insert(id, Rc::new(page));
        id
    }

    /// Makes the page for a window that `opener` opens. WebKit does the load, so that
    /// the server is told where it comes from, and forms keep their data.
    pub fn open_window(
        &self,
        opener: PageId,
        configuration: &WKWebViewConfiguration,
        address: String,
    ) -> Option<Retained<WKWebView>> {
        let page = self.page(opener).ok()?;
        // An empty address means `about:blank`, for example in `window.open()`.
        let address = if address.is_empty() { "about:blank".to_owned() } else { address };
        // `allows` was asked already, but this must hold also if WebKit skips that.
        if check_address(&address) != NavigationDecision::Allow || !page.may_open_window() {
            return None;
        }
        let opened = self.add_page(page.session, configuration, true);
        self.emit(Event::WindowOpened { page: opener, opened, address: Untrusted::new(address) });
        // The handler may have closed it already.
        let view = self.page(opened).ok()?.view.clone();
        Some(Retained::into_super(view))
    }

    pub fn open_dialog(
        &self,
        page: PageId,
        pending: PendingDialog,
        kind: DialogKind,
        message: Untrusted<String>,
        origin: Untrusted<String>,
        main_frame: bool,
    ) {
        if self.page(page).is_err() {
            return;
        }
        let dialog = DialogId::from_raw(self.next());
        self.dialogs.borrow_mut().insert(dialog, (page, pending));
        self.emit(Event::DialogOpened { page, dialog, kind, message, origin, main_frame });
    }

    pub fn open_chooser(
        &self,
        page: PageId,
        pending: PendingChooser,
        multiple: bool,
        directories: bool,
        origin: Untrusted<String>,
    ) {
        if self.page(page).is_err() {
            return;
        }
        let chooser = FileChooserId::from_raw(self.next());
        self.choosers.borrow_mut().insert(chooser, (page, pending));
        self.emit(Event::FileChooserOpened { page, chooser, multiple, directories, origin });
    }

    /// Dropping a pending dialog or chooser answers it with "cancel".
    fn cancel_requests(&self, id: PageId) {
        let dialogs: Vec<_> = self.dialogs.borrow_mut().extract_if(|_, v| v.0 == id).collect();
        let choosers: Vec<_> = self.choosers.borrow_mut().extract_if(|_, v| v.0 == id).collect();
        drop((dialogs, choosers));
    }

    fn script_in(
        &self,
        id: PageId,
        frame: FrameId,
        body: &str,
        limit: Duration,
        reply: Reply<String>,
    ) {
        let page = match self.page(id) {
            Ok(page) => page,
            Err(error) => return Once::new(reply).send_later(Err(error)),
        };
        let target = page.frames.borrow().get(frame).map(|f| (f.info.clone(), f.document.clone()));
        let Some((info, document)) = target else {
            return Once::new(reply).send_later(Err(EngineError::StaleFrame));
        };
        let target = script::Target {
            view: &page.view,
            world: &self.world,
            frame: &info,
            document: &document,
        };
        script::run(target, body, limit, reply);
    }
}

impl Engine for WebKitEngine {
    fn capabilities(&self) -> Capabilities {
        Capabilities {
            isolated_scripts: true,
            cross_site_frames: true,
            frame_positions: false,
            screenshots: true,
            trusted_input: true,
            background_input: false,
            downloads: false,
            page_change_events: false,
            request_control: RequestControl::Navigations,
            request_log: false,
            developer_tools: DEVELOPER_TOOLS,
        }
    }

    fn set_event_handler(&self, handler: Box<dyn Fn(Event)>) {
        *self.0.handler.borrow_mut() = Rc::from(handler);
    }

    fn set_navigation_policy(&self, policy: Box<Policy>) {
        *self.0.policy.borrow_mut() = Rc::from(policy);
    }

    fn open_session(&self, kind: SessionKind) -> Result<SessionId> {
        let id = SessionId::from_raw(self.0.next());
        let store = session::open_store(&kind, self.0.mtm);
        if let Some(proxy) = &*self.0.proxy.borrow() {
            session::use_proxy(&store, proxy);
        }
        let name = match kind {
            SessionKind::Temporary => None,
            SessionKind::Named(name) => Some(name),
        };
        self.0.sessions.borrow_mut().insert(id, Session { store, name });
        Ok(id)
    }

    fn close_session(&self, session: SessionId) -> Result<()> {
        if self.0.pages.borrow().values().any(|p| p.session == session) {
            return Err(EngineError::SessionInUse);
        }
        let closed = self.0.sessions.borrow_mut().remove(&session);
        closed.map(drop).ok_or(EngineError::NoSuchSession)
    }

    fn delete_session_data(&self, name: &SessionName, reply: Reply<()>) {
        let once = Once::new(reply);
        let open = self.0.sessions.borrow().values().any(|s| s.name.as_ref() == Some(name));
        if open {
            return once.send_later(Err(EngineError::SessionInUse));
        }
        let done = RcBlock::new(move |error: *mut NSError| {
            // SAFETY: WebKit passes null or a valid error that lives during this call.
            once.send_later(match unsafe { error.as_ref() } {
                None => Ok(()),
                Some(error) => Err(EngineError::Engine(error.localizedDescription().to_string())),
            });
        });
        // SAFETY: On the main thread, with a valid identifier. WebKit copies the block.
        unsafe {
            WKWebsiteDataStore::removeDataStoreForIdentifier_completionHandler(
                &session::store_id(name),
                &done,
                self.0.mtm,
            );
        }
    }

    fn open_page(&self, session: SessionId) -> Result<PageId> {
        let store = self.0.sessions.borrow().get(&session).map(|s| s.store.clone());
        let store = store.ok_or(EngineError::NoSuchSession)?;
        Ok(self.0.add_page(session, &page::configuration(&store, self.0.mtm), false))
    }

    fn close_page(&self, page: PageId) -> Result<()> {
        self.0.cancel_requests(page);
        let closed = self.0.pages.borrow_mut().remove(&page);
        closed.map(drop).ok_or(EngineError::NoSuchPage)
    }

    fn page_state(&self, page: PageId) -> Result<PageState> {
        let page = self.0.page(page)?;
        // SAFETY: Plain getters, on the main thread.
        let (title, loading, can_go_back, can_go_forward, secure) = unsafe {
            (
                page.view.title().map(|t| t.to_string()).unwrap_or_default(),
                page.view.isLoading(),
                page.view.canGoBack(),
                page.view.canGoForward(),
                page.view.hasOnlySecureContent(),
            )
        };
        Ok(PageState {
            session: page.session,
            encrypted: secure
                && page.address.borrow().as_ref().is_some_and(WebAddress::is_encrypted),
            unconfirmed: page.unconfirmed.get(),
            address: page.address.borrow().clone(),
            title: Untrusted::new(title),
            loading: loading || page.leaving.get().is_some(),
            can_go_back,
            can_go_forward,
            main_frame: page.frames.borrow().main(),
            blocked: page.blocked.borrow().iter().map(ToString::to_string).collect(),
        })
    }

    fn navigate(&self, id: PageId, address: &WebAddress) -> Result<()> {
        let page = self.0.page(id)?;
        let url = NSURL::URLWithString(&NSString::from_str(address.as_str()))
            .ok_or_else(|| EngineError::InvalidArgument("address".into()))?;
        let request = NSURLRequest::requestWithURL(&url);
        // SAFETY: On the main thread, with a valid request.
        let started = unsafe { page.view.loadRequest(&request) };
        // Only the part after `#` may be different.
        let can_stay = address.has_fragment()
            && page.address.borrow().as_ref().is_some_and(|now| now.same_document(address));
        page.request(started, Some(address.clone()), can_stay);
        self.0.expect_begin(id, &page);
        Ok(())
    }

    fn back(&self, page: PageId) -> Result<()> {
        let page = self.0.page(page)?;
        // SAFETY: On the main thread.
        let started = unsafe { page.view.goBack() }.ok_or(EngineError::NoHistory)?;
        page.request(Some(started), None, true);
        Ok(())
    }

    fn forward(&self, page: PageId) -> Result<()> {
        let page = self.0.page(page)?;
        // SAFETY: On the main thread.
        let started = unsafe { page.view.goForward() }.ok_or(EngineError::NoHistory)?;
        page.request(Some(started), None, true);
        Ok(())
    }

    fn reload(&self, page: PageId) -> Result<()> {
        let page = self.0.page(page)?;
        // SAFETY: On the main thread.
        let started = unsafe { page.view.reload() };
        page.request(started, None, false);
        Ok(())
    }

    fn stop(&self, page: PageId) -> Result<()> {
        let page = self.0.page(page)?;
        // SAFETY: On the main thread.
        unsafe { page.view.stopLoading() };
        Ok(())
    }

    fn frames(&self, page: PageId) -> Result<Vec<FrameId>> {
        Ok(self.0.page(page)?.frames.borrow().ids())
    }

    fn run_script(
        &self,
        page: PageId,
        frame: FrameId,
        body: &str,
        limit: Duration,
        reply: Reply<Untrusted<String>>,
    ) {
        let reply = Box::new(move |result: Result<String>| reply(result.map(Untrusted::new)));
        self.0.script_in(page, frame, body, limit, reply);
    }

    fn find_elements(
        &self,
        page: PageId,
        frame: FrameId,
        selector: &str,
        max: u32,
        reply: Reply<Vec<ElementInfo>>,
    ) {
        let body = elements::find_script(selector, max);
        let parse = Box::new(move |result: Result<String>| {
            reply(result.and_then(|json| elements::parse_found(page, frame, &json)));
        });
        self.0.script_in(page, frame, &body, ELEMENT_LIMIT, parse);
    }

    fn element_info(&self, element: ElementRef, reply: Reply<ElementInfo>) {
        let ElementRef { page, frame, number } = element;
        let parse = Box::new(move |result: Result<String>| {
            reply(
                result
                    .and_then(|json| elements::parse_one(page, frame, &json))
                    .and_then(|found| found.ok_or(EngineError::StaleElement)),
            );
        });
        let body = format!("return __queen.info({number});");
        self.0.script_in(page, frame, &body, ELEMENT_LIMIT, parse);
    }

    fn element_at(&self, page: PageId, at: Point, reply: Reply<Option<ElementInfo>>) {
        let main = self.0.page(page).map(|p| p.frames.borrow().main());
        let frame = match main {
            Ok(Some(frame)) if at.x.is_finite() && at.y.is_finite() => frame,
            Ok(Some(_)) => {
                let error = EngineError::InvalidArgument("point".into());
                return Once::new(reply).send_later(Err(error));
            }
            Ok(None) => return Once::new(reply).send_later(Err(EngineError::StaleFrame)),
            Err(error) => return Once::new(reply).send_later(Err(error)),
        };
        let parse = Box::new(move |result: Result<String>| {
            reply(result.and_then(|json| elements::parse_one(page, frame, &json)));
        });
        let body = format!("return __queen.at({}, {});", at.x, at.y);
        self.0.script_in(page, frame, &body, ELEMENT_LIMIT, parse);
    }

    fn screenshot(&self, page: PageId, area: Option<Rect>, limit: Duration, reply: Reply<Image>) {
        match self.0.page(page) {
            Ok(page) => snapshot::take(&page.view, area, limit, reply, self.0.mtm),
            Err(error) => Once::new(reply).send_later(Err(error)),
        }
    }

    fn send_input(&self, page: PageId, event: InputEvent) -> Result<()> {
        input::send(&self.0.page(page)?.view, &event)
    }

    fn answer_dialog(&self, dialog: DialogId, answer: DialogAnswer) -> Result<()> {
        let pending = self.0.dialogs.borrow_mut().remove(&dialog);
        let (_, pending) = pending.ok_or(EngineError::AlreadyAnswered)?;
        pending.answer(answer);
        Ok(())
    }

    fn answer_file_chooser(&self, chooser: FileChooserId, files: &[PathBuf]) -> Result<()> {
        // Checked first, so that the page still waits after a mistake.
        let url = |file: &PathBuf| NSURL::from_file_path(file).filter(|_| file.is_absolute());
        let files: Option<Vec<_>> = files.iter().map(url).collect();
        let files = files
            .ok_or_else(|| EngineError::InvalidArgument("a file needs its complete path".into()))?;
        let pending = self.0.choosers.borrow_mut().remove(&chooser);
        let (_, pending) = pending.ok_or(EngineError::AlreadyAnswered)?;
        pending.answer(&files);
        Ok(())
    }

    fn blocks_trackers(&self) -> Option<bool> {
        trackers::is_ready()
    }

    fn set_exceptions(&self, mut exceptions: Exceptions) {
        for name in exceptions.trackers.iter_mut().chain(&mut exceptions.calls) {
            if let Some((host, _port)) = name.rsplit_once(':') {
                *name = host.to_owned();
            }
        }
        *self.0.exceptions.borrow_mut() = exceptions;
        for page in self.0.pages.borrow().values() {
            page.set_scripts(&self.0.world, &self.0.exceptions.borrow().calls);
            self.0.guard(page, page.address.borrow().as_ref());
            self.0.guard_calls(page, page.address.borrow().as_ref());
        }
    }

    fn set_download_folder(&self, folder: Option<PathBuf>) {
        *self.0.downloads.folder.borrow_mut() = folder;
    }

    fn find_text(&self, page: PageId, text: &str, forward: bool, reply: Reply<bool>) {
        let page = match self.0.page(page) {
            Ok(page) => page,
            Err(error) => return Once::new(reply).send_later(Err(error)),
        };
        let once = Once::with_limit(reply, FIND_LIMIT);
        let done = RcBlock::new(move |result: NonNull<WKFindResult>| {
            // SAFETY: WebKit passes a valid object that lives during this call.
            once.send_later(Ok(unsafe { result.as_ref().matchFound() }));
        });
        // SAFETY: On the main thread, and WebKit copies the block.
        unsafe {
            let how = WKFindConfiguration::new(self.0.mtm);
            how.setBackwards(!forward);
            page.view.findString_withConfiguration_completionHandler(
                &NSString::from_str(text),
                Some(&how),
                &done,
            );
        }
    }

    fn set_zoom(&self, page: PageId, zoom: f64) -> Result<()> {
        let page = self.0.page(page)?;
        if !(0.25..=5.0).contains(&zoom) {
            return Err(EngineError::InvalidArgument("zoom".into()));
        }
        // SAFETY: A plain setter, on the main thread.
        unsafe { page.view.setPageZoom(zoom) };
        Ok(())
    }

    fn print(&self, page: PageId) -> Result<()> {
        let view = &self.0.page(page)?.view;
        if view.is_full_screen() {
            // The panel belongs on our window. The user can ask again there.
            view.leave_full_screen();
            return Ok(());
        }
        print::print(view)
    }

    fn download(&self, _page: PageId, _address: &WebAddress, _to: PathBuf, reply: Reply<()>) {
        Once::new(reply).send_later(Err(EngineError::Unsupported(Feature::Downloads)));
    }
}

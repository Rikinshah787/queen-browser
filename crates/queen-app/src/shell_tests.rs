// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Tests of `Shell` with a stand-in engine and window. The end-to-end test in
//! `tests/browser.rs` uses the real ones.

use std::collections::HashMap;
use std::time::Duration;

use queen_engine::*;

use super::*;

type Handler = Rc<dyn Fn(Event)>;

#[derive(Default)]
struct FakeEngine {
    next: Cell<u64>,
    pages: RefCell<HashMap<PageId, PageState>>,
    calls: RefCell<Vec<String>>,
    handler: RefCell<Option<Handler>>,
    /// Temporary sessions that are open. The normal one is not in this list.
    sessions: RefCell<Vec<SessionId>>,
    exceptions: RefCell<Exceptions>,
    blocks_trackers: Cell<Option<bool>>,
    downloads: RefCell<Option<PathBuf>>,
    /// Searches that wait for an answer.
    searches: RefCell<Vec<Reply<bool>>>,
}

impl FakeEngine {
    fn emit(&self, event: Event) {
        let handler = self.handler.borrow().clone();
        handler.expect("handler")(event);
    }

    fn finish(&self, page: PageId, address: &str, title: &str) {
        self.change(page, |state| {
            state.address = WebAddress::parse(address).ok();
            state.encrypted = address.starts_with("https");
            state.title = Untrusted::new(title.into());
            state.blocked.clear();
        });
        self.emit(Event::Committed { page });
        self.emit(Event::LoadFinished { page });
    }

    fn change(&self, page: PageId, f: impl FnOnce(&mut PageState)) {
        self.pages.borrow_mut().get_mut(&page).map(f);
    }

    fn answer_search(&self, found: bool) {
        let search = self.searches.borrow_mut().remove(0);
        search(Ok(found));
    }

    fn log(&self, call: String) -> Result<()> {
        self.calls.borrow_mut().push(call);
        Ok(())
    }
}

impl Engine for FakeEngine {
    fn capabilities(&self) -> Capabilities {
        unimplemented!()
    }
    fn set_event_handler(&self, handler: Box<dyn Fn(Event)>) {
        *self.handler.borrow_mut() = Some(Rc::from(handler));
    }
    fn set_navigation_policy(&self, _: Box<dyn Fn(&NavigationRequest) -> NavigationDecision>) {}
    fn open_session(&self, kind: SessionKind) -> Result<SessionId> {
        assert_eq!(kind, SessionKind::Temporary);
        self.next.set(self.next.get() + 100);
        let session = SessionId::from_raw(self.next.get());
        self.sessions.borrow_mut().push(session);
        Ok(session)
    }
    fn close_session(&self, session: SessionId) -> Result<()> {
        if self.pages.borrow().values().any(|page| page.session == session) {
            return Err(EngineError::SessionInUse);
        }
        self.sessions.borrow_mut().retain(|open| *open != session);
        Ok(())
    }
    fn delete_session_data(&self, _: &SessionName, _: Reply<()>) {}
    fn open_page(&self, session: SessionId) -> Result<PageId> {
        self.next.set(self.next.get() + 1);
        let page = PageId::from_raw(self.next.get());
        let state = PageState {
            session,
            address: None,
            encrypted: false,
            unconfirmed: false,
            title: Untrusted::new(String::new()),
            loading: false,
            can_go_back: false,
            can_go_forward: false,
            main_frame: None,
            blocked: Vec::new(),
        };
        self.pages.borrow_mut().insert(page, state);
        Ok(page)
    }
    fn close_page(&self, page: PageId) -> Result<()> {
        self.pages.borrow_mut().remove(&page).map(drop).ok_or(EngineError::NoSuchPage)
    }
    fn page_state(&self, page: PageId) -> Result<PageState> {
        self.pages.borrow().get(&page).cloned().ok_or(EngineError::NoSuchPage)
    }
    fn navigate(&self, page: PageId, address: &WebAddress) -> Result<()> {
        self.log(format!("open {} {}", page.raw(), address.as_str()))
    }
    fn back(&self, _: PageId) -> Result<()> {
        Err(EngineError::NoHistory)
    }
    fn forward(&self, _: PageId) -> Result<()> {
        Err(EngineError::NoHistory)
    }
    fn reload(&self, page: PageId) -> Result<()> {
        self.log(format!("reload {}", page.raw()))
    }
    fn stop(&self, page: PageId) -> Result<()> {
        self.log(format!("stop {}", page.raw()))
    }
    fn frames(&self, _: PageId) -> Result<Vec<FrameId>> {
        Ok(Vec::new())
    }
    /// The only script of the shell is the one for icons.
    fn run_script(
        &self,
        page: PageId,
        _: FrameId,
        _: &str,
        _: Duration,
        reply: Reply<Untrusted<String>>,
    ) {
        let address = self.page_state(page).ok().and_then(|state| state.address);
        let gone = address.is_some_and(|address| address.as_str().ends_with("/gone"));
        reply(if gone { Err(EngineError::StaleFrame) } else { Ok(text("[1,2,3]")) });
    }
    fn find_elements(&self, _: PageId, _: FrameId, _: &str, _: u32, _: Reply<Vec<ElementInfo>>) {}
    fn element_info(&self, _: ElementRef, _: Reply<ElementInfo>) {}
    fn element_at(&self, _: PageId, _: Point, _: Reply<Option<ElementInfo>>) {}
    fn screenshot(&self, _: PageId, _: Option<Rect>, _: Duration, _: Reply<Image>) {}
    fn send_input(&self, _: PageId, _: InputEvent) -> Result<()> {
        Ok(())
    }
    fn answer_dialog(&self, dialog: DialogId, answer: DialogAnswer) -> Result<()> {
        self.log(format!("dialog {} {answer:?}", dialog.raw()))
    }
    fn answer_file_chooser(&self, chooser: FileChooserId, files: &[PathBuf]) -> Result<()> {
        self.log(format!("files {} {}", chooser.raw(), files.len()))
    }
    fn download(&self, _: PageId, _: &WebAddress, _: PathBuf, _: Reply<()>) {}
    fn set_exceptions(&self, exceptions: Exceptions) {
        *self.exceptions.borrow_mut() = exceptions;
    }
    fn blocks_trackers(&self) -> Option<bool> {
        self.blocks_trackers.get()
    }
    fn set_download_folder(&self, folder: Option<PathBuf>) {
        *self.downloads.borrow_mut() = folder;
    }
    fn find_text(&self, page: PageId, text: &str, forward: bool, reply: Reply<bool>) {
        let _ = self.log(format!("find {} {text} {forward}", page.raw()));
        self.searches.borrow_mut().push(reply);
    }
    fn set_zoom(&self, page: PageId, zoom: f64) -> Result<()> {
        self.log(format!("zoom {} {zoom}", page.raw()))
    }
    fn print(&self, page: PageId) -> Result<()> {
        self.log(format!("print {}", page.raw()))
    }
}

#[derive(Default)]
struct FakeWindow {
    view: RefCell<ViewModel>,
    closed: Cell<bool>,
    choosers: Cell<u32>,
    /// What has the keyboard focus.
    focus: RefCell<String>,
    /// Files that were shown in the Finder.
    files: RefCell<Vec<PathBuf>>,
    /// What was drawn for the clipboard.
    copied: RefCell<Vec<String>>,
    icons: RefCell<Vec<String>>,
}

impl Window for FakeWindow {
    fn show(&self, view: &ViewModel) {
        *self.view.borrow_mut() = view.clone();
    }
    fn show_icon(&self, host: &str, dots: &[u8]) {
        self.icons.borrow_mut().push(format!("{host} {dots:?}"));
    }
    fn page_opened(&self, _: PageId) {}
    fn page_closing(&self, _: PageId) {}
    fn focus_address(&self) {
        *self.focus.borrow_mut() = "address".into();
    }
    fn focus_find(&self) {
        *self.focus.borrow_mut() = "find".into();
    }
    fn focus_page(&self, page: PageId) {
        *self.focus.borrow_mut() = format!("page {}", page.raw());
    }
    fn show_file(&self, file: &Path) {
        self.files.borrow_mut().push(file.to_owned());
    }
    fn copy_blocked(&self, site: &str, trackers: &[String]) -> bool {
        self.copied.borrow_mut().push(format!("{site}: {}", trackers.join(", ")));
        true
    }
    fn ask_to_clear_history(&self) {}
    fn choose_files(&self, _: FileChooserId, _: &str, _: bool, _: bool) {
        self.choosers.set(self.choosers.get() + 1);
    }
    fn close_file_chooser(&self) {}
    fn close(&self) {
        self.closed.set(true);
    }
}

struct Setup {
    engine: Rc<FakeEngine>,
    window: Rc<FakeWindow>,
    shell: Rc<Shell>,
}

fn start(addresses: &[&str]) -> Setup {
    start_in(None, Settings::default(), addresses)
}

/// With a folder, it is the normal session, which keeps things.
fn start_in(folder: Option<&Path>, settings: Settings, addresses: &[&str]) -> Setup {
    let (engine, window) = (Rc::<FakeEngine>::default(), Rc::<FakeWindow>::default());
    engine.blocks_trackers.set(Some(true));
    let shell = Shell::new(engine.clone(), window.clone(), SessionId::from_raw(1), settings);
    if let Some(folder) = folder {
        assert!(shell.keep_in(folder, Some("/downloads".into())).is_empty());
    }
    let addresses: Vec<_> = addresses.iter().filter_map(|a| WebAddress::parse(a).ok()).collect();
    shell.start(&addresses, None);
    Setup { engine, window, shell }
}

/// An empty folder that goes away after the test.
struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let folder = std::env::temp_dir().join(format!("queen-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&folder).expect("test folder");
        Self(folder)
    }
    fn read(&self, file: &str) -> String {
        crate::library::read(&self.0.join(file)).expect(file)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

impl Setup {
    fn view(&self) -> ViewModel {
        self.window.view.borrow().clone()
    }
    fn active(&self) -> u64 {
        self.view().tabs.iter().find(|t| t.active).map_or(0, |t| t.page.raw())
    }
    fn last_call(&self) -> String {
        self.engine.calls.borrow().last().cloned().unwrap_or_default()
    }
    fn message(&self) -> Option<String> {
        self.view().message.map(|message| message.text)
    }
    /// Uses the button of the message.
    fn click_message(&self) {
        let button = self.view().message.and_then(|message| message.button);
        self.shell.run(button.expect("a message with a button").1);
    }
    /// The addresses that are suggested for a text.
    fn typed(&self, text: &str) -> Vec<String> {
        self.shell.run(Command::TypeAddress(text.into()));
        let list = self.view().suggestions.expect("the user is typing").list;
        list.iter().map(|entry| entry.address.as_str().to_owned()).collect()
    }
    fn page(&self, index: usize) -> PageId {
        self.view().tabs[index].page
    }
}

const ONE: PageId = PageId::from_raw(1);
const TWO: PageId = PageId::from_raw(2);

fn text(text: &str) -> Untrusted<String> {
    Untrusted::new(text.into())
}

#[test]
fn one_tab_for_each_address_with_the_first_in_front() {
    let s = start(&["http://127.0.0.1:1/a", "https://b.test/"]);
    assert_eq!((s.view().tabs.len(), s.active()), (2, 1));
    assert_eq!(*s.engine.calls.borrow(), ["open 1 http://127.0.0.1:1/a", "open 2 https://b.test/"]);
}

#[test]
fn pages_wait_for_the_list_of_trackers() {
    let s = start(&[]);
    s.engine.blocks_trackers.set(None);
    s.shell.run(Command::SubmitAddress("https://a.test/".into()));
    let news = || s.engine.emit(Event::StateChanged { page: ONE });
    news();
    assert!(s.engine.calls.borrow().is_empty() && s.view().address == "https://a.test/");
    s.engine.blocks_trackers.set(Some(true));
    news();
    news();
    assert_eq!(*s.engine.calls.borrow(), ["open 1 https://a.test/"]);
    // The user does not want it any more.
    s.engine.blocks_trackers.set(None);
    s.shell.run(Command::SubmitAddress("https://b.test/".into()));
    s.shell.run(Command::Stop);
    s.engine.blocks_trackers.set(Some(true));
    news();
    assert_eq!(s.last_call(), "stop 1");
}

#[test]
fn links_of_other_programs_open_in_front() {
    let s = start(&[]);
    let link = |address| Command::OpenLink(WebAddress::parse(address).expect("address"));
    // The empty tab is enough for the first. The next one leaves the page alone.
    s.shell.run(link("https://a.test/"));
    s.shell.run(link("https://b.test/"));
    assert_eq!((s.view().tabs.len(), s.active()), (2, 2));
    // A private tab stays as it is, also an empty one.
    s.shell.run(Command::NewPrivateTab);
    s.shell.run(link("https://c.test/"));
    let private: Vec<_> = s.view().tabs.iter().map(|tab| tab.private).collect();
    assert_eq!(private, [false, false, true, false]);
    let opened = s.engine.calls.borrow().clone();
    assert!(opened.len() == 3 && opened[0].ends_with(" https://a.test/"), "{opened:?}");
    assert!(opened[2] == format!("open {} https://c.test/", s.active()), "{opened:?}");
}

#[test]
fn each_site_is_asked_once_for_its_icon() {
    let s = start(&["https://a.test/", "https://b.test/"]);
    s.shell.run(Command::NewPrivateTab);
    let load = |page, address| {
        s.engine.change(page, |state| state.main_frame = Some(FrameId::from_raw(1)));
        s.engine.finish(page, address, "");
    };
    load(ONE, "https://a.test/gone");
    load(ONE, "https://a.test/");
    load(ONE, "https://a.test/2");
    load(TWO, "https://b.test/");
    load(s.page(2), "https://private.test/");
    assert_eq!(*s.window.icons.borrow(), ["a.test [1, 2, 3]", "b.test [1, 2, 3]"]);
}

#[test]
fn host_label_follows_the_page_on_screen_not_the_request() {
    let s = start(&["https://evil.test/"]);
    s.engine.finish(ONE, "https://evil.test/", "x");
    s.shell.run(Command::SubmitAddress("https://bank.test/login".into()));
    let view = s.view();
    assert_eq!(view.address, "https://bank.test/login");
    assert_eq!(view.site.map(|site| site.host), Some("evil.test".into()));
    s.engine.finish(ONE, "https://bank.test/login", "x");
    assert_eq!(s.view().site.map(|site| site.host), Some("bank.test".into()));
}

#[test]
fn page_titles_are_cleaned() {
    let s = start(&["https://a.test/"]);
    s.engine.finish(ONE, "https://a.test/", "bank\u{202E}\n\n  moc");
    assert_eq!(s.view().tabs[0].title, "bank moc");
    s.engine.finish(ONE, "https://a.test/", "\u{200B}");
    assert_eq!(s.view().tabs[0].title, "a.test");
}

#[test]
fn refused_and_searched_text() {
    let s = start(&[]);
    s.shell.run(Command::SubmitAddress("javascript:alert(1)".into()));
    assert!(s.engine.calls.borrow().is_empty());
    assert!(s.message().is_some_and(|m| m.contains("javascript")));
    s.shell.run(Command::SubmitAddress("two words".into()));
    assert_eq!(s.last_call(), "open 1 https://duckduckgo.com/?q=two+words");
    assert_eq!(s.message(), None);
}

#[test]
fn reload_tries_a_failed_address_again() {
    let s = start(&["https://a.test/"]);
    let error = LoadError { kind: LoadErrorKind::HostNotFound, message: String::new() };
    s.engine.emit(Event::LoadFailed { page: ONE, committed: false, requested: true, error });
    assert_eq!(s.message(), Some("There is no site called a.test.".into()));
    s.click_message();
    assert_eq!(s.last_call(), "open 1 https://a.test/");
    s.engine.finish(ONE, "https://a.test/", "");
    s.shell.run(Command::Reload);
    assert_eq!(s.last_call(), "reload 1");
}

fn open_window(s: &Setup, page: PageId, address: &str) -> PageId {
    let session = s.engine.page_state(page).map_or(SessionId::from_raw(1), |state| state.session);
    let opened = s.engine.open_page(session).expect("page");
    s.engine.emit(Event::WindowOpened { page, opened, address: text(address) });
    opened
}

#[test]
fn new_windows_become_tabs() {
    let s = start(&["https://a.test/", "https://b.test/"]);
    let opened = open_window(&s, ONE, "https://c.test/");
    assert_eq!((s.view().tabs[1].page, s.active()), (opened, 3));
    // A tab in the background does not take over the window.
    open_window(&s, TWO, "https://d.test/");
    assert_eq!((s.view().tabs.len(), s.active()), (4, 3));
    // We never repeat the load: that would look like the user's own request.
    assert_eq!(s.engine.calls.borrow().len(), 2);
    s.shell.run(Command::Reload);
    assert_eq!(s.last_call(), "reload 3");
    // A window of a tab that is gone.
    s.shell.run(Command::CloseTab(TWO));
    let late = open_window(&s, TWO, "https://e.test/");
    assert!(s.engine.page_state(late).is_err());
}

#[test]
fn a_page_can_close_its_window_but_not_the_browser() {
    let s = start(&["https://a.test/", "https://b.test/"]);
    let opened = open_window(&s, ONE, "https://c.test/");
    s.engine.emit(Event::CloseRequested { page: opened });
    assert_eq!((s.view().tabs.len(), s.active()), (2, 1));
    let opened = open_window(&s, ONE, "https://c.test/");
    s.shell.run(Command::CloseTab(ONE));
    s.shell.run(Command::CloseTab(TWO));
    s.engine.emit(Event::CloseRequested { page: opened });
    assert_eq!((s.view().tabs.len(), s.window.closed.get()), (1, false));
    assert_eq!(s.view().tabs[0].title, "New tab");
}

/// A frame could ask for a password in the name of the page around it.
#[test]
fn frames_of_other_sites_cannot_ask() {
    let s = start(&["https://a.test/"]);
    let ask = |id, origin, main_frame| {
        s.engine.emit(Event::DialogOpened {
            page: ONE,
            dialog: DialogId::from_raw(id),
            kind: DialogKind::Prompt { default: text("") },
            message: text("Password?"),
            origin: text(origin),
            main_frame,
        });
        s.view().dialog.map(|dialog| dialog.id.raw())
    };
    // The engine does not know the address yet. Many pages ask while they load.
    assert_eq!(ask(1, "https://a.test", false), None);
    assert_eq!(s.last_call(), "dialog 1 Cancel");
    assert_eq!(ask(2, "https://a.test", true), Some(2));
    s.shell.run(Command::AnswerDialog(DialogId::from_raw(2), DialogAnswer::Accept));
    s.engine.finish(ONE, "https://a.test/page", "A");
    let others = ["https://b.test", "https://www.a.test", "http://a.test", "https://a.test:81", ""];
    for (id, origin) in (3..).zip(others) {
        assert_eq!(ask(id, origin, false), None, "{origin}");
        assert_eq!(s.last_call(), format!("dialog {id} Cancel"));
    }
    assert_eq!(ask(9, "https://a.test", false), Some(9));
}

#[test]
fn dialogs_stay_in_their_tab() {
    let s = start(&["https://a.test/", "https://b.test/"]);
    s.engine.emit(Event::DialogOpened {
        page: TWO,
        dialog: DialogId::from_raw(7),
        kind: DialogKind::Confirm,
        message: text("sure?"),
        origin: text("https://b.test"),
        main_frame: true,
    });
    assert_eq!(s.view().dialog, None);
    s.shell.run(Command::NextTab);
    assert_eq!(s.view().dialog.map(|d| (d.site, d.text)), Some(("b.test".into(), "sure?".into())));
    // An answer to a question that is not on screen does nothing.
    let answer = |id| Command::AnswerDialog(DialogId::from_raw(id), DialogAnswer::Accept);
    s.shell.run(answer(6));
    assert!(s.view().dialog.is_some());
    s.shell.run(answer(7));
    assert_eq!((s.last_call().as_str(), s.view().dialog), ("dialog 7 Accept", None));
}

#[test]
fn only_the_front_tab_may_ask_for_files() {
    let s = start(&["https://a.test/", "https://b.test/"]);
    let ask = |page, id| Event::FileChooserOpened {
        page,
        chooser: FileChooserId::from_raw(id),
        multiple: false,
        directories: false,
        origin: text("https://a.test"),
    };
    s.engine.emit(ask(TWO, 5));
    assert_eq!((s.last_call().as_str(), s.window.choosers.get()), ("files 5 0", 0));
    s.engine.emit(ask(ONE, 6));
    assert_eq!(s.window.choosers.get(), 1);
}

#[test]
fn closing_the_last_tab_closes_the_window() {
    let s = start(&["https://a.test/", "https://b.test/"]);
    s.shell.run(Command::CloseActiveTab);
    assert_eq!((s.active(), s.window.closed.get()), (2, false));
    s.shell.run(Command::CloseActiveTab);
    assert!(s.window.closed.get() && s.engine.pages.borrow().is_empty());
}

#[test]
fn late_events_of_a_closed_tab_are_ignored() {
    let s = start(&["https://a.test/", "https://b.test/"]);
    s.shell.run(Command::CloseTab(ONE));
    s.engine.emit(Event::PageCrashed { page: ONE });
    s.engine.emit(Event::StateChanged { page: ONE });
    assert_eq!((s.view().tabs.len(), s.message()), (1, None));
}

#[test]
fn escape_brings_back_the_address() {
    let s = start(&["https://a.test/"]);
    s.engine.finish(ONE, "https://a.test/", "");
    s.shell.run(Command::SubmitAddress("https://b.test/".into()));
    let version = s.view().address_version;
    s.shell.run(Command::CancelAddress);
    assert_eq!(s.view().address, "https://a.test/");
    assert!(s.view().address_version > version);
}

#[test]
fn an_address_that_is_still_loading_is_marked() {
    let s = start(&["https://a.test/"]);
    assert!(s.view().address_pending);
    s.engine.finish(ONE, "https://a.test/", "A");
    assert!(!s.view().address_pending);
    s.shell.run(Command::SubmitAddress("https://b.test/".into()));
    let view = s.view();
    assert_eq!((view.address.as_str(), view.address_pending), ("https://b.test/", true));
    assert_eq!(view.site.map(|site| site.host).as_deref(), Some("a.test"));
}

#[test]
fn a_new_tab_from_a_page_does_not_name_a_site_before_it_loads() {
    let s = start(&["https://a.test/"]);
    s.engine.finish(ONE, "https://a.test/", "A");
    let opened = open_window(&s, ONE, "https://bank.test/");
    let view = s.view();
    assert_eq!((view.tabs.len(), view.address.as_str(), view.site), (2, "", None));
    s.engine.finish(opened, "https://bank.test/", "Bank");
    assert_eq!(s.view().address, "https://bank.test/");
}

#[test]
fn a_page_whose_address_is_not_known_yet_has_none() {
    let s = start(&["https://a.test/"]);
    s.engine.finish(ONE, "https://a.test/", "A");
    // The next page has replaced it, but has not told its address.
    s.engine.finish(ONE, "", "");
    let view = s.view();
    assert_eq!((view.address.as_str(), view.site), ("", None));
}

#[test]
fn a_page_that_stops_the_users_load_is_replaced_first() {
    let s = start(&["https://evil.test/"]);
    s.engine.finish(ONE, "https://evil.test/", "");
    s.shell.run(Command::SubmitAddress("https://b.test/".into()));
    let error = LoadError { kind: LoadErrorKind::Cancelled, message: String::new() };
    let stopped = |requested| {
        let error = error.clone();
        s.engine.emit(Event::LoadFailed { page: ONE, committed: false, requested, error });
    };
    // A load that the user has already replaced does not matter.
    stopped(false);
    let count =
        |s: &Setup| s.engine.calls.borrow().iter().filter(|c| c.starts_with("open")).count();
    let opened = count(&s);
    // Once can be by chance.
    stopped(true);
    assert_eq!((count(&s), s.last_call().as_str()), (opened + 1, "open 1 https://b.test/"));
    // Then a new page takes over the tab.
    stopped(true);
    let new = s.view().tabs[0].page;
    assert!(new != ONE && s.view().tabs.len() == 1);
    assert_eq!(s.last_call(), format!("open {} https://b.test/", new.raw()));
    assert_eq!((s.view().address.as_str(), s.view().address_pending), ("https://b.test/", true));
    assert_eq!(s.view().site, None);
    s.engine.finish(new, "https://b.test/", "");
    assert_eq!((s.view().address.as_str(), s.view().address_pending), ("https://b.test/", false));
}

#[test]
fn a_load_that_the_user_stops_stays_stopped() {
    let s = start(&["https://a.test/"]);
    s.engine.finish(ONE, "https://a.test/", "");
    s.shell.run(Command::SubmitAddress("https://b.test/".into()));
    s.shell.run(Command::Stop);
    let error = LoadError { kind: LoadErrorKind::Cancelled, message: String::new() };
    s.engine.emit(Event::LoadFailed { page: ONE, committed: false, requested: true, error });
    assert_eq!((s.last_call().as_str(), s.view().address), ("stop 1", "https://a.test/".into()));
}

#[test]
fn long_hosts_keep_their_end() {
    let host = format!("bank.test.{}.evil.test", "a.".repeat(40));
    let site = view::site_name(&Untrusted::new(format!("https://{host}")));
    assert!(site.starts_with('…') && site.ends_with(".evil.test"), "{site}");
    assert_eq!(site.chars().count(), view::MAX_HOST + 1);
    assert_eq!(view::site_name(&text("https://a.test:81")), "a.test:81");
}

#[test]
fn a_refused_local_redirect_gets_one_new_page() {
    let s = start(&["https://evil.test/"]);
    s.engine.finish(ONE, "https://evil.test/", "");
    let refuse = |page, main_frame| {
        let address = text("http://127.0.0.1/chosen-by-the-page");
        let reason = BlockReason::LocalNetwork;
        s.engine.emit(Event::NavigationBlocked { page, address, main_frame, reason });
    };
    let fail = |page| {
        let error = LoadError { kind: LoadErrorKind::Refused, message: String::new() };
        s.engine.emit(Event::LoadFailed { page, committed: false, requested: true, error });
    };
    s.shell.run(Command::SubmitAddress("http://192.168.1.1/".into()));
    refuse(ONE, true);
    assert_eq!(s.message(), None);
    fail(ONE);
    let new = s.view().tabs[0].page;
    assert!(new != ONE && s.view().tabs.len() == 1);
    assert_eq!(s.last_call(), format!("open {} http://192.168.1.1/", new.raw()));
    assert_eq!(s.message(), None);
    // Only once.
    let calls = s.engine.calls.borrow().len();
    refuse(new, true);
    fail(new);
    assert_eq!(s.view().tabs[0].page, new);
    assert_eq!(s.engine.calls.borrow().len(), calls);
    assert!(s.message().is_some_and(|m| m.contains("your network")));

    // A public address that leads to a local one stays refused.
    s.engine.finish(new, "https://evil.test/", "");
    s.shell.run(Command::SubmitAddress("https://b.test/".into()));
    refuse(new, true);
    fail(new);
    assert_eq!(s.view().tabs[0].page, new);
    assert_eq!(s.last_call(), format!("open {} https://b.test/", new.raw()));
    assert!(s.message().is_some_and(|m| m.contains("your network")));
}

#[test]
fn only_an_empty_tab_of_the_user_shows_our_start_view() {
    let s = start(&[]);
    assert!(s.view().start && s.view().blank);
    assert_eq!(*s.window.focus.borrow(), "address");
    s.shell.run(Command::SubmitAddress("https://a.test/".into()));
    // Until the page comes, our background stays, and the user sees where it goes.
    let view = s.view();
    assert_eq!((view.start, view.blank, view.address.as_str()), (false, true, "https://a.test/"));
    assert_eq!(view.tabs[0].title, "a.test");
    s.engine.finish(ONE, "https://a.test/", "A");
    assert!(!s.view().start && !s.view().blank);
    // A page could draw in a window that it opened, or pretend to be our start view.
    let opened = open_window(&s, ONE, "about:blank");
    assert!(!s.view().start && !s.view().blank);
    s.engine.finish(opened, "about:blank", "");
    let view = s.view();
    assert_eq!((view.start, view.blank, view.address.as_str()), (false, false, "about:blank"));
    // Commands for a page do nothing without one.
    s.shell.run(Command::NewTab);
    let calls = s.engine.calls.borrow().len();
    for command in [Command::Print, Command::Find, Command::ZoomIn, Command::ToggleBookmark] {
        s.shell.run(command);
    }
    assert_eq!((s.engine.calls.borrow().len(), s.view().find), (calls, None));
}

#[test]
fn private_tabs_keep_nothing() {
    let folder = Folder::new("private");
    let settings = Settings { restore: true, ..Settings::default() };
    let s = start_in(Some(&folder.0), settings, &["https://a.test/"]);
    s.engine.finish(ONE, "https://a.test/", "Open");
    let recent = || s.view().recent.iter().map(|page| page.title.clone()).collect::<Vec<_>>();
    assert_eq!(recent(), ["Open"]);
    s.shell.run(Command::NewPrivateTab);
    assert!(recent().is_empty(), "history in a private tab");
    let (session, private) = (s.engine.sessions.borrow()[0], s.page(1));
    let of = |page| s.engine.page_state(page).expect("page").session;
    assert!(s.view().private && s.view().tabs[1].private && !s.view().tabs[0].private);
    assert_eq!((of(private), of(ONE)), (session, SessionId::from_raw(1)));
    assert!(s.typed("a.test").is_empty(), "history in a private tab");

    // All of them share one session, also windows of their pages.
    s.shell.run(Command::SubmitAddress("https://secret.test/".into()));
    s.engine.finish(private, "https://secret.test/", "Secret");
    let opened = open_window(&s, private, "https://secret.test/2");
    s.engine.finish(opened, "https://secret.test/2", "Secret 2");
    s.shell.run(Command::NewPrivateTab);
    assert!(s.view().tabs[1..].iter().all(|tab| tab.private && of(tab.page) == session));
    s.shell.run(Command::AllowTrackers(true));

    // A normal tab knows nothing about them.
    s.shell.run(Command::SelectTab(ONE));
    assert_eq!((s.typed("test"), s.view().private), (vec!["https://a.test/".into()], false));
    assert_eq!(recent(), ["Open"]);
    for page in [private, opened, s.page(3)] {
        assert_eq!(s.engine.sessions.borrow().len(), 1);
        s.shell.run(Command::CloseTab(page));
    }
    assert!(s.engine.sessions.borrow().is_empty(), "the data goes with the last private tab");
    s.shell.run(Command::ReopenTab);
    assert_eq!(s.view().tabs.len(), 1);
    let files = ["history", "bookmarks", "tabs", "settings.conf"].map(|file| folder.read(file));
    assert!(!files.concat().contains("secret"), "{files:?}");
    assert_eq!(folder.read("tabs"), "> https://a.test/\n");
}

#[test]
fn a_window_that_comes_late_does_not_keep_the_private_data() {
    let s = start(&["https://a.test/"]);
    s.shell.run(Command::NewPrivateTab);
    let private = s.page(1);
    let session = s.engine.page_state(private).expect("page").session;
    let late = s.engine.open_page(session).expect("page");
    s.shell.run(Command::CloseTab(private));
    assert_eq!(s.engine.sessions.borrow().len(), 1, "the late window still uses it");
    s.engine.emit(Event::WindowOpened { page: private, opened: late, address: text("x") });
    assert!(s.engine.sessions.borrow().is_empty());
}

#[test]
fn a_new_page_in_a_private_tab_is_private() {
    let s = start(&[]);
    s.shell.run(Command::NewPrivateTab);
    let private = s.page(1);
    s.engine.finish(private, "https://evil.test/", "");
    s.shell.run(Command::ZoomIn);
    s.shell.run(Command::SubmitAddress("https://b.test/".into()));
    for _ in 0..2 {
        let error = LoadError { kind: LoadErrorKind::Cancelled, message: String::new() };
        let page = s.page(1);
        s.engine.emit(Event::LoadFailed { page, committed: false, requested: true, error });
    }
    let new = s.page(1);
    let session = s.engine.page_state(new).expect("page").session;
    assert!(new != private && s.view().private && session == s.engine.sessions.borrow()[0]);
    assert_eq!(s.view().zoom, Some(110), "the tab keeps its size");
    assert!(s.engine.calls.borrow().contains(&format!("zoom {} 1.1", new.raw())));
}

#[test]
fn a_closed_tab_comes_back() {
    let s = start(&["https://a.test/", "https://b.test/", "https://c.test/"]);
    s.engine.finish(TWO, "https://b.test/page", "B");
    s.shell.run(Command::CloseTab(TWO));
    s.shell.run(Command::CloseTab(ONE));
    s.shell.run(Command::ReopenTab);
    s.shell.run(Command::ReopenTab);
    let titles: Vec<_> = s.view().tabs.into_iter().map(|tab| tab.title).collect();
    assert_eq!(titles, ["a.test", "b.test", "c.test"]);
    assert_eq!(s.view().address, "https://b.test/page");
    s.shell.run(Command::ReopenTab);
    assert_eq!(s.view().tabs.len(), 3, "there are no more");
    // A page cannot fill this list by closing its own windows.
    let opened = open_window(&s, s.page(0), "https://d.test/");
    s.engine.finish(opened, "https://d.test/", "");
    s.engine.emit(Event::CloseRequested { page: opened });
    s.shell.run(Command::ReopenTab);
    assert_eq!(s.view().tabs.len(), 3);
}

#[test]
fn find_in_the_page() {
    let s = start(&["https://a.test/", "https://b.test/"]);
    s.engine.finish(ONE, "https://a.test/", "");
    s.engine.finish(TWO, "https://b.test/", "");
    let find = |text: &str, missing| Some(Find { text: text.into(), missing });
    s.shell.run(Command::Find);
    assert_eq!((s.view().find, s.window.focus.borrow().as_str()), (find("", false), "find"));
    s.shell.run(Command::FindText("on".into()));
    s.shell.run(Command::FindText("one".into()));
    assert_eq!(s.last_call(), "find 1 one true");
    // The answer for "on" says nothing about "one".
    s.engine.answer_search(false);
    assert_eq!(s.view().find, find("one", false));
    s.engine.answer_search(false);
    assert_eq!(s.view().find, find("one", true));
    s.shell.run(Command::FindPrevious);
    assert_eq!(s.last_call(), "find 1 one false");
    s.engine.answer_search(true);
    assert_eq!(s.view().find, find("one", false));
    // The bar belongs to its tab, but the text is ready in the next one.
    s.shell.run(Command::NextTab);
    assert_eq!(s.view().find, None);
    s.shell.run(Command::FindNext);
    assert_eq!((s.view().find, s.last_call().as_str()), (find("one", false), "find 2 one true"));
    s.shell.run(Command::CloseFind);
    assert_eq!((s.view().find, s.window.focus.borrow().as_str()), (None, "page 2"));
    // Another page, another search.
    s.shell.run(Command::PreviousTab);
    s.engine.finish(ONE, "https://a.test/2", "");
    assert_eq!(s.view().find, None);
}

#[test]
fn zoom_belongs_to_the_tab() {
    let s = start(&["https://a.test/", "https://b.test/"]);
    s.engine.finish(ONE, "https://a.test/", "");
    s.engine.finish(TWO, "https://b.test/", "");
    s.shell.run(Command::ZoomIn);
    assert_eq!((s.view().zoom, s.last_call().as_str()), (Some(110), "zoom 1 1.1"));
    s.shell.run(Command::NextTab);
    assert_eq!(s.view().zoom, None);
    for _ in 0..20 {
        s.shell.run(Command::ZoomOut);
    }
    assert_eq!(s.view().zoom, Some(50));
    s.shell.run(Command::ZoomReset);
    assert_eq!((s.view().zoom, s.last_call().as_str()), (None, "zoom 2 1"));
    s.shell.run(Command::Print);
    assert_eq!(s.last_call(), "print 2");
}

#[test]
fn suggestions_follow_the_keys() {
    let folder = Folder::new("suggestions");
    let s = start_in(Some(&folder.0), Settings::default(), &["https://a.test/tea"]);
    s.engine.finish(ONE, "https://a.test/tea", "Green tea");
    s.engine.finish(ONE, "https://b.test/", "Tea\nhouse");
    let text = || s.view().suggestions.map(|s| s.text().to_owned()).unwrap_or_default();
    assert_eq!(s.typed("tea"), ["https://b.test/", "https://a.test/tea"]);
    for (command, shown) in [
        (Command::NextSuggestion, "https://b.test/"),
        (Command::NextSuggestion, "https://a.test/tea"),
        (Command::NextSuggestion, "tea"),
        (Command::PreviousSuggestion, "https://a.test/tea"),
        // The first Escape closes the list, and the user has the typed text again.
        (Command::CancelAddress, "tea"),
    ] {
        s.shell.run(command);
        assert_eq!(text(), shown);
    }
    assert!(s.view().suggestions.is_some_and(|s| s.list.is_empty()));
    s.shell.run(Command::CancelAddress);
    assert_eq!((s.view().suggestions, s.view().address.as_str()), (None, "https://b.test/"));

    s.typed("green");
    s.shell.run(Command::SubmitAddress("https://a.test/tea".into()));
    assert_eq!((s.view().suggestions, s.last_call()), (None, "open 1 https://a.test/tea".into()));
    s.typed("green");
    s.shell.run(Command::LeaveAddress);
    assert_eq!(s.view().suggestions, None);
    s.shell.run(Command::ClearHistory);
    assert!(s.typed("tea").is_empty() && folder.read("history").is_empty());
    assert!(s.view().recent.is_empty());
}

/// The words go to the search engine with Enter, and not one letter before.
#[test]
fn typing_stays_on_this_mac() {
    let folder = Folder::new("typing");
    let s = start_in(Some(&folder.0), Settings::default(), &["https://a.test/"]);
    s.engine.finish(ONE, "https://a.test/", "A");
    let calls = s.engine.calls.borrow().len();
    let enter = |typed: &str| {
        s.typed(typed);
        let enter = s.view().suggestions.and_then(|suggestions| suggestions.enter);
        enter.map(|enter| (enter.text, enter.note, enter.search))
    };
    let search = |text: &str| Some((text.into(), "Search with DuckDuckGo".into(), true));
    let open = |text: &str| Some((text.into(), "Open this address".into(), false));
    for typed in ["g", "ga", "gar", "garden", "garden ", "garden tools", "a.test"] {
        let expected =
            if typed == "a.test" { open("https://a.test/") } else { search(typed.trim()) };
        assert_eq!(enter(typed), expected);
    }
    // The first row never pretends, whatever was pasted.
    assert_eq!(enter("tea\u{202E} \u{7}now"), search("tea now"));
    assert_eq!((enter(""), enter("javascript:alert(1)")), (None, None));
    for command in [Command::NextSuggestion, Command::PreviousSuggestion, Command::CancelAddress] {
        s.shell.run(command);
    }
    assert_eq!(s.engine.calls.borrow().len(), calls, "the engine was not asked for anything");
    s.shell.run(Command::SubmitAddress("garden tools".into()));
    assert_eq!(s.last_call(), "open 1 https://duckduckgo.com/?q=garden+tools");
}

#[test]
fn a_page_that_never_finishes_is_in_the_history() {
    let folder = Folder::new("endless");
    let s = start_in(Some(&folder.0), Settings::default(), &["https://a.test/"]);
    s.engine.emit(Event::Committed { page: ONE });
    assert!(s.typed("a.test").is_empty(), "nobody knows yet what it is");
    for title in ["", "News", "(1) News"] {
        s.engine.change(ONE, |page| {
            page.address = WebAddress::parse("https://a.test/").ok();
            page.title = text(title);
        });
        s.engine.emit(Event::StateChanged { page: ONE });
    }
    assert_eq!(folder.read("history").lines().count(), 1, "one visit");
    assert!(folder.read("history").ends_with(" https://a.test/ News\n"));
}

#[test]
fn a_temporary_session_remembers_nothing() {
    let s = start(&["https://a.test/"]);
    s.engine.finish(ONE, "https://a.test/", "A");
    assert!(s.typed("a.test").is_empty());
    assert_eq!(*s.engine.downloads.borrow(), None, "files are refused");
    s.shell.run(Command::AllowCalls(true));
    assert_eq!(s.engine.exceptions.borrow().calls, ["a.test"], "it counts, but is not kept");
}

#[test]
fn bookmarks_have_a_star() {
    let folder = Folder::new("star");
    let s = start_in(Some(&folder.0), Settings::default(), &["https://a.test/"]);
    s.engine.finish(ONE, "https://a.test/", "A\u{202E}page");
    assert!(!s.view().bookmarked);
    s.shell.run(Command::ToggleBookmark);
    assert!(s.view().bookmarked);
    assert_eq!(s.view().bookmarks[0].title, "Apage");
    assert_eq!(s.typed("apa"), ["https://a.test/"]);
    assert!(folder.read("bookmarks").ends_with(" https://a.test/ Apage\n"));
    s.shell.run(Command::ToggleBookmark);
    assert!(!s.view().bookmarked && folder.read("bookmarks").is_empty());
}

#[test]
fn protections_can_be_turned_off_for_a_site() {
    let folder = Folder::new("shield");
    let settings = "# my notes\nallow_trackers = old.test\n";
    std::fs::write(folder.0.join("settings.conf"), settings).expect("settings");
    let (settings, _) = Settings::load(&folder.0.join("settings.conf"));
    let s = start_in(Some(&folder.0), settings, &["https://news.old.test:8443/"]);
    assert_eq!(s.engine.exceptions.borrow().trackers, ["old.test"], "from the settings");
    s.engine.finish(ONE, "https://news.old.test:8443/", "");
    assert!(s.view().trackers_allowed && !s.view().calls_allowed);
    // The name of the site above it covers this one, so it has to go.
    s.shell.run(Command::AllowTrackers(false));
    assert!(!s.view().trackers_allowed && s.engine.exceptions.borrow().trackers.is_empty());
    s.shell.run(Command::AllowCalls(true));
    assert!(s.view().calls_allowed);
    assert_eq!(folder.read("settings.conf"), "# my notes\nallow_calls = news.old.test\n");
    // The page is not loaded again without the user.
    assert!(!s.last_call().starts_with("reload"));
    s.click_message();
    assert_eq!(s.last_call(), "reload 1");
    // A site with a similar name is another site. The panel does not stay open for it.
    s.shell.run(Command::ToggleShield);
    assert!(s.view().shield);
    s.engine.finish(ONE, "https://evilnews.old.test/", "");
    assert!(!s.view().calls_allowed && !s.view().shield);

    // What the user does in a private tab ends with it.
    s.shell.run(Command::NewPrivateTab);
    let private = s.page(1);
    s.engine.finish(private, "https://secret.test/", "");
    s.shell.run(Command::AllowTrackers(true));
    assert_eq!(s.engine.exceptions.borrow().trackers, ["secret.test"]);
    s.shell.run(Command::CloseTab(private));
    assert!(s.engine.exceptions.borrow().trackers.is_empty());
    assert!(!folder.read("settings.conf").contains("secret"));
}

#[test]
fn blocked_trackers_are_counted_once() {
    let s = start(&["https://a.test/", "https://b.test/"]);
    s.engine.finish(ONE, "https://a.test/", "");
    let block = |page, hosts: &[&str]| {
        let hosts: Vec<String> = hosts.iter().map(|host| (*host).into()).collect();
        s.engine.change(page, |state| state.blocked = hosts);
        s.engine.emit(Event::StateChanged { page });
        s.engine.emit(Event::StateChanged { page });
    };
    block(ONE, &["t1.test"]);
    block(ONE, &["t1.test", "t2.test"]);
    block(TWO, &["t1.test"]);
    assert_eq!((s.view().blocked.len(), s.view().blocked_total), (2, 3));
    s.engine.finish(ONE, "https://a.test/2", "");
    block(ONE, &["t1.test"]);
    assert_eq!((s.view().blocked.len(), s.view().blocked_total), (1, 4));
}

#[test]
fn a_picture_of_what_was_blocked() {
    let s = start(&["https://a.test/"]);
    s.engine.finish(ONE, "https://a.test/", "");
    s.shell.run(Command::ToggleShield);
    s.shell.run(Command::CopyBlocked);
    assert!(s.window.copied.borrow().is_empty(), "nothing was blocked");
    s.engine.change(ONE, |state| state.blocked = vec!["t1.test".into(), "t2.test".into()]);
    s.shell.run(Command::CopyBlocked);
    assert_eq!(*s.window.copied.borrow(), ["a.test: t1.test, t2.test"]);
    assert!(!s.view().shield && s.view().message.is_some());
}

/// We must not promise what the engine does not do.
#[test]
fn trackers_that_are_not_blocked() {
    let s = start(&["https://a.test/"]);
    let told = |blocks| {
        s.engine.blocks_trackers.set(blocks);
        s.engine.emit(Event::StateChanged { page: ONE });
        s.view().no_blocking().map(|[what, _]| what)
    };
    assert_eq!(told(None), Some("Trackers are not blocked yet."));
    assert_eq!(told(Some(false)), Some("Trackers are not blocked."));
    assert_eq!(told(Some(true)), None);
}

#[test]
fn downloads_name_the_site_and_not_the_file() {
    let folder = Folder::new("downloads");
    let s = start_in(Some(&folder.0), Settings::default(), &["https://a.test/"]);
    assert_eq!(*s.engine.downloads.borrow(), Some("/downloads".into()));
    let file = PathBuf::from("/downloads/Your Mac is infected.zip");
    let begin = || {
        let address = text("https://files.test/x");
        s.engine.emit(Event::DownloadStarted { page: ONE, address, file: file.clone() });
    };
    let end = |error: Option<&str>| {
        let (file, error) = (file.clone(), error.map(str::to_owned));
        s.engine.emit(Event::DownloadEnded { page: ONE, file, error });
    };
    begin();
    assert_eq!(s.message().as_deref(), Some("Saving a file from files.test…"));
    end(None);
    assert!(s.message().is_some_and(|m| m.contains("files.test") && !m.contains("infected")));
    s.click_message();
    assert_eq!(*s.window.files.borrow(), std::slice::from_ref(&file));
    begin();
    end(Some("There is no room for “Your Mac is infected.zip”."));
    assert!(s.message().is_some_and(|m| m.contains("no room") && !m.contains("infected")));
    s.shell.run(Command::DismissMessage);
    assert_eq!(s.message(), None);
    // The user hears of it also if the tab is gone.
    begin();
    s.shell.run(Command::NewTab);
    s.shell.run(Command::CloseTab(ONE));
    end(None);
    assert!(s.message().is_some_and(|m| m.contains("files.test")));

    // A file from a private tab stays, although everything else of that tab goes.
    let file = folder.0.join("letter.pdf");
    std::fs::write(&file, "x").expect("the engine writes the file");
    s.shell.run(Command::NewPrivateTab);
    let private = s.page(1);
    let address = text("https://files.test/x");
    s.engine.emit(Event::DownloadStarted { page: private, address, file: file.clone() });
    s.engine.emit(Event::DownloadEnded { page: private, file: file.clone(), error: None });
    s.shell.run(Command::CloseTab(private));
    assert!(s.engine.sessions.borrow().is_empty() && file.exists());
}

#[test]
fn tabs_of_the_last_time() {
    let folder = Folder::new("restore");
    let settings = |restore| Settings { restore, ..Settings::default() };
    let s = start_in(Some(&folder.0), settings(true), &["https://a.test/", "https://b.test/"]);
    s.engine.finish(ONE, "https://kim:secret@a.test/", "");
    s.shell.run(Command::NextTab);
    let saved = "https://a.test/\n> https://b.test/\n";
    assert_eq!(folder.read("tabs"), saved);

    let s = start_in(Some(&folder.0), settings(true), &[]);
    let titles: Vec<_> = s.view().tabs.into_iter().map(|tab| tab.title).collect();
    assert_eq!((titles, s.active()), (vec!["a.test".to_owned(), "b.test".into()], 2));
    assert_eq!(*s.engine.calls.borrow(), ["open 2 https://b.test/"], "the others wait");
    assert_eq!(folder.read("tabs"), saved, "they are still there if the browser stops now");
    s.shell.run(Command::PreviousTab);
    assert_eq!(s.last_call(), "open 1 https://a.test/");
    s.shell.run(Command::NextTab);
    assert_eq!(s.engine.calls.borrow().len(), 2, "each loads once");

    // Without the setting, the list is not used, and it does not stay on the disk.
    let s = start_in(Some(&folder.0), settings(false), &[]);
    assert!(s.view().start && folder.read("tabs").is_empty());
}

#[test]
fn the_place_for_the_assistant() {
    let s = start(&["https://a.test/"]);
    assert!(!s.view().assistant);
    s.shell.run(Command::ToggleAssistant);
    assert!(s.view().assistant);
    s.shell.run(Command::NewTab);
    assert!(s.view().assistant, "it belongs to the window");
    s.shell.run(Command::ToggleAssistant);
    assert!(!s.view().assistant);
}

#[test]
fn a_move_inside_a_page_is_a_visit() {
    let folder = std::env::temp_dir().join(format!("queen-spa-{}", std::process::id()));
    std::fs::create_dir_all(&folder).expect("test folder");
    let s = start_in(Some(&folder), Settings::default(), &["https://a.test/"]);
    s.engine.finish(ONE, "https://a.test/", "A");
    // What history.pushState leads to: a new address and no new document.
    s.engine.change(ONE, |state| {
        state.address = WebAddress::parse("https://a.test/watch").ok();
    });
    s.engine.emit(Event::StateChanged { page: ONE });
    let history = std::fs::read_to_string(folder.join("history")).expect("history");
    assert!(history.contains("https://a.test/watch"), "{history}");
    std::fs::remove_dir_all(&folder).expect("remove test folder");
}

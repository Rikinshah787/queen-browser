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
}

impl FakeEngine {
    fn emit(&self, event: Event) {
        let handler = self.handler.borrow().clone();
        handler.expect("handler")(event);
    }

    fn finish(&self, page: PageId, address: &str, title: &str) {
        if let Some(state) = self.pages.borrow_mut().get_mut(&page) {
            state.address = WebAddress::parse(address).ok();
            state.encrypted = address.starts_with("https");
            state.title = Untrusted::new(title.into());
        }
        self.emit(Event::Committed { page });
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
    fn open_session(&self, _: SessionKind) -> Result<SessionId> {
        Ok(SessionId::from_raw(1))
    }
    fn close_session(&self, _: SessionId) -> Result<()> {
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
    fn run_script(&self, _: PageId, _: FrameId, _: &str, _: Duration, _: Reply<Untrusted<String>>) {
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
}

#[derive(Default)]
struct FakeWindow {
    view: RefCell<ViewModel>,
    closed: Cell<bool>,
    choosers: Cell<u32>,
}

impl Window for FakeWindow {
    fn show(&self, view: &ViewModel) {
        *self.view.borrow_mut() = view.clone();
    }
    fn page_opened(&self, _: PageId) {}
    fn page_closing(&self, _: PageId) {}
    fn focus_address(&self) {}
    fn focus_page(&self, _: PageId) {}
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
    let (engine, window) = (Rc::<FakeEngine>::default(), Rc::<FakeWindow>::default());
    let session = SessionId::from_raw(1);
    let shell = Shell::new(engine.clone(), window.clone(), session, Settings::default());
    let addresses: Vec<_> = addresses.iter().filter_map(|a| WebAddress::parse(a).ok()).collect();
    shell.start(&addresses, None);
    Setup { engine, window, shell }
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
    assert!(s.view().message.is_some_and(|m| m.contains("javascript")));
    s.shell.run(Command::SubmitAddress("two words".into()));
    assert_eq!(s.last_call(), "open 1 https://duckduckgo.com/?q=two+words");
    assert_eq!(s.view().message, None);
}

#[test]
fn reload_tries_a_failed_address_again() {
    let s = start(&["https://a.test/"]);
    let error = LoadError { kind: LoadErrorKind::HostNotFound, message: String::new() };
    s.engine.emit(Event::LoadFailed { page: ONE, committed: false, requested: true, error });
    assert_eq!(s.view().message, Some("There is no site called a.test.".into()));
    s.shell.run(Command::Reload);
    assert_eq!(s.last_call(), "open 1 https://a.test/");
    s.engine.finish(ONE, "https://a.test/", "");
    s.shell.run(Command::Reload);
    assert_eq!(s.last_call(), "reload 1");
}

fn open_window(s: &Setup, page: PageId, address: &str) -> PageId {
    let opened = s.engine.open_page(SessionId::from_raw(1)).expect("page");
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

#[test]
fn dialogs_stay_in_their_tab() {
    let s = start(&["https://a.test/", "https://b.test/"]);
    s.engine.emit(Event::DialogOpened {
        page: TWO,
        dialog: DialogId::from_raw(7),
        kind: DialogKind::Confirm,
        message: text("sure?"),
        origin: text("https://b.test"),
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
    assert_eq!((s.view().tabs.len(), s.view().message), (1, None));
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
    let site = site_name(&Untrusted::new(format!("https://{host}")));
    assert!(site.starts_with('…') && site.ends_with(".evil.test"), "{site}");
    assert_eq!(site.chars().count(), MAX_HOST + 1);
    assert_eq!(site_name(&text("https://a.test:81")), "a.test:81");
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
    assert_eq!(s.view().message, None);
    fail(ONE);
    let new = s.view().tabs[0].page;
    assert!(new != ONE && s.view().tabs.len() == 1);
    assert_eq!(s.last_call(), format!("open {} http://192.168.1.1/", new.raw()));
    assert_eq!(s.view().message, None);
    // Only once.
    let calls = s.engine.calls.borrow().len();
    refuse(new, true);
    fail(new);
    assert_eq!(s.view().tabs[0].page, new);
    assert_eq!(s.engine.calls.borrow().len(), calls);
    assert!(s.view().message.is_some_and(|m| m.contains("your network")));

    // A public address that leads to a local one stays refused.
    s.engine.finish(new, "https://evil.test/", "");
    s.shell.run(Command::SubmitAddress("https://b.test/".into()));
    refuse(new, true);
    fail(new);
    assert_eq!(s.view().tabs[0].page, new);
    assert_eq!(s.last_call(), format!("open {} https://b.test/", new.raw()));
    assert!(s.view().message.is_some_and(|m| m.contains("your network")));
}

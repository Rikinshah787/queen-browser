// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! All decisions of the browser window: what a command or an event changes, and
//! what the window shows.
//!
//! Commands and events go through one queue. AppKit and WebKit may call back
//! while we are still working; the queue makes sure that we finish first.

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::path::PathBuf;
use std::rc::Rc;

use queen_engine::{
    BlockReason, DialogAnswer, DialogId, Engine, EngineError, Event, FileChooserId, LoadError,
    LoadErrorKind, PageId, PageState, Permission, SessionId, Untrusted, WebAddress,
};

use crate::address;
use crate::settings::Settings;
use crate::tabs::{Dialog, Tab, Tabs};

const MAX_TITLE: usize = 80;
const MAX_DIALOG_TEXT: usize = 1000;
const MAX_HOST: usize = 45;

/// Something the user wants.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Command {
    NewTab,
    CloseTab(PageId),
    CloseActiveTab,
    SelectTab(PageId),
    SelectNumber(usize),
    SelectLast,
    NextTab,
    PreviousTab,
    Back,
    Forward,
    Reload,
    Stop,
    FocusAddress,
    SubmitAddress(String),
    /// Escape in the address bar.
    CancelAddress,
    AnswerDialog(DialogId, DialogAnswer),
    ChooseFiles(FileChooserId, Vec<PathBuf>),
    Quit,
}

/// Everything the window shows.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ViewModel {
    pub tabs: Vec<TabView>,
    pub can_go_back: bool,
    pub can_go_forward: bool,
    pub loading: bool,
    /// The site of the page that is on screen now, never of one that is loading.
    pub site: Option<Site>,
    pub address: String,
    /// True if `address` is only what the user asked for. Another page, or none, is
    /// on screen.
    pub address_pending: bool,
    /// Changes when the address must replace what the user is typing.
    pub address_version: u64,
    pub message: Option<String>,
    pub dialog: Option<Dialog>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TabView {
    pub page: PageId,
    pub title: String,
    pub active: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Site {
    pub host: String,
    pub encrypted: bool,
}

/// What the shell needs from a window.
pub trait Window {
    fn show(&self, view: &ViewModel);
    fn page_opened(&self, page: PageId);
    /// The page still exists during this call.
    fn page_closing(&self, page: PageId);
    fn focus_address(&self);
    fn focus_page(&self, page: PageId);
    /// Must lead to one `Command::ChooseFiles`, also when the user cancels.
    fn choose_files(&self, chooser: FileChooserId, multiple: bool, directories: bool);
    /// The last tab is gone, or the user wants to quit.
    fn close(&self);
}

enum Work {
    Command(Command),
    Event(Event),
}

struct State {
    tabs: Tabs,
    address_version: u64,
    shown: ViewModel,
}

pub struct Shell {
    engine: Rc<dyn Engine>,
    window: Rc<dyn Window>,
    session: SessionId,
    settings: Settings,
    state: RefCell<State>,
    queue: RefCell<VecDeque<Work>>,
    working: Cell<bool>,
}

impl Shell {
    pub fn new(
        engine: Rc<dyn Engine>,
        window: Rc<dyn Window>,
        session: SessionId,
        settings: Settings,
    ) -> Rc<Self> {
        let state =
            State { tabs: Tabs::default(), address_version: 0, shown: ViewModel::default() };
        let shell = Rc::new(Self {
            engine,
            window,
            session,
            settings,
            state: RefCell::new(state),
            queue: RefCell::default(),
            working: Cell::new(false),
        });
        let weak = Rc::downgrade(&shell);
        shell.engine.set_event_handler(Box::new(move |event| {
            if let Some(shell) = weak.upgrade() {
                shell.work(Work::Event(event));
            }
        }));
        shell
    }

    /// Opens the first tabs: one for each address, or an empty one.
    pub fn start(&self, addresses: &[WebAddress], message: Option<String>) {
        if addresses.is_empty() {
            self.run(Command::NewTab);
        }
        let mut first = None;
        for address in addresses {
            let Some(page) = self.open_tab() else { continue };
            first.get_or_insert(page);
            self.navigate(page, address.clone());
        }
        if let Some(page) = first {
            self.run(Command::SelectTab(page));
        }
        self.set_message(None, message);
        self.show();
    }

    pub fn run(&self, command: Command) {
        self.work(Work::Command(command));
    }

    fn work(&self, work: Work) {
        self.queue.borrow_mut().push_back(work);
        if self.working.replace(true) {
            return;
        }
        loop {
            // The borrow ends here, because the work can add more work.
            let next = self.queue.borrow_mut().pop_front();
            match next {
                Some(Work::Command(command)) => self.do_command(command),
                Some(Work::Event(event)) => self.do_event(event),
                None => break,
            }
        }
        self.show();
        self.working.set(false);
        // Showing can lead to new work, for example when the keyboard focus moves.
        let more = self.queue.borrow_mut().pop_front();
        if let Some(more) = more {
            self.work(more);
        }
    }

    fn do_command(&self, command: Command) {
        let active = self.state.borrow().tabs.active().map(|tab| tab.page);
        match command {
            Command::NewTab => {
                if let Some(page) = self.open_tab() {
                    self.select(|tabs| tabs.select(page));
                    self.window.focus_address();
                }
            }
            Command::CloseTab(page) => self.close_tab(page),
            Command::CloseActiveTab => {
                if let Some(page) = active {
                    self.close_tab(page);
                }
            }
            Command::SelectTab(page) => self.select(|tabs| tabs.select(page)),
            Command::SelectNumber(index) => self.select(|tabs| tabs.select_index(index)),
            Command::SelectLast => self.select(|tabs| {
                tabs.select_last();
                true
            }),
            Command::NextTab => self.select(|tabs| {
                tabs.select_next();
                true
            }),
            Command::PreviousTab => self.select(|tabs| {
                tabs.select_previous();
                true
            }),
            Command::FocusAddress => self.window.focus_address(),
            Command::Quit => self.window.close(),
            Command::AnswerDialog(dialog, answer) => self.answer_dialog(dialog, answer),
            Command::ChooseFiles(chooser, files) => {
                // The page may be gone by now. Then there is nobody left to tell.
                let _ = self.engine.answer_file_chooser(chooser, &files);
            }
            Command::Back
            | Command::Forward
            | Command::Reload
            | Command::Stop
            | Command::SubmitAddress(_)
            | Command::CancelAddress => {
                if let Some(page) = active {
                    self.do_page_command(page, command);
                }
            }
        }
    }

    fn do_page_command(&self, page: PageId, command: Command) {
        match command {
            Command::Back => self.report(page, self.engine.back(page)),
            Command::Forward => self.report(page, self.engine.forward(page)),
            Command::Stop => {
                self.with_tab(page, forget_request);
                self.report(page, self.engine.stop(page));
            }
            Command::Reload => {
                // After a failed load, try the address that failed.
                // But not for a page's own request: ours would look like the user's.
                let requested = self
                    .with_tab(page, |tab| tab.requested.clone().filter(|_| tab.requested_by_user));
                let requested = requested.flatten();
                match requested {
                    Some(address) => self.navigate(page, address),
                    None => self.report(page, self.engine.reload(page)),
                }
            }
            Command::SubmitAddress(text) => match address::resolve(&text, &self.settings.search) {
                Ok(None) => {}
                Ok(Some(address)) => {
                    self.with_tab(page, forget_request);
                    self.navigate(page, address);
                    self.state.borrow_mut().address_version += 1;
                    self.window.focus_page(page);
                }
                Err(reason) => self.set_message(Some(page), Some(format!("Not opened: {reason}."))),
            },
            Command::CancelAddress => {
                self.with_tab(page, forget_request);
                self.state.borrow_mut().address_version += 1;
                self.window.focus_page(page);
            }
            _ => {}
        }
    }

    fn do_event(&self, event: Event) {
        let page = event.page();
        match event {
            Event::Committed { .. } => {
                self.with_tab(page, |tab| {
                    tab.message = None;
                    tab.dialogs.clear();
                    forget_request(tab);
                });
            }
            Event::LoadedInPlace { .. } => {
                self.with_tab(page, forget_request);
            }
            Event::LoadFailed { requested: true, error, .. }
                if error.kind == LoadErrorKind::Cancelled =>
            {
                self.stopped_by_page(page);
            }
            Event::LoadFailed { requested: true, error, .. }
                if error.kind == LoadErrorKind::Refused =>
            {
                self.with_tab(page, |tab| {
                    forget_request(tab);
                    let reason = "Not opened: this address leads to something that is not a page.";
                    tab.message.get_or_insert_with(|| reason.into());
                });
            }
            Event::LoadFailed { error, .. }
                if !matches!(error.kind, LoadErrorKind::Cancelled | LoadErrorKind::Refused) =>
            {
                let host = self.with_tab(page, |tab| tab.requested.as_ref()?.host()).flatten();
                self.set_message(Some(page), Some(explain(host.as_deref(), &error)));
            }
            Event::NavigationBlocked { main_frame: true, reason, .. } => {
                let reason = match reason {
                    BlockReason::Address(reason) => reason.to_string(),
                    BlockReason::LocalNetwork => {
                        "a public site may not open addresses on this Mac or in your network".into()
                    }
                    BlockReason::Policy(reason) => reason,
                };
                self.set_message(Some(page), Some(format!("Not opened: {reason}.")));
            }
            Event::WindowOpened { opened, address, .. } => {
                self.adopt_window(page, opened, &address);
            }
            Event::CloseRequested { .. } => self.close_from_page(page),
            Event::DownloadBlocked { address, expected: true, .. } => {
                // Not the file name: that is a text by the page, and could say anything.
                let site = site_name(&address);
                let message = format!(
                    "{site} sent a file. Nothing was saved, because downloads are not supported yet."
                );
                self.set_message(Some(page), Some(message));
            }
            Event::PermissionDenied { origin, permission, .. } => {
                let what = match permission {
                    Permission::Camera => "camera",
                    Permission::Microphone => "microphone",
                    Permission::CameraAndMicrophone => "camera and microphone",
                };
                let site = site_name(&origin);
                self.set_message(
                    Some(page),
                    Some(format!("{site} was not allowed to use the {what}.")),
                );
            }
            Event::PageCrashed { .. } => {
                self.with_tab(page, |tab| tab.dialogs.clear());
                let message = "This page stopped working. Reload it to try again.";
                self.set_message(Some(page), Some(message.into()));
            }
            Event::DialogOpened { dialog, kind, message, origin, .. } => {
                let dialog = Dialog {
                    id: dialog,
                    kind,
                    site: site_name(&origin),
                    text: message.display_text(MAX_DIALOG_TEXT),
                };
                self.with_tab(page, |tab| tab.dialogs.push(dialog));
            }
            Event::FileChooserOpened { chooser, multiple, directories, .. } => {
                if self.state.borrow().tabs.is_active(page) {
                    self.window.choose_files(chooser, multiple, directories);
                } else {
                    let _ = self.engine.answer_file_chooser(chooser, &[]);
                }
            }
            Event::LoadFailed { .. }
            | Event::NavigationBlocked { .. }
            | Event::DownloadBlocked { .. }
            | Event::LoadStarted { .. }
            | Event::LoadFinished { .. }
            | Event::Redirected { .. }
            | Event::StateChanged { .. }
            | Event::FrameAdded { .. }
            | Event::FrameRemoved { .. } => {}
        }
    }

    /// The page on screen stopped a load that the user started, or started another
    /// one instead. That can be by chance, so we try once more. If it happens again,
    /// a new page takes over the tab. The old one cannot touch that, but its history
    /// is lost.
    fn stopped_by_page(&self, page: PageId) {
        let wanted = self.with_tab(page, |tab| {
            let wanted = tab.requested.clone().filter(|_| tab.requested_by_user);
            let again = std::mem::replace(&mut tab.stopped_before, true);
            if wanted.is_none() {
                forget_request(tab);
            }
            Some((wanted?, again))
        });
        let Some((address, again)) = wanted.flatten() else { return };
        if !again {
            return self.navigate(page, address);
        }
        let new = match self.engine.open_page(self.session) {
            Ok(new) => new,
            Err(error) => return self.report(page, Err(error)),
        };
        self.window.page_opened(new);
        self.state.borrow_mut().tabs.replace(page, new);
        self.window.page_closing(page);
        // It was in our list, so the engine knows it.
        let _ = self.engine.close_page(page);
        self.navigate(new, address);
        if self.state.borrow().tabs.is_active(new) {
            self.show();
            self.window.focus_page(new);
        }
    }

    fn open_tab(&self) -> Option<PageId> {
        let page = match self.engine.open_page(self.session) {
            Ok(page) => page,
            Err(error) => {
                self.set_message(None, Some(format!("No new tab: {error}.")));
                return None;
            }
        };
        self.state.borrow_mut().tabs.add_last(page);
        self.window.page_opened(page);
        Some(page)
    }

    /// A page opened a window. It gets a tab next to the page's own.
    fn adopt_window(&self, opener: PageId, page: PageId, address: &Untrusted<String>) {
        let was_active = {
            let mut state = self.state.borrow_mut();
            if state.tabs.get_mut(opener).is_none() {
                drop(state);
                // Its tab is gone, so nobody would see the new page.
                let _ = self.engine.close_page(page);
                return;
            }
            state.tabs.add_after(opener, page);
            state.tabs.is_active(opener)
        };
        self.with_tab(page, |tab| tab.requested = WebAddress::parse(address.raw()).ok());
        self.window.page_opened(page);
        // A tab in the background must not take over the window.
        if was_active {
            self.select(|tabs| tabs.select(page));
        }
    }

    /// A page closes its own window. The browser itself stays open.
    fn close_from_page(&self, page: PageId) {
        let only_tab = {
            let state = self.state.borrow();
            state.tabs.is_active(page) && state.tabs.iter().count() == 1
        };
        if only_tab && self.open_tab().is_none() {
            return;
        }
        self.close_tab(page);
    }

    fn close_tab(&self, page: PageId) {
        let was_active = self.state.borrow().tabs.is_active(page);
        if !self.state.borrow_mut().tabs.remove(page) {
            return;
        }
        self.window.page_closing(page);
        // It was in our list, so the engine knows it.
        let _ = self.engine.close_page(page);
        if self.state.borrow().tabs.is_empty() {
            self.window.close();
        } else if was_active {
            self.select(|_| true);
        }
    }

    fn select(&self, choose: impl FnOnce(&mut Tabs) -> bool) {
        let mut state = self.state.borrow_mut();
        if choose(&mut state.tabs) {
            state.address_version += 1;
            let page = state.tabs.active().map(|tab| tab.page);
            drop(state);
            // Show the page first: a hidden page cannot have the keyboard focus.
            self.show();
            if let Some(page) = page {
                self.window.focus_page(page);
            }
        }
    }

    fn navigate(&self, page: PageId, address: WebAddress) {
        let result = self.engine.navigate(page, &address);
        self.with_tab(page, |tab| {
            tab.message = None;
            tab.requested = Some(address);
            tab.requested_by_user = true;
        });
        self.report(page, result);
    }

    /// Only the question that the user sees can be answered.
    fn answer_dialog(&self, dialog: DialogId, answer: DialogAnswer) {
        let visible = {
            let mut state = self.state.borrow_mut();
            let tab = state.tabs.active_mut();
            let tab = tab.filter(|tab| tab.dialogs.first().is_some_and(|d| d.id == dialog));
            tab.map(|tab| tab.dialogs.remove(0)).is_some()
        };
        if visible {
            // The page may have gone away while the question was open.
            let _ = self.engine.answer_dialog(dialog, answer);
        }
    }

    /// Shows an engine error to the user. No history is not worth a message.
    fn report(&self, page: PageId, result: Result<(), EngineError>) {
        if let Err(error) = result
            && error != EngineError::NoHistory
        {
            self.set_message(Some(page), Some(format!("That did not work: {error}.")));
        }
    }

    /// Without a page, the message goes to the active tab.
    fn set_message(&self, page: Option<PageId>, message: Option<String>) {
        let mut state = self.state.borrow_mut();
        let tab = match page {
            Some(page) => state.tabs.get_mut(page),
            None => state.tabs.active_mut(),
        };
        if let Some(tab) = tab {
            tab.message = message;
        }
    }

    fn with_tab<R>(&self, page: PageId, f: impl FnOnce(&mut Tab) -> R) -> Option<R> {
        self.state.borrow_mut().tabs.get_mut(page).map(f)
    }

    /// Tells the window what to show, if anything changed.
    fn show(&self) {
        let view = self.view();
        if self.state.borrow().shown == view {
            return;
        }
        self.state.borrow_mut().shown = view.clone();
        self.window.show(&view);
    }

    fn view(&self) -> ViewModel {
        let state = self.state.borrow();
        let tabs = state.tabs.iter().map(|tab| TabView {
            page: tab.page,
            title: title(self.engine.page_state(tab.page).ok().as_ref()),
            active: state.tabs.is_active(tab.page),
        });
        let mut view = ViewModel {
            tabs: tabs.collect(),
            address_version: state.address_version,
            ..ViewModel::default()
        };
        let Some(tab) = state.tabs.active() else { return view };
        if let Ok(page) = self.engine.page_state(tab.page) {
            view.can_go_back = page.can_go_back;
            view.can_go_forward = page.can_go_forward;
            view.loading = page.loading;
            view.site = page.address.as_ref().and_then(|address| {
                Some(Site { host: address.host()?, encrypted: address.is_encrypted() })
            });
            // An address that a page asked for is not shown before it is on screen.
            let asked = tab.requested.as_ref().filter(|_| tab.requested_by_user);
            view.address_pending = asked.is_some();
            let address = asked.or(page.address.as_ref());
            // The user must see that nobody stands behind a window that a page fills.
            view.address = address
                .filter(|address| !address.is_blank() || tab.opener.is_some())
                .map(WebAddress::display)
                .unwrap_or_default();
        }
        view.message = tab.message.clone();
        view.dialog = tab.dialogs.first().cloned();
        view
    }
}

/// From now on, only the page on screen counts.
fn forget_request(tab: &mut Tab) {
    tab.requested = None;
    tab.stopped_before = false;
}

fn title(state: Option<&PageState>) -> String {
    let Some(state) = state else { return String::new() };
    let title = state.title.display_line(MAX_TITLE);
    if !title.is_empty() {
        return title;
    }
    match state.address.as_ref().and_then(WebAddress::host) {
        Some(host) => short_host(host),
        None if state.loading => "Loading…".into(),
        None => "New tab".into(),
    }
}

/// The host of a frame's origin, for "this site says" texts.
fn site_name(origin: &Untrusted<String>) -> String {
    let host = WebAddress::parse(origin.raw()).ok().and_then(|address| address.host());
    host.map_or_else(|| "This page".into(), short_host)
}

/// The start of a very long host is left out. The end says who owns the site.
fn short_host(host: String) -> String {
    let length = host.chars().count();
    if length <= MAX_HOST {
        return host;
    }
    let end: String = host.chars().skip(length - MAX_HOST).collect();
    format!("…{end}")
}

fn explain(host: Option<&str>, error: &LoadError) -> String {
    let host = &host.map_or_else(|| "the page".into(), |host| short_host(host.into()));
    match error.kind {
        LoadErrorKind::HostNotFound => format!("There is no site called {host}."),
        LoadErrorKind::CannotConnect => format!("No connection to {host}."),
        LoadErrorKind::Offline => "This Mac is not connected to the internet.".into(),
        LoadErrorKind::TimedOut => format!("{host} took too long to answer."),
        LoadErrorKind::Insecure => {
            format!("{host} was not opened, because its connection is not secure.")
        }
        LoadErrorKind::Cancelled | LoadErrorKind::Refused | LoadErrorKind::Other => {
            format!("{host} did not open: {}", error.message)
        }
    }
}

// The engine and window are replaced by simple stand-ins in these tests.
#[cfg(test)]
#[path = "shell_tests.rs"]
mod tests;

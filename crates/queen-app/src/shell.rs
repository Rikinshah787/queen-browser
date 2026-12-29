// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! All decisions of the browser window: what a command or an event changes, and
//! what the window shows.
//!
//! Commands and events go through one queue. AppKit and WebKit may call back
//! while we are still working; the queue makes sure that we finish first.

mod events;
mod memory;
mod view;

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::rc::{Rc, Weak};

use queen_engine::{
    DialogAnswer, DialogId, Engine, EngineError, Event, Exceptions, FileChooserId, PageId,
    SessionId, SessionKind, Untrusted, WebAddress,
};

use crate::address;
use crate::library::Library;
use crate::settings::Settings;
use crate::tabs::{Find, Tab, Tabs};

pub use view::{Enter, Message, Site, Suggestions, TabView, ViewModel, short_host};

const ZOOM_STEPS: [f64; 13] = [0.5, 0.67, 0.75, 0.8, 0.9, 1.0, 1.1, 1.25, 1.5, 1.75, 2.0, 2.5, 3.0];

/// Something the user wants.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Command {
    NewTab,
    NewPrivateTab,
    /// Opens the tab again that the user closed last.
    ReopenTab,
    /// Another program wants to show this page.
    OpenLink(WebAddress),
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
    /// The user has changed the text in the address bar.
    TypeAddress(String),
    NextSuggestion,
    PreviousSuggestion,
    SubmitAddress(String),
    /// Escape in the address bar.
    CancelAddress,
    /// The cursor is no longer in the address bar.
    LeaveAddress,
    Find,
    FindText(String),
    FindNext,
    FindPrevious,
    CloseFind,
    ZoomIn,
    ZoomOut,
    ZoomReset,
    Print,
    /// Puts the page on screen into the bookmarks, or takes it out.
    ToggleBookmark,
    /// Opens or closes the panel with the protections of the site on screen.
    ToggleShield,
    CloseShield,
    /// For the site on screen.
    AllowTrackers(bool),
    /// For the site on screen.
    AllowCalls(bool),
    /// Puts a picture of what was blocked on the page on the clipboard.
    CopyBlocked,
    AskToClearHistory,
    ClearHistory,
    ShowFile(PathBuf),
    DismissMessage,
    ToggleAssistant,
    AnswerDialog(DialogId, DialogAnswer),
    /// Answers "cancel", now and to every later question of the same site.
    StopDialogs(DialogId),
    ChooseFiles(FileChooserId, Vec<PathBuf>),
    Quit,
}

/// What the shell needs from a window.
pub trait Window {
    fn show(&self, view: &ViewModel);
    /// The icon of a site as the script `icon.js` makes it.
    fn show_icon(&self, host: &str, dots: &[u8]);
    fn page_opened(&self, page: PageId);
    /// The page still exists during this call.
    fn page_closing(&self, page: PageId);
    fn focus_address(&self);
    fn focus_find(&self);
    fn focus_page(&self, page: PageId);
    fn show_file(&self, file: &Path);
    /// Puts a picture on the clipboard: what this site wanted to load. True if it is there.
    fn copy_blocked(&self, site: &str, trackers: &[String]) -> bool;
    /// Leads to `Command::ClearHistory` if the user agrees.
    fn ask_to_clear_history(&self);
    /// Must lead to one `Command::ChooseFiles`, also when the user cancels.
    fn choose_files(&self, chooser: FileChooserId, site: &str, multiple: bool, directories: bool);
    /// The page that asked is gone.
    fn close_file_chooser(&self);
    /// The last tab is gone, or the user wants to quit.
    fn close(&self);
}

enum Work {
    Start(Vec<WebAddress>, Option<String>),
    Command(Command),
    Event(Event),
    /// The answer to a search for `text`.
    Found {
        page: PageId,
        text: String,
        found: Result<bool, EngineError>,
    },
    Icon {
        host: String,
        dots: Result<Untrusted<String>, EngineError>,
    },
}

#[derive(Default)]
struct State {
    tabs: Tabs,
    settings: Settings,
    /// The protections that are off now. What the user changes in a private tab is only
    /// here and not in the settings.
    exceptions: Exceptions,
    library: Library,
    /// The folder for what we keep. Without it, we keep nothing.
    folder: Option<PathBuf>,
    /// What the file of open tabs says.
    saved_tabs: String,
    /// The session of all private tabs, while there are any.
    private: Option<SessionId>,
    /// Tabs that the user closed, with their places. Never private ones.
    closed: Vec<(usize, WebAddress)>,
    suggestions: Option<Suggestions>,
    last_find: String,
    /// The sites that we have asked for their icon since the start.
    icons: HashSet<String>,
    /// Which site sends the files that are being saved.
    downloads: HashMap<PathBuf, String>,
    blocked_total: usize,
    shield: bool,
    assistant: bool,
    address_version: u64,
    shown: ViewModel,
    /// The page and the question for which the file sheet is open.
    choosing: Option<(PageId, FileChooserId)>,
}

pub struct Shell {
    engine: Rc<dyn Engine>,
    window: Rc<dyn Window>,
    session: SessionId,
    state: RefCell<State>,
    queue: RefCell<VecDeque<Work>>,
    working: Cell<bool>,
    /// For answers that come later.
    me: Weak<Self>,
}

impl Shell {
    pub fn new(
        engine: Rc<dyn Engine>,
        window: Rc<dyn Window>,
        session: SessionId,
        settings: Settings,
    ) -> Rc<Self> {
        let exceptions = settings.exceptions.clone();
        engine.set_exceptions(exceptions.clone());
        let state = State { settings, exceptions, ..State::default() };
        let shell = Rc::new_cyclic(|me| Self {
            engine,
            window,
            session,
            state: RefCell::new(state),
            queue: RefCell::default(),
            working: Cell::new(false),
            me: me.clone(),
        });
        let weak = shell.me.clone();
        shell.engine.set_event_handler(Box::new(move |event| {
            if let Some(shell) = weak.upgrade() {
                shell.work(Work::Event(event));
            }
        }));
        shell
    }

    /// Opens the first tabs: one for each address, or those of the last time if the user
    /// wants that, or an empty one.
    pub fn start(&self, addresses: &[WebAddress], message: Option<String>) {
        self.work(Work::Start(addresses.to_vec(), message));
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
                Some(Work::Start(addresses, message)) => self.open_first(addresses, message),
                Some(Work::Command(command)) => self.do_command(command),
                Some(Work::Event(event)) => self.do_event(event),
                Some(Work::Found { page, text, found }) => self.show_found(page, &text, found),
                Some(Work::Icon { host, dots }) => self.show_icon(&host, dots),
                None => break,
            }
        }
        self.show();
        self.save_tabs();
        self.working.set(false);
        // Showing can lead to new work, for example when the keyboard focus moves.
        let more = self.queue.borrow_mut().pop_front();
        if let Some(more) = more {
            self.work(more);
        }
    }

    fn open_first(&self, addresses: Vec<WebAddress>, message: Option<String>) {
        let restored = if addresses.is_empty() { self.open_saved_tabs() } else { None };
        let mut first = restored;
        for address in addresses {
            let Some(page) = self.open_tab(usize::MAX, false) else { continue };
            first.get_or_insert(page);
            self.navigate(page, address);
        }
        if let Some(page) = first.or_else(|| self.open_tab(usize::MAX, false)) {
            self.select(|tabs| tabs.select(page));
        }
        if let Some(message) = message {
            self.tell(None, Message::new(message));
        }
    }

    fn do_command(&self, command: Command) {
        let active = self.state.borrow().tabs.active().map(|tab| tab.page);
        match command {
            Command::NewTab | Command::NewPrivateTab => {
                let private = command == Command::NewPrivateTab;
                if let Some(page) = self.open_tab(usize::MAX, private) {
                    self.select(|tabs| tabs.select(page));
                }
            }
            Command::ReopenTab => {
                let closed = self.state.borrow_mut().closed.pop();
                if let Some((index, address)) = closed
                    && let Some(page) = self.open_tab(index, false)
                {
                    self.navigate(page, address);
                    self.select(|tabs| tabs.select(page));
                }
            }
            Command::OpenLink(address) => {
                // In the tab on screen if it is still empty, but never in a private one.
                let state = self.state.borrow();
                let empty = |tab: &&Tab| tab.blank && !tab.private && tab.requested.is_none();
                let empty = state.tabs.active().filter(empty).map(|tab| tab.page);
                drop(state);
                if let Some(page) = empty.or_else(|| self.open_tab(usize::MAX, false)) {
                    self.navigate(page, address);
                    self.select(|tabs| tabs.select(page));
                }
            }
            Command::CloseTab(page) => {
                self.remember_closed(page);
                self.close_tab(page);
            }
            Command::CloseActiveTab => {
                if let Some(page) = active {
                    self.remember_closed(page);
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
            Command::TypeAddress(text) => self.suggest(text),
            Command::NextSuggestion | Command::PreviousSuggestion => {
                if let Some(suggestions) = &mut self.state.borrow_mut().suggestions {
                    suggestions.step(command == Command::NextSuggestion);
                }
            }
            Command::LeaveAddress => self.state.borrow_mut().suggestions = None,
            Command::AskToClearHistory => self.window.ask_to_clear_history(),
            Command::ClearHistory => self.clear_history(),
            Command::ShowFile(file) => self.window.show_file(&file),
            Command::DismissMessage => {
                if let Some(tab) = self.state.borrow_mut().tabs.active_mut() {
                    tab.message = None;
                }
            }
            Command::ToggleAssistant => {
                let mut state = self.state.borrow_mut();
                state.assistant = !state.assistant;
            }
            Command::CloseShield => self.state.borrow_mut().shield = false,
            Command::Quit => self.window.close(),
            Command::AnswerDialog(dialog, answer) => self.answer_dialog(dialog, answer),
            Command::StopDialogs(dialog) => self.stop_dialogs(dialog),
            Command::ChooseFiles(chooser, files) => {
                self.state.borrow_mut().choosing.take_if(|(_, open)| *open == chooser);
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
                    self.go(page, command);
                }
            }
            Command::Find
            | Command::FindText(_)
            | Command::FindNext
            | Command::FindPrevious
            | Command::CloseFind
            | Command::ZoomIn
            | Command::ZoomOut
            | Command::ZoomReset
            | Command::Print
            | Command::ToggleBookmark
            | Command::ToggleShield
            | Command::AllowTrackers(_)
            | Command::AllowCalls(_)
            | Command::CopyBlocked => {
                // Without a page on screen there is nothing to use these on.
                let page =
                    active.filter(|page| self.with_tab(*page, |tab| tab.blank) == Some(false));
                if let Some(page) = page {
                    self.use_page(page, command);
                }
            }
        }
    }

    /// Commands that lead a tab to another page, or keep it where it is.
    fn go(&self, page: PageId, command: Command) {
        let leaves = !matches!(command, Command::Stop | Command::CancelAddress);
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
                match requested.flatten() {
                    Some(address) => self.navigate(page, address),
                    None => self.report(page, self.engine.reload(page)),
                }
            }
            Command::SubmitAddress(text) => {
                let address = address::resolve(&text, &self.state.borrow().settings.search);
                match address {
                    Ok(None) => {}
                    Ok(Some(address)) => {
                        self.with_tab(page, forget_request);
                        self.navigate(page, address);
                        self.leave_address(page);
                    }
                    Err(reason) => {
                        self.tell(Some(page), Message::new(format!("Not opened: {reason}.")));
                    }
                }
            }
            Command::CancelAddress => {
                // The first Escape only closes the list.
                if let Some(suggestions) = &mut self.state.borrow_mut().suggestions
                    && suggestions.close()
                {
                    return;
                }
                self.with_tab(page, forget_request);
                self.leave_address(page);
            }
            _ => {}
        }
        self.with_tab(page, |tab| tab.ask_again = leaves);
    }

    /// The user has finished typing.
    fn leave_address(&self, page: PageId) {
        let mut state = self.state.borrow_mut();
        state.address_version += 1;
        state.suggestions = None;
        state.shield = false;
        drop(state);
        self.window.focus_page(page);
    }

    /// Commands for the page on screen.
    fn use_page(&self, page: PageId, command: Command) {
        match command {
            Command::Find => self.open_find(page),
            Command::FindText(text) => {
                self.with_tab(page, |tab| tab.find = Some(Find { text, missing: false }));
                self.find(page, true);
            }
            Command::FindNext | Command::FindPrevious => {
                if self.with_tab(page, |tab| tab.find.is_none()) == Some(true) {
                    self.open_find(page);
                }
                self.find(page, command == Command::FindNext);
            }
            Command::CloseFind => {
                self.with_tab(page, |tab| tab.find = None);
                self.window.focus_page(page);
            }
            Command::ZoomIn => self.zoom(page, |now| ZOOM_STEPS.into_iter().find(|z| *z > now)),
            Command::ZoomOut => {
                self.zoom(page, |now| ZOOM_STEPS.into_iter().rev().find(|z| *z < now));
            }
            Command::ZoomReset => self.zoom(page, |_| Some(1.0)),
            Command::Print => self.report(page, self.engine.print(page)),
            Command::ToggleBookmark => self.toggle_bookmark(page),
            Command::ToggleShield => {
                let mut state = self.state.borrow_mut();
                state.shield = !state.shield;
            }
            Command::AllowTrackers(allow) => {
                self.set_exception(page, allow, "Trackers", |exceptions| &mut exceptions.trackers);
            }
            Command::AllowCalls(allow) => {
                self.set_exception(page, allow, "Video calls", |exceptions| &mut exceptions.calls);
            }
            Command::CopyBlocked => {
                let view = self.view();
                let Some(site) = view.site.filter(|_| !view.blocked.is_empty()) else { return };
                if self.window.copy_blocked(&short_host(&site.host), &view.blocked) {
                    self.state.borrow_mut().shield = false;
                    let text = "The picture is on the clipboard. Paste it where you want it.";
                    self.tell(Some(page), Message::new(text));
                }
            }
            _ => {}
        }
    }

    fn zoom(&self, page: PageId, next: impl FnOnce(f64) -> Option<f64>) {
        let zoom = self.with_tab(page, |tab| next(tab.zoom)).flatten();
        let Some(zoom) = zoom else { return };
        let result = self.engine.set_zoom(page, zoom);
        if result.is_ok() {
            self.with_tab(page, |tab| tab.zoom = zoom);
        }
        self.report(page, result);
    }

    fn open_find(&self, page: PageId) {
        let text = self.state.borrow().last_find.clone();
        self.with_tab(page, |tab| {
            tab.find.get_or_insert(Find { text, missing: false });
        });
        // Only a bar that is on screen can have the cursor.
        self.show();
        self.window.focus_find();
    }

    /// Looks for the text of the find bar. The answer comes later.
    fn find(&self, page: PageId, forward: bool) {
        let tab = self.with_tab(page, |tab| Some((tab.find.clone()?.text, tab.private)));
        let Some((text, private)) = tab.flatten().filter(|(text, _)| !text.is_empty()) else {
            return;
        };
        if !private {
            self.state.borrow_mut().last_find = text.clone();
        }
        let (me, asked) = (self.me.clone(), text.clone());
        let reply = Box::new(move |found| {
            if let Some(shell) = me.upgrade() {
                shell.work(Work::Found { page, text: asked, found });
            }
        });
        self.engine.find_text(page, &text, forward, reply);
    }

    fn show_found(&self, page: PageId, text: &str, found: Result<bool, EngineError>) {
        let missing = found == Ok(false);
        self.with_tab(page, |tab| {
            // The user may have typed something else by now.
            if let Some(find) = tab.find.as_mut().filter(|find| find.text == text) {
                find.missing = missing;
            }
        });
        self.report(page, found.map(drop));
    }

    /// A new page takes over the tab. The old one cannot touch it, but its history is
    /// lost.
    fn load_in_new_page(&self, page: PageId, address: WebAddress) {
        let tab = self.with_tab(page, |tab| (tab.private, tab.zoom));
        let Some((private, zoom)) = tab else { return };
        let new = match self.session(private).and_then(|session| self.engine.open_page(session)) {
            Ok(new) => new,
            Err(error) => return self.report(page, Err(error)),
        };
        self.window.page_opened(new);
        self.state.borrow_mut().tabs.replace(page, new);
        self.page_gone(page);
        self.window.page_closing(page);
        self.close_page(page);
        self.with_tab(new, |tab| tab.fresh = true);
        if zoom != 1.0 {
            self.report(new, self.engine.set_zoom(new, zoom));
        }
        self.navigate(new, address);
        if self.state.borrow().tabs.is_active(new) {
            self.show();
            self.window.focus_page(new);
        }
    }

    /// All private tabs share one session. It exists only while there are such tabs.
    fn session(&self, private: bool) -> Result<SessionId, EngineError> {
        if !private {
            return Ok(self.session);
        }
        let open = self.state.borrow().private;
        if let Some(session) = open {
            return Ok(session);
        }
        let session = self.engine.open_session(SessionKind::Temporary)?;
        self.state.borrow_mut().private = Some(session);
        Ok(session)
    }

    fn open_tab(&self, index: usize, private: bool) -> Option<PageId> {
        let page = match self.session(private).and_then(|session| self.engine.open_page(session)) {
            Ok(page) => page,
            Err(error) => {
                self.tell(None, Message::new(format!("No new tab: {error}.")));
                return None;
            }
        };
        self.state.borrow_mut().tabs.insert(index, page, private);
        self.window.page_opened(page);
        Some(page)
    }

    fn close_tab(&self, page: PageId) {
        let was_active = self.state.borrow().tabs.is_active(page);
        if !self.state.borrow_mut().tabs.remove(page) {
            return;
        }
        self.page_gone(page);
        self.window.page_closing(page);
        self.close_page(page);
        if self.state.borrow().tabs.is_empty() {
            // The program can end before we come back.
            self.save_tabs();
            self.window.close();
        } else if was_active {
            self.select(|_| true);
        }
    }

    /// Closes a page that is no longer in a tab. The data of private tabs goes with the
    /// last of them.
    fn close_page(&self, page: PageId) {
        // It was in our list, so the engine knows it.
        let _ = self.engine.close_page(page);
        let (session, exceptions) = {
            let mut state = self.state.borrow_mut();
            if state.tabs.iter().any(|tab| tab.private) {
                return;
            }
            let Some(session) = state.private.take() else { return };
            state.exceptions = state.settings.exceptions.clone();
            (session, state.exceptions.clone())
        };
        self.engine.set_exceptions(exceptions);
        if let Err(error) = self.engine.close_session(session) {
            // A window that one of its pages has just opened can still be there. We close it
            // when we hear of it, and come back here.
            self.state.borrow_mut().private = Some(session);
            if error != EngineError::SessionInUse {
                let text = format!("The data of the private tabs is still in memory: {error}.");
                self.tell(None, Message::new(text));
            }
        }
    }

    fn select(&self, choose: impl FnOnce(&mut Tabs) -> bool) {
        let mut state = self.state.borrow_mut();
        if !choose(&mut state.tabs) {
            return;
        }
        state.address_version += 1;
        state.suggestions = None;
        state.shield = false;
        let Some(tab) = state.tabs.active_mut() else { return };
        let page = tab.page;
        let wake = tab.requested.clone().filter(|_| std::mem::take(&mut tab.asleep));
        let start = tab.blank && tab.requested.is_none();
        drop(state);
        if let Some(address) = wake {
            self.navigate(page, address);
        }
        // Show the page first: a hidden page cannot have the keyboard focus.
        self.show();
        if start {
            self.window.focus_address();
        } else {
            self.window.focus_page(page);
        }
    }

    fn navigate(&self, page: PageId, address: WebAddress) {
        // The engine needs a second for a new list of trackers. Until then nothing stops them.
        let waits = self.engine.blocks_trackers().is_none();
        let result = if waits { Ok(()) } else { self.engine.navigate(page, &address) };
        self.with_tab(page, |tab| {
            tab.message = None;
            tab.requested = Some(address);
            tab.requested_by_user = true;
            tab.waits = waits;
        });
        self.report(page, result);
    }

    /// Nobody waits for the files any more. The sheet must not stay over another page.
    fn page_gone(&self, page: PageId) {
        let open = self.state.borrow_mut().choosing.take_if(|(asking, _)| *asking == page);
        if open.is_some() {
            self.window.close_file_chooser();
        }
    }

    fn stop_dialogs(&self, dialog: DialogId) {
        let cancelled = {
            let mut state = self.state.borrow_mut();
            let Some(tab) = state.tabs.active_mut() else { return };
            let Some(first) = tab.dialogs.first().filter(|first| first.id == dialog) else {
                return;
            };
            let origin = first.origin.clone();
            for asked in tab.asked.iter_mut().filter(|asked| asked.origin == origin) {
                asked.stopped = true;
            }
            tab.dialogs.extract_if(.., |waiting| waiting.origin == origin).collect::<Vec<_>>()
        };
        for dialog in cancelled {
            let _ = self.engine.answer_dialog(dialog.id, DialogAnswer::Cancel);
        }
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
            self.tell(Some(page), Message::new(format!("That did not work: {error}.")));
        }
    }

    /// Without a page, the message goes to the active tab.
    fn tell(&self, page: Option<PageId>, message: Message) {
        let mut state = self.state.borrow_mut();
        let tab = match page {
            Some(page) => state.tabs.get_mut(page),
            None => state.tabs.active_mut(),
        };
        if let Some(tab) = tab {
            tab.message = Some(message);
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
}

/// From now on, only the page on screen counts.
fn forget_request(tab: &mut Tab) {
    tab.requested = None;
    tab.stopped_before = false;
    tab.fresh = false;
    tab.local_refused = false;
}

// The engine and window are replaced by simple stand-ins in these tests.
#[cfg(test)]
#[path = "shell_tests.rs"]
mod tests;

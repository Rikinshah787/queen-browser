// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What events of the pages change.

use std::path::{Path, PathBuf};
use std::time::Duration;

use queen_engine::{
    BlockReason, DialogAnswer, EngineError, Event, LoadErrorKind, PageId, Permission, Reach,
    Untrusted, WebAddress,
};

use super::view::{explain, site_name};
use super::{Command, Message, Shell, Work, forget_request};
use crate::tabs::{Dialog, Tab};

const MAX_DIALOG_TEXT: usize = 1000;
const MAX_ERROR_TEXT: usize = 200;
const ICON_LIMIT: Duration = Duration::from_secs(10);

impl Shell {
    pub(super) fn do_event(&self, event: Event) {
        let page = event.page();
        match event {
            Event::Committed { .. } => {
                self.page_gone(page);
                self.with_tab(page, |tab| {
                    tab.message = None;
                    tab.dialogs.clear();
                    tab.find = None;
                    tab.blank = false;
                    tab.visited = false;
                    tab.counted = 0;
                    if std::mem::take(&mut tab.ask_again) {
                        tab.asked.clear();
                    }
                    forget_request(tab);
                });
                // A click must not hit a switch of the panel that is now for another site.
                let mut state = self.state.borrow_mut();
                state.shield &= !state.tabs.is_active(page);
            }
            Event::StateChanged { .. } => {
                self.look_at(page, false);
                let waited = self.with_tab(page, |tab| {
                    tab.requested.clone().filter(|_| std::mem::take(&mut tab.waits))
                });
                if let Some(address) = waited.flatten() {
                    self.navigate(page, address);
                }
            }
            Event::LoadFinished { .. } => {
                self.look_at(page, true);
                self.look_for_icon(page);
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
                self.refused(page);
            }
            Event::LoadFailed { error, .. }
                if !matches!(error.kind, LoadErrorKind::Cancelled | LoadErrorKind::Refused) =>
            {
                let wanted = self.with_tab(page, |tab| {
                    Some((tab.requested.as_ref()?.host(), tab.requested_by_user))
                });
                let (host, by_user) = wanted.flatten().unwrap_or_default();
                let mut message = Message::new(explain(host.as_deref(), &error));
                // Trying again means to load the address that the user wanted.
                if by_user {
                    message = message.with_button("Try again", Command::Reload);
                }
                self.tell(Some(page), message);
            }
            Event::NavigationBlocked { reason: BlockReason::LocalNetwork, .. }
                if self.with_tab(page, |tab| local_request(tab).is_some()) == Some(true) =>
            {
                // How the user's load ends decides what this was.
                self.with_tab(page, |tab| tab.local_refused = true);
            }
            Event::NavigationBlocked { main_frame: true, reason, .. } => {
                let reason = match reason {
                    BlockReason::Address(reason) => reason.to_string(),
                    BlockReason::LocalNetwork => {
                        "a public site may not open addresses on this Mac or in your network".into()
                    }
                    BlockReason::Policy(reason) => reason,
                };
                self.tell(Some(page), Message::new(format!("Not opened: {reason}.")));
            }
            Event::WindowOpened { opened, address, .. } => {
                self.adopt_window(page, opened, &address);
            }
            Event::TabRequested { address, .. } => self.open_behind(page, &address),
            Event::CloseRequested { .. } => self.close_from_page(page),
            // The next three never show the file name: that is a text by the page, and could
            // say anything.
            Event::DownloadBlocked { address, expected: true, .. } => {
                let text = format!("{} sent a file. It was not saved.", site_name(&address));
                self.tell(Some(page), Message::new(text));
            }
            Event::DownloadStarted { address, file, .. } => {
                let site = site_name(&address);
                self.tell(Some(page), Message::new(format!("Saving a file from {site}…")));
                self.state.borrow_mut().downloads.insert(file, site);
            }
            Event::DownloadEnded { file, error, .. } => self.download_ended(page, file, error),
            Event::PermissionDenied { origin, permission, .. } => {
                let what = match permission {
                    Permission::Camera => "camera",
                    Permission::Microphone => "microphone",
                    Permission::CameraAndMicrophone => "camera and microphone",
                };
                let text = format!("{} was not allowed to use the {what}.", site_name(&origin));
                self.tell(Some(page), Message::new(text));
            }
            Event::PageCrashed { .. } => {
                self.page_gone(page);
                self.with_tab(page, |tab| tab.dialogs.clear());
                let message = Message::new("This page stopped working.");
                self.tell(Some(page), message.with_button("Reload", Command::Reload));
            }
            Event::DialogOpened { dialog: id, kind, message, origin, main_frame, .. } => {
                // A frame of another site could get what the user is typing into the page.
                let here = self.engine.page_state(page).ok().and_then(|state| state.address);
                let is_same = |asks| here.is_some_and(|here| here.same_origin(&asks));
                let is_own = main_frame || WebAddress::parse(origin.raw()).is_ok_and(is_same);
                let (site, text) = (site_name(&origin), message.display_text(MAX_DIALOG_TEXT));
                let origin = origin.into_raw();
                let dialog = Dialog { id, kind, origin, site, text, may_stop: false };
                if !is_own || self.with_tab(page, |tab| tab.ask(dialog)) != Some(true) {
                    let _ = self.engine.answer_dialog(id, DialogAnswer::Cancel);
                }
            }
            Event::FileChooserOpened { chooser, multiple, directories, origin, .. } => {
                let free = {
                    let mut state = self.state.borrow_mut();
                    let free = state.choosing.is_none() && state.tabs.is_active(page);
                    if free {
                        state.choosing = Some((page, chooser));
                    }
                    free
                };
                if free {
                    self.window.choose_files(chooser, &site_name(&origin), multiple, directories);
                } else {
                    let _ = self.engine.answer_file_chooser(chooser, &[]);
                }
            }
            Event::LoadFailed { .. }
            | Event::NavigationBlocked { .. }
            | Event::DownloadBlocked { .. }
            | Event::LoadStarted { .. }
            | Event::Redirected { .. }
            | Event::FrameAdded { .. }
            | Event::FrameRemoved { .. } => {}
        }
    }

    /// Notes what the page tells about itself: where it is, and what was blocked.
    fn look_at(&self, page: PageId, finished: bool) {
        let Ok(now) = self.engine.page_state(page) else { return };
        let mut state = self.state.borrow_mut();
        let Some(tab) = state.tabs.get_mut(page) else { return };
        let mut new_visit = false;
        if now.address.is_some() {
            // A page can move to another address without loading a new document.
            tab.visited &= tab.last == now.address;
            tab.last = now.address;
            // Some pages never finish, so a title is enough.
            let known = finished || !now.title.raw().trim().is_empty();
            new_visit = known && !tab.visited;
            tab.visited |= known;
        }
        let new = now.blocked.len().saturating_sub(tab.counted);
        tab.counted += new;
        state.blocked_total += new;
        drop(state);
        if new_visit {
            self.remember_visit(page);
        }
    }

    /// Asks each site once for its icon. Private tabs all have the same sign, so they ask
    /// nobody.
    fn look_for_icon(&self, page: PageId) {
        let Ok(now) = self.engine.page_state(page) else { return };
        let host = now.address.and_then(|address| address.host());
        let (Some(host), Some(frame)) = (host, now.main_frame) else { return };
        let mut state = self.state.borrow_mut();
        let private = state.tabs.get(page).is_none_or(|tab| tab.private);
        if private || !state.icons.insert(host.clone()) {
            return;
        }
        drop(state);
        let me = self.me.clone();
        let reply = Box::new(move |dots| {
            if let Some(shell) = me.upgrade() {
                shell.work(Work::Icon { host, dots });
            }
        });
        self.engine.run_script(page, frame, include_str!("../icon.js"), ICON_LIMIT, reply);
    }

    pub(super) fn show_icon(&self, host: &str, dots: Result<Untrusted<String>, EngineError>) {
        match dots {
            Ok(json) => {
                if let Ok(dots) = serde_json::from_str::<Vec<u8>>(json.raw()) {
                    self.window.show_icon(host, &dots);
                }
            }
            // The site has none.
            Err(EngineError::Script(_)) => {}
            // The page went on too early, so the next one is asked.
            Err(_) => drop(self.state.borrow_mut().icons.remove(host)),
        }
    }

    /// The page on screen stopped a load that the user started, or started another
    /// one instead. That can be by chance, so we try once more. If it happens again,
    /// a new page takes over the tab.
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
        if again {
            self.load_in_new_page(page, address);
        } else {
            self.navigate(page, address);
        }
    }

    /// The engine cannot tell a redirect of the user's load from an attempt of the page
    /// on screen, so it refuses both if they lead to a local address. If the user chose a
    /// local address, we load it again where no page can interfere, but only once. We
    /// use what the user typed and never the refused address, which the page may have
    /// chosen.
    fn refused(&self, page: PageId) {
        let wanted = self.with_tab(page, |tab| {
            let wanted = local_request(tab).filter(|_| tab.local_refused);
            if wanted.is_none() {
                forget_request(tab);
                let reason = "Not opened: this address leads to something that is not a page.";
                tab.message.get_or_insert_with(|| Message::new(reason));
            }
            wanted
        });
        if let Some(address) = wanted.flatten() {
            self.load_in_new_page(page, address);
        }
    }

    /// A page opened a window. It gets a tab next to the page's own.
    fn adopt_window(&self, opener: PageId, page: PageId, address: &Untrusted<String>) {
        let was_active = {
            let mut state = self.state.borrow_mut();
            if state.tabs.get(opener).is_none() {
                drop(state);
                // Its tab is gone, so nobody would see the new page.
                self.close_page(page);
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

    /// A link that the user opens in a tab behind the one on screen.
    fn open_behind(&self, opener: PageId, address: &Untrusted<String>) {
        let Ok(address) = WebAddress::parse(address.raw()) else { return };
        let Some(private) = self.with_tab(opener, |tab| tab.private) else { return };
        let new = self.session(private).and_then(|session| self.engine.open_page(session));
        let new = match new {
            Ok(new) => new,
            Err(error) => return self.report(opener, Err(error)),
        };
        self.state.borrow_mut().tabs.add_after(opener, new);
        self.window.page_opened(new);
        // The page chose this address, so it does not count as typed by the user.
        let result = self.engine.navigate(new, &address);
        self.with_tab(new, |tab| tab.requested = Some(address));
        self.report(new, result);
    }

    /// A page closes its own window. The browser itself stays open.
    fn close_from_page(&self, page: PageId) {
        let only_tab = {
            let state = self.state.borrow();
            state.tabs.is_active(page) && state.tabs.iter().count() == 1
        };
        if only_tab && self.open_tab(usize::MAX, false).is_none() {
            return;
        }
        self.close_tab(page);
    }

    fn download_ended(&self, page: PageId, file: PathBuf, error: Option<String>) {
        let site = self.state.borrow_mut().downloads.remove(&file);
        let site = site.unwrap_or_else(|| "a site".into());
        let message = match error {
            None => Message::new(format!("Saved a file from {site} in your Downloads folder."))
                .with_button("Show in Finder", Command::ShowFile(file)),
            Some(error) => {
                let error = without_name(&error, &file);
                Message::new(format!("The file from {site} was not saved: {error}"))
            }
        };
        // The user waits for this also after closing the tab.
        let open = self.state.borrow().tabs.get(page).is_some();
        self.tell(open.then_some(page), message);
    }
}

/// macOS puts the name of the file in its error texts.
fn without_name(error: &str, file: &Path) -> String {
    let name = file.file_name().unwrap_or_default().to_string_lossy();
    let error = if name.is_empty() { error.to_owned() } else { error.replace(&*name, "file") };
    Untrusted::new(error).display_line(MAX_ERROR_TEXT)
}

/// The local address that the user is opening, if a new page could still help.
fn local_request(tab: &Tab) -> Option<WebAddress> {
    let user = tab.requested_by_user && !tab.fresh;
    tab.requested.clone().filter(|address| user && address.reach() != Reach::Public)
}

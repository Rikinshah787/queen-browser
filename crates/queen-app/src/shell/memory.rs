// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What outlives a page: history, bookmarks, settings of sites and open tabs.
//!
//! Nothing is written until `keep_in` names a folder. A private tab never leaves a
//! trace here, except a bookmark, because the user asks for that one.

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use queen_engine::{Exceptions, PageId, WebAddress};

use super::view::{MAX_TITLE, short_host};
use super::{Command, Enter, Message, Shell, Suggestions};
use crate::library::{Library, read, write_private};

const MAX_SUGGESTIONS: usize = 6;
const MAX_CLOSED: usize = 20;
/// Stands before the address of the tab that was on screen.
const ACTIVE: &str = "> ";

impl Shell {
    /// From now on, history, bookmarks, settings of sites and open tabs are kept in this
    /// folder, and files from pages go to `downloads`. Only for the normal session.
    /// Returns what did not work, in words for the user.
    pub fn keep_in(&self, folder: &Path, downloads: Option<PathBuf>) -> Vec<String> {
        let mut problems = Vec::new();
        let mut state = self.state.borrow_mut();
        match Library::open(folder, now()) {
            Ok(library) => state.library = library,
            Err(error) => problems.push(format!("No history and bookmarks: {error}.")),
        }
        match read(&folder.join("tabs")) {
            Ok(tabs) => state.saved_tabs = tabs,
            Err(error) => problems.push(format!("The last tabs were not read: {error}.")),
        }
        state.folder = Some(folder.to_owned());
        drop(state);
        self.engine.set_download_folder(downloads);
        problems
    }

    /// Opens the tabs of the last time and returns the one that was on screen. Each one
    /// loads when the user looks at it.
    pub(super) fn open_saved_tabs(&self) -> Option<PageId> {
        let saved = {
            let state = self.state.borrow();
            if state.settings.restore { state.saved_tabs.clone() } else { String::new() }
        };
        let mut first = None;
        for line in saved.lines() {
            let active = line.starts_with(ACTIVE);
            let address = WebAddress::parse(line.trim_start_matches(ACTIVE));
            let Ok(address) = address else { continue };
            let Some(page) = self.open_tab(usize::MAX, false) else { continue };
            self.with_tab(page, |tab| {
                tab.requested = Some(address);
                tab.requested_by_user = true;
                tab.asleep = true;
            });
            if first.is_none() || active {
                first = Some(page);
            }
        }
        first
    }

    /// Writes the addresses of all open tabs, if they have changed.
    pub(super) fn save_tabs(&self) {
        let mut state = self.state.borrow_mut();
        let Some(file) = state.folder.as_ref().map(|folder| folder.join("tabs")) else { return };
        let mut tabs = String::new();
        for tab in state.tabs.iter().filter(|tab| state.settings.restore && !tab.private) {
            if let Some(address) = tab.last.as_ref().or(tab.requested.as_ref()) {
                let mark = if state.tabs.is_active(tab.page) { ACTIVE } else { "" };
                tabs += &format!("{mark}{}\n", address.display());
            }
        }
        // If it fails, the next change tries again. It is not worth a message each time.
        if tabs != state.saved_tabs && write_private(&file, &tabs).is_ok() {
            state.saved_tabs = tabs;
        }
    }

    pub(super) fn remember_closed(&self, page: PageId) {
        let mut state = self.state.borrow_mut();
        let Some(tab) = state.tabs.get(page).filter(|tab| !tab.private) else { return };
        let address = tab.last.clone().or(tab.requested.clone().filter(|_| tab.requested_by_user));
        let index = state.tabs.position(page);
        if let Some((index, address)) = index.zip(address) {
            state.closed.push((index, address));
            if state.closed.len() > MAX_CLOSED {
                state.closed.remove(0);
            }
        }
    }

    pub(super) fn remember_visit(&self, page: PageId) {
        let Ok(shown) = self.engine.page_state(page) else { return };
        let Some(address) = shown.address else { return };
        if self.with_tab(page, |tab| tab.private) != Some(false) {
            return;
        }
        let title = shown.title.display_line(MAX_TITLE);
        let result = self.state.borrow_mut().library.visited(&address, &title, now());
        self.not_saved(result, "history");
    }

    pub(super) fn clear_history(&self) {
        let result = self.state.borrow_mut().library.clear_history();
        self.state.borrow_mut().closed.clear();
        match result {
            Ok(()) => self.tell(None, Message::new("The history is empty now.")),
            Err(_) => self.not_saved(result, "history"),
        }
    }

    pub(super) fn toggle_bookmark(&self, page: PageId) {
        let Ok(shown) = self.engine.page_state(page) else { return };
        let Some(address) = shown.address else { return };
        let title = shown.title.display_line(MAX_TITLE);
        let result = self.state.borrow_mut().library.toggle_bookmark(&address, &title, now());
        self.not_saved(result, "bookmark");
    }

    /// Looks for pages that fit to what the user types. Nothing leaves this Mac before the
    /// user presses Enter. In a private tab, nobody who looks at the screen learns where the
    /// user has been.
    pub(super) fn suggest(&self, typed: String) {
        let mut state = self.state.borrow_mut();
        let private = state.tabs.active().is_none_or(|tab| tab.private);
        let max = if private { 0 } else { MAX_SUGGESTIONS };
        let list = state.library.suggest(&typed, max);
        let enter = Enter::new(&typed, &state.settings.search);
        state.suggestions = Some(Suggestions { typed, enter, list, selected: None });
    }

    /// Turns a protection off or on for the site on screen. The page is not loaded again
    /// without the user, because that could send a form a second time.
    pub(super) fn set_exception(
        &self,
        page: PageId,
        allow: bool,
        what: &str,
        list: impl Fn(&mut Exceptions) -> &mut Vec<String>,
    ) {
        let address = self.engine.page_state(page).ok().and_then(|now| now.address);
        let Some(address) = address.filter(|address| !address.is_blank()) else { return };
        let host = host_name(&address);
        let change = |exceptions: &mut Exceptions| {
            let list = list(exceptions);
            // Also names that cover this one. Otherwise nothing would change.
            list.retain(|name| !covers(name, &host));
            if allow {
                list.push(host.clone());
            }
        };
        let mut state = self.state.borrow_mut();
        change(&mut state.exceptions);
        let mut saved = Ok(());
        if state.tabs.get(page).is_some_and(|tab| !tab.private) {
            change(&mut state.settings.exceptions);
            if let Some(folder) = &state.folder {
                saved = state.settings.save_exceptions(&folder.join("settings.conf"));
            }
        }
        let exceptions = state.exceptions.clone();
        drop(state);
        self.engine.set_exceptions(exceptions);
        let now = if allow { "allowed" } else { "blocked" };
        let text = format!("{what} are {now} on {} after a reload.", short_host(&host));
        self.tell(Some(page), Message::new(text).with_button("Reload", Command::Reload));
        self.not_saved(saved, "setting");
    }

    fn not_saved(&self, result: std::io::Result<()>, what: &str) {
        if let Err(error) = result {
            self.tell(None, Message::new(format!("The {what} was not saved: {error}.")));
        }
    }
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |time| time.as_secs())
}

/// The host without a port.
pub(super) fn host_name(address: &WebAddress) -> String {
    let url = url::Url::parse(address.as_str());
    url.ok().and_then(|url| url.host_str().map(str::to_owned)).unwrap_or_default()
}

pub(super) fn allows(names: &[String], host: &str) -> bool {
    names.iter().any(|name| covers(name, host))
}

/// True for the same host and for its subdomains.
fn covers(name: &str, host: &str) -> bool {
    host.strip_suffix(name).is_some_and(|rest| rest.is_empty() || rest.ends_with('.'))
}

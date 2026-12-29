// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What the window shows, and the words in it.

use std::rc::Rc;

use queen_engine::{LoadError, LoadErrorKind, PageId, PageState, Untrusted, WebAddress};

use super::memory::{allows, host_name};
use super::{Command, Shell};
use crate::address::{self, Input};
use crate::library::Entry;
use crate::settings::SearchEngine;
use crate::tabs::{Dialog, Find, Tab};

pub(super) const MAX_TITLE: usize = 80;
/// Pages in the History menu.
const MAX_RECENT: usize = 15;
pub(super) const MAX_HOST: usize = 45;

/// Everything the window shows.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ViewModel {
    pub tabs: Vec<TabView>,
    pub can_go_back: bool,
    pub can_go_forward: bool,
    pub loading: bool,
    /// The site of the page that is on screen now, never of one that is loading.
    pub site: Option<Site>,
    /// A page is on screen, but does not tell which one it is.
    pub unconfirmed: bool,
    pub address: String,
    /// True if `address` is only what the user asked for. Another page, or none, is
    /// on screen.
    pub address_pending: bool,
    /// Changes when the address must replace what the user is typing.
    pub address_version: u64,
    /// While the user types in the address bar.
    pub suggestions: Option<Suggestions>,
    /// No page has been on screen in this tab, so our own background covers the area.
    pub blank: bool,
    /// Our start view is on that background.
    pub start: bool,
    /// The tab on screen is private.
    pub private: bool,
    /// Who gets the words if the user searches.
    pub search: String,
    pub bookmarks: Rc<Vec<Entry>>,
    /// The page on screen is one of them.
    pub bookmarked: bool,
    /// The pages that were visited last. Empty while a private tab is on screen.
    pub recent: Vec<Entry>,
    pub find: Option<Find>,
    /// In percent, if it is not the normal size.
    pub zoom: Option<u32>,
    /// If trackers are blocked, apart from the exceptions. Nothing if it is not known yet.
    pub blocks_trackers: Option<bool>,
    /// Hosts that the page on screen was not allowed to load from.
    pub blocked: Vec<String>,
    /// The same for all pages since the start.
    pub blocked_total: usize,
    /// The panel with the protections of the site is open.
    pub shield: bool,
    pub trackers_allowed: bool,
    pub calls_allowed: bool,
    pub message: Option<Message>,
    pub dialog: Option<Dialog>,
    /// The place for the assistant is open.
    pub assistant: bool,
}

impl ViewModel {
    /// If no trackers are blocked on any site: that, and why.
    pub fn no_blocking(&self) -> Option<[&'static str; 2]> {
        match self.blocks_trackers {
            Some(true) => None,
            Some(false) => {
                Some(["Trackers are not blocked.", "The list of trackers could not be loaded."])
            }
            None => {
                Some(["Trackers are not blocked yet.", "The list of trackers is being prepared."])
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct TabView {
    pub page: PageId,
    /// The page that opened this tab.
    pub opener: Option<PageId>,
    pub title: String,
    /// The site that the tab shows, or will show. It is not a proof of anything.
    pub host: Option<String>,
    pub active: bool,
    pub private: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Site {
    pub host: String,
    pub encrypted: bool,
}

/// One line for the user, maybe with a button.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Message {
    pub text: String,
    pub button: Option<(&'static str, Command)>,
}

impl Message {
    pub fn new(text: impl Into<String>) -> Self {
        Self { text: text.into(), button: None }
    }

    pub fn with_button(self, label: &'static str, command: Command) -> Self {
        Self { button: Some((label, command)), ..self }
    }
}

/// What the user can open while typing.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Suggestions {
    pub typed: String,
    /// The first row. Nothing if the text cannot be opened.
    pub enter: Option<Enter>,
    /// Bookmarks and visited pages that fit to the text.
    pub list: Vec<Entry>,
    /// Chosen with the arrow keys. Without it, Enter takes the typed text.
    pub selected: Option<usize>,
}

/// What Enter does with the typed text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Enter {
    pub text: String,
    pub note: String,
    pub search: bool,
}

impl Enter {
    pub(super) fn new(typed: &str, search: &SearchEngine) -> Option<Self> {
        let clean = |text: String| Untrusted::new(text).display_line(MAX_TITLE);
        match address::parse(typed) {
            Input::Search(words) => {
                let note = format!("Search with {}", search.name());
                Some(Self { text: clean(words), note, search: true })
            }
            Input::Address(address) => {
                let note = "Open this address".into();
                Some(Self { text: clean(address.display()), note, search: false })
            }
            Input::Empty | Input::Refused(_) => None,
        }
    }
}

impl Suggestions {
    /// What the address bar must say.
    pub fn text(&self) -> &str {
        let selected = self.selected.and_then(|index| self.list.get(index));
        selected.map_or(&self.typed, |entry| entry.address.as_str())
    }

    /// Goes to the next one. After the last one comes what the user typed.
    pub(super) fn step(&mut self, forward: bool) {
        let last = self.list.len().checked_sub(1);
        self.selected = match self.selected {
            None if forward => last.map(|_| 0),
            None => last,
            Some(index) if forward => Some(index + 1).filter(|next| Some(*next) <= last),
            Some(index) => index.checked_sub(1),
        };
    }

    /// Takes the list away, but not what the user typed. False if there was none.
    pub(super) fn close(&mut self) -> bool {
        self.selected = None;
        let enter = self.enter.take().is_some();
        !std::mem::take(&mut self.list).is_empty() || enter
    }
}

impl Shell {
    pub(super) fn view(&self) -> ViewModel {
        let state = self.state.borrow();
        let tabs = state.tabs.iter().map(|tab| {
            let page = self.engine.page_state(tab.page).ok();
            TabView {
                page: tab.page,
                opener: tab.opener,
                title: title(tab, page.as_ref()),
                host: host(tab, page.as_ref()),
                active: state.tabs.is_active(tab.page),
                private: tab.private,
            }
        });
        let mut view = ViewModel {
            tabs: tabs.collect(),
            address_version: state.address_version,
            suggestions: state.suggestions.clone(),
            search: state.settings.search.name(),
            bookmarks: state.library.bookmarks().clone(),
            blocks_trackers: self.engine.blocks_trackers(),
            blocked_total: state.blocked_total,
            shield: state.shield,
            assistant: state.assistant,
            ..ViewModel::default()
        };
        let Some(tab) = state.tabs.active() else { return view };
        if let Ok(page) = self.engine.page_state(tab.page) {
            view.can_go_back = page.can_go_back;
            view.can_go_forward = page.can_go_forward;
            view.loading = page.loading;
            view.site = page.address.as_ref().and_then(|address| {
                Some(Site { host: address.host()?, encrypted: page.encrypted })
            });
            view.unconfirmed = page.unconfirmed;
            // An address that a page asked for is not shown before it is on screen.
            let asked = tab.requested.as_ref().filter(|_| tab.requested_by_user);
            view.address_pending = asked.is_some();
            let address = asked.or(page.address.as_ref());
            // The user must see that nobody stands behind a window that a page fills.
            view.address = address
                .filter(|address| !address.is_blank() || tab.opener.is_some())
                .map(WebAddress::display)
                .unwrap_or_default();
            if let Some(address) = &page.address {
                let host = host_name(address);
                view.bookmarked = state.library.is_bookmarked(address);
                view.trackers_allowed = allows(&state.exceptions.trackers, &host);
                view.calls_allowed = allows(&state.exceptions.calls, &host);
            }
            view.blocked = page.blocked;
        }
        view.blank = tab.blank;
        view.start = tab.blank && tab.requested.is_none();
        view.private = tab.private;
        view.recent = state.library.recent(if tab.private { 0 } else { MAX_RECENT });
        view.find = tab.find.clone();
        view.zoom = (tab.zoom != 1.0).then_some((tab.zoom * 100.0).round() as u32);
        view.message = tab.message.clone();
        view.dialog = tab.dialogs.first().cloned();
        view
    }
}

fn title(tab: &Tab, page: Option<&PageState>) -> String {
    let title = page.map(|page| page.title.display_line(MAX_TITLE)).unwrap_or_default();
    if !title.is_empty() {
        return title;
    }
    match host(tab, page) {
        Some(host) => short_host(&host),
        None if page.is_some_and(|page| page.loading) => "Loading…".into(),
        None if tab.private => "Private tab".into(),
        None => "New tab".into(),
    }
}

fn host(tab: &Tab, page: Option<&PageState>) -> Option<String> {
    // Before the first page, the tab is named after what the user wants to see.
    let wanted = tab.requested.as_ref().filter(|_| tab.blank);
    page.and_then(|page| page.address.as_ref()).or(wanted)?.host()
}

/// The host of a frame's origin, for "this site says" texts.
pub(super) fn site_name(origin: &Untrusted<String>) -> String {
    let host = WebAddress::parse(origin.raw()).ok().and_then(|address| address.host());
    host.map_or_else(|| "This page".into(), |host| short_host(&host))
}

/// The start of a very long host is left out. The end says who owns the site.
pub fn short_host(host: &str) -> String {
    let length = host.chars().count();
    if length <= MAX_HOST {
        return host.to_owned();
    }
    let end: String = host.chars().skip(length - MAX_HOST).collect();
    format!("…{end}")
}

pub(super) fn explain(host: Option<&str>, error: &LoadError) -> String {
    let host = &host.map_or_else(|| "the page".into(), short_host);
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

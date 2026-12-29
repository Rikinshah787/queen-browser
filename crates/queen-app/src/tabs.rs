// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The list of tabs. It has no knowledge of the engine or the window.

use queen_engine::{DialogId, DialogKind, PageId, WebAddress};

use crate::shell::Message;

/// A question from a page that waits for the user.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Dialog {
    pub id: DialogId,
    pub kind: DialogKind,
    /// The site that asks, as the engine names it.
    pub origin: String,
    /// Its name, cleaned for our own interface.
    pub site: String,
    pub text: String,
    /// This site has asked so often that the user may want no more of it.
    pub may_stop: bool,
}

/// How often a site has asked something since the user last chose where to go.
#[derive(Clone, Debug, Default)]
pub struct Asked {
    pub origin: String,
    pub times: u32,
    /// The user does not want to see more.
    pub stopped: bool,
}

/// A search in the page of a tab.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Find {
    pub text: String,
    /// The text is not in the page.
    pub missing: bool,
}

#[derive(Clone, Debug)]
pub struct Tab {
    pub page: PageId,
    /// The page that opened this tab. It can be closed by now.
    pub opener: Option<PageId>,
    /// It belongs to the temporary session, and we remember nothing about it.
    pub private: bool,
    /// No page opened this tab, and none has been on screen in it. Only then may our own
    /// start view take its place.
    pub blank: bool,
    /// A tab of the last time, which loads when the user looks at it.
    pub asleep: bool,
    /// It loads as soon as the engine can block trackers.
    pub waits: bool,
    /// The last address that was on screen, for opening this tab again.
    pub last: Option<WebAddress>,
    /// The page on screen is in the history.
    pub visited: bool,
    /// How many of the hosts that are blocked for this page we have counted.
    pub counted: usize,
    pub zoom: f64,
    pub find: Option<Find>,
    /// What this tab was asked to open, until a page replaces the old one.
    pub requested: Option<WebAddress>,
    /// False if a page asked for it. Then the user did not see or choose the address.
    pub requested_by_user: bool,
    /// The page on screen has already stopped this load of the user once.
    pub stopped_before: bool,
    /// A new page has already taken over the tab for this load.
    pub fresh: bool,
    /// While the user's load was under way, something wanted to open a local address
    /// and was refused: a redirect of that load, or the page on screen.
    pub local_refused: bool,
    /// One line for the user about this tab.
    pub message: Option<Message>,
    pub dialogs: Vec<Dialog>,
    pub asked: Vec<Asked>,
    /// The user has chosen where to go. The next page may ask questions again.
    pub ask_again: bool,
}

impl Tab {
    fn new(page: PageId, opener: Option<PageId>) -> Self {
        Self {
            page,
            opener,
            private: false,
            blank: opener.is_none(),
            asleep: false,
            waits: false,
            last: None,
            visited: false,
            counted: 0,
            zoom: 1.0,
            find: None,
            requested: None,
            requested_by_user: false,
            stopped_before: false,
            fresh: false,
            local_refused: false,
            message: None,
            dialogs: Vec::new(),
            asked: Vec::new(),
            ask_again: false,
        }
    }
}

/// Questions of one tab that can wait at the same time. Frames can ask as well.
const MAX_WAITING: usize = 10;
const MAX_ASKING_SITES: usize = 50;

impl Tab {
    /// Adds a question. False if the user must not see it.
    pub fn ask(&mut self, mut dialog: Dialog) -> bool {
        let index = self.asked.iter().position(|asked| asked.origin == dialog.origin);
        let index = index.unwrap_or_else(|| {
            self.asked.push(Asked { origin: dialog.origin.clone(), ..Asked::default() });
            self.asked.len() - 1
        });
        let asked = &mut self.asked[index];
        asked.times += 1;
        dialog.may_stop = asked.times > 2;
        // Someone with that many sites only wants to start counting again.
        if asked.stopped || index >= MAX_ASKING_SITES || self.dialogs.len() >= MAX_WAITING {
            self.asked.truncate(MAX_ASKING_SITES);
            return false;
        }
        self.dialogs.push(dialog);
        true
    }
}

/// Exactly one tab is active, unless there are none.
#[derive(Debug, Default)]
pub struct Tabs {
    list: Vec<Tab>,
    active: usize,
}

impl Tabs {
    pub fn is_empty(&self) -> bool {
        self.list.is_empty()
    }

    pub fn iter(&self) -> impl Iterator<Item = &Tab> {
        self.list.iter()
    }

    pub fn active(&self) -> Option<&Tab> {
        self.list.get(self.active)
    }

    pub fn active_mut(&mut self) -> Option<&mut Tab> {
        self.list.get_mut(self.active)
    }

    pub fn is_active(&self, page: PageId) -> bool {
        self.active().is_some_and(|tab| tab.page == page)
    }

    pub fn get(&self, page: PageId) -> Option<&Tab> {
        self.list.iter().find(|tab| tab.page == page)
    }

    pub fn get_mut(&mut self, page: PageId) -> Option<&mut Tab> {
        self.list.iter_mut().find(|tab| tab.page == page)
    }

    /// Adds a tab at a place, or at the end. The first tab becomes active.
    pub fn insert(&mut self, index: usize, page: PageId, private: bool) {
        let index = index.min(self.list.len());
        if index <= self.active && !self.list.is_empty() {
            self.active += 1;
        }
        self.list.insert(index, Tab { private, ..Tab::new(page, None) });
    }

    /// Adds a tab to the right of the tab that opened it. It is private if that one is.
    pub fn add_after(&mut self, opener: PageId, page: PageId) {
        let Some(index) = self.position(opener) else { return };
        let private = self.list[index].private;
        self.list.insert(index + 1, Tab { private, ..Tab::new(page, Some(opener)) });
        if self.active > index {
            self.active += 1;
        }
    }

    /// Gives a tab a new, empty page.
    pub fn replace(&mut self, old: PageId, new: PageId) {
        for tab in &mut self.list {
            if tab.opener == Some(old) {
                tab.opener = Some(new);
            }
            if tab.page == old {
                let (private, zoom, last) = (tab.private, tab.zoom, tab.last.take());
                *tab = Tab { private, zoom, last, ..Tab::new(new, tab.opener) };
            }
        }
    }

    /// Removes a tab. If it was active, the tab that opened it becomes active, or
    /// the one to its right, or the one to its left if it was the last.
    pub fn remove(&mut self, page: PageId) -> bool {
        let Some(index) = self.position(page) else { return false };
        let was_active = index == self.active;
        let removed = self.list.remove(index);
        if let Some(opener) = removed.opener.and_then(|opener| self.position(opener))
            && was_active
        {
            self.active = opener;
            return true;
        }
        if index < self.active || self.active == self.list.len() {
            self.active = self.active.saturating_sub(1);
        }
        true
    }

    pub fn select(&mut self, page: PageId) -> bool {
        self.position(page).is_some_and(|index| self.select_index(index))
    }

    /// False if there is no such tab.
    pub fn select_index(&mut self, index: usize) -> bool {
        let exists = index < self.list.len();
        if exists {
            self.active = index;
        }
        exists
    }

    pub fn select_last(&mut self) {
        self.active = self.list.len().saturating_sub(1);
    }

    pub fn select_next(&mut self) {
        if !self.list.is_empty() {
            self.active = (self.active + 1) % self.list.len();
        }
    }

    pub fn select_previous(&mut self) {
        if !self.list.is_empty() {
            self.active = (self.active + self.list.len() - 1) % self.list.len();
        }
    }

    pub fn position(&self, page: PageId) -> Option<usize> {
        self.list.iter().position(|tab| tab.page == page)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn page(n: u64) -> PageId {
        PageId::from_raw(n)
    }

    /// Tabs 1, 2 and 3.
    fn three(active: u64) -> Tabs {
        let mut tabs = Tabs::default();
        (1..=3).for_each(|n| tabs.insert(usize::MAX, page(n), false));
        assert!(tabs.select(page(active)));
        tabs
    }

    fn state(tabs: &Tabs) -> (Vec<u64>, Option<u64>) {
        (tabs.iter().map(|t| t.page.raw()).collect(), tabs.active().map(|t| t.page.raw()))
    }

    #[test]
    fn closing_the_active_tab_goes_right_then_left() {
        let mut tabs = three(2);
        assert!(tabs.remove(page(2)));
        assert_eq!(state(&tabs), (vec![1, 3], Some(3)));
        assert!(tabs.remove(page(3)));
        assert_eq!(state(&tabs), (vec![1], Some(1)));
        assert!(tabs.remove(page(1)));
        assert_eq!(state(&tabs), (vec![], None));
        assert!(!tabs.remove(page(1)));
    }

    #[test]
    fn closing_another_tab_keeps_the_active_one() {
        for (active, close) in [(2, 1), (2, 3), (3, 1), (1, 3)] {
            let mut tabs = three(active);
            assert!(tabs.remove(page(close)));
            assert_eq!(state(&tabs).1, Some(active), "active {active}, close {close}");
        }
    }

    #[test]
    fn new_tabs_from_a_page_open_next_to_it() {
        let mut tabs = three(3);
        tabs.add_after(page(1), page(9));
        assert_eq!(state(&tabs), (vec![1, 9, 2, 3], Some(3)));
        let blank = |tabs: &Tabs, n| tabs.get(page(n)).expect("tab").blank;
        assert!(blank(&tabs, 1) && !blank(&tabs, 9), "a page may use a blank window of its own");
    }

    #[test]
    fn a_tab_comes_back_to_its_place() {
        let mut tabs = three(2);
        tabs.insert(1, page(9), false);
        assert_eq!(state(&tabs), (vec![1, 9, 2, 3], Some(2)));
        tabs.insert(4, page(10), false);
        assert_eq!(state(&tabs), (vec![1, 9, 2, 3, 10], Some(2)));
    }

    #[test]
    fn private_tabs_open_private_tabs() {
        let mut tabs = three(1);
        tabs.insert(3, page(4), true);
        tabs.add_after(page(4), page(5));
        tabs.replace(page(5), page(6));
        let private: Vec<_> = tabs.iter().filter(|t| t.private).map(|t| t.page.raw()).collect();
        assert_eq!(private, [4, 6]);
    }

    #[test]
    fn a_new_page_takes_over_the_tab() {
        let mut tabs = three(1);
        tabs.add_after(page(1), page(9));
        tabs.replace(page(1), page(7));
        assert_eq!(state(&tabs), (vec![7, 9, 2, 3], Some(7)));
        // The tab that it opened still goes back to it.
        assert!(tabs.select(page(9)) && tabs.remove(page(9)));
        assert_eq!(state(&tabs).1, Some(7));
    }

    #[test]
    fn questions_have_limits() {
        let question = |n: u64, origin: &str| Dialog {
            id: DialogId::from_raw(n),
            kind: DialogKind::Alert,
            origin: origin.into(),
            site: String::new(),
            text: String::new(),
            may_stop: false,
        };
        let mut tab = Tab::new(page(1), None);
        for n in 1..=3 {
            assert!(tab.ask(question(n, "a")));
        }
        let offers: Vec<_> = tab.dialogs.iter().map(|d| d.may_stop).collect();
        assert_eq!(offers, [false, false, true]);
        // Another site is counted for itself.
        assert!(tab.ask(question(4, "b")) && !tab.dialogs[3].may_stop);
        tab.asked[0].stopped = true;
        assert!(!tab.ask(question(5, "a")) && tab.ask(question(6, "b")));
        // Not without end, and neither with ever new sites.
        for n in 0..20 {
            tab.ask(question(n, "c"));
        }
        assert_eq!(tab.dialogs.len(), MAX_WAITING);
        tab.dialogs.clear();
        let shown = (0..200).filter(|n| {
            let shown = tab.ask(question(*n, &n.to_string()));
            tab.dialogs.clear();
            shown
        });
        assert!(shown.count() < MAX_ASKING_SITES);
        assert_eq!(tab.asked.len(), MAX_ASKING_SITES);
    }

    #[test]
    fn switching() {
        let mut tabs = three(3);
        tabs.select_next();
        assert_eq!(state(&tabs).1, Some(1));
        tabs.select_previous();
        assert_eq!(state(&tabs).1, Some(3));
        assert!(tabs.select_index(1) && !tabs.select_index(3));
        assert_eq!(state(&tabs).1, Some(2));
        tabs.select_last();
        assert!(tabs.is_active(page(3)) && !tabs.select(page(8)));
    }

    #[test]
    fn empty_list_is_safe() {
        let mut tabs = Tabs::default();
        tabs.select_next();
        tabs.select_previous();
        tabs.select_last();
        assert!(tabs.is_empty() && tabs.active().is_none());
    }
}

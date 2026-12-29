// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The list of tabs. It has no knowledge of the engine or the window.

use queen_engine::{DialogId, DialogKind, PageId, WebAddress};

/// A question from a page that waits for the user.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Dialog {
    pub id: DialogId,
    pub kind: DialogKind,
    /// Cleaned for our own interface.
    pub site: String,
    pub text: String,
}

#[derive(Clone, Debug)]
pub struct Tab {
    pub page: PageId,
    /// The page that opened this tab. It can be closed by now.
    pub opener: Option<PageId>,
    /// What this tab was asked to open, until a page replaces the old one.
    pub requested: Option<WebAddress>,
    /// False if a page asked for it. Then the user did not see or choose the address.
    pub requested_by_user: bool,
    /// The page on screen has already stopped this load of the user once.
    pub stopped_before: bool,
    /// One line for the user about this tab.
    pub message: Option<String>,
    pub dialogs: Vec<Dialog>,
}

impl Tab {
    fn new(page: PageId, opener: Option<PageId>) -> Self {
        Self {
            page,
            opener,
            requested: None,
            requested_by_user: false,
            stopped_before: false,
            message: None,
            dialogs: Vec::new(),
        }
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

    pub fn get_mut(&mut self, page: PageId) -> Option<&mut Tab> {
        self.list.iter_mut().find(|tab| tab.page == page)
    }

    /// Adds a tab at the end. The first tab becomes active.
    pub fn add_last(&mut self, page: PageId) {
        self.list.push(Tab::new(page, None));
    }

    /// Adds a tab to the right of the tab that opened it.
    pub fn add_after(&mut self, opener: PageId, page: PageId) {
        let Some(index) = self.position(opener) else { return self.add_last(page) };
        self.list.insert(index + 1, Tab::new(page, Some(opener)));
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
                *tab = Tab::new(new, tab.opener);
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

    fn position(&self, page: PageId) -> Option<usize> {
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
        (1..=3).for_each(|n| tabs.add_last(page(n)));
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
        tabs.add_after(page(77), page(10));
        assert_eq!(state(&tabs).0.last(), Some(&10));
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

// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Pages that fill the screen, for example with a video.
//!
//! Such a page can draw everything, also a false address bar. So our own sign says which
//! site it is. It lies over the page in a window of its own, where the page cannot reach it.

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use objc2::rc::Retained;
use objc2::{MainThreadMarker, MainThreadOnly};
use objc2_app_kit::{
    NSBackingStoreType, NSColor, NSPanel, NSScreen, NSScreenSaverWindowLevel, NSTextField,
    NSWindow, NSWindowCollectionBehavior, NSWindowStyleMask,
};
use objc2_foundation::{NSPoint, NSRect};
use queen_engine::{Engine, PageId};
use queen_engine_webkit::native::after;

use super::{BrowserWindow, layout};
use crate::shell::{TabView, Window, short_host};

const SHOWN_FOR: Duration = Duration::from_secs(4);

pub struct FullScreenSign {
    panel: Retained<NSPanel>,
    text: Retained<NSTextField>,
    /// How often it was shown. An old timer must not hide it too early.
    times: Rc<Cell<u64>>,
}

impl FullScreenSign {
    pub fn new(mtm: MainThreadMarker) -> Self {
        let text = layout::label(16.0, mtm);
        let row = layout::row(&[&text], 0.0, mtm);
        layout::padding(&row, 12.0, 20.0);
        let panel = NSPanel::initWithContentRect_styleMask_backing_defer(
            NSPanel::alloc(mtm),
            NSRect::ZERO,
            NSWindowStyleMask::Borderless | NSWindowStyleMask::NonactivatingPanel,
            NSBackingStoreType::Buffered,
            true,
        );
        panel.setContentView(Some(&layout::card(&row, mtm)));
        panel.setOpaque(false);
        panel.setBackgroundColor(Some(&NSColor::clearColor()));
        panel.setIgnoresMouseEvents(true);
        panel.setHidesOnDeactivate(false);
        // Higher than every window of WebKit, and also on the screen that a full-screen window
        // has for itself.
        panel.setLevel(NSScreenSaverWindowLevel);
        panel.setCollectionBehavior(
            NSWindowCollectionBehavior::CanJoinAllSpaces
                | NSWindowCollectionBehavior::FullScreenAuxiliary,
        );
        Self { panel, text, times: Rc::default() }
    }

    fn show(&self, site: &str, screen: &NSScreen) {
        layout::set_text(&self.text, &format!("{site} is in full screen. Press Esc to leave."));
        let Some(card) = self.panel.contentView() else { return };
        let (size, area) = (card.fittingSize(), screen.frame());
        // Below the camera, if the screen has one.
        let top = area.origin.y + area.size.height - screen.safeAreaInsets().top - 40.0;
        let left = area.origin.x + (area.size.width - size.width) / 2.0;
        let place = NSRect::new(NSPoint::new(left, top - size.height), size);
        self.panel.setFrame_display(place, true);
        self.panel.orderFrontRegardless();

        let time = self.times.get() + 1;
        self.times.set(time);
        let (panel, times) = (self.panel.clone(), self.times.clone());
        after(SHOWN_FOR, move || {
            if times.get() == time {
                panel.orderOut(None);
            }
        });
    }
}

impl BrowserWindow {
    /// WebKit calls this at each step when a page begins to fill the screen and when it ends.
    pub(super) fn full_screen_changed(self: &Rc<Self>, page: PageId) {
        if !self.engine.is_full_screen(page) {
            self.sign.panel.orderOut(None);
            // WebKit has more to do first.
            let this = self.clone();
            return after(Duration::ZERO, move || this.put_back(page));
        }
        if self.active_page() != Some(page) || self.shown.borrow().dialog.is_some() {
            return self.engine.leave_full_screen(page);
        }
        let address = self.engine.page_state(page).ok().and_then(|state| state.address);
        let host = address.and_then(|address| address.host());
        let site = host.map_or_else(|| "This page".to_owned(), |host| short_host(&host));
        if let Some(screen) = self.window.screen() {
            self.sign.show(&site, &screen);
        }
    }

    /// When full screen has ended, the page and the keyboard are where they belong. If the page
    /// ends it, WebKit puts the page back. If we do, WebKit closes its window with the page in it.
    fn put_back(&self, page: PageId) {
        let Ok(view) = self.engine.view(page) else { return };
        if !self.engine.is_full_screen_over(page) {
            return;
        }
        if !view.isDescendantOf(&self.content) {
            self.page_opened(page);
            let focus = self.window.firstResponder();
            let is_free = focus.is_none_or(|focus| focus.downcast_ref::<NSWindow>().is_some());
            if is_free && self.active_page() == Some(page) {
                self.focus_page(page);
            }
        }
        self.share_keyboard(page, false);
    }

    /// What needs the user is in this window, and a page in full screen covers it.
    pub fn leave_full_screen(&self, which: impl Fn(&TabView) -> bool) {
        // The borrow ends first, because WebKit calls us back.
        let mut tabs = self.shown.borrow().tabs.clone();
        tabs.retain(which);
        tabs.iter().for_each(|tab| self.engine.leave_full_screen(tab.page));
    }

    /// What the sign over a page in full screen says now, for tests.
    pub fn full_screen_sign(&self) -> Option<String> {
        self.sign.panel.isVisible().then(|| self.sign.text.stringValue().to_string())
    }
}

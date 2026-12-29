// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The row of tabs. It takes the place of the title bar.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2_app_kit::{
    NSButton, NSCellImagePosition, NSColor, NSFont, NSLayoutConstraintOrientation, NSLineBreakMode,
    NSShadow, NSStackView, NSStackViewDistribution, NSTextAlignment, NSView,
};
use objc2_foundation::{NSEdgeInsets, NSSize, NSString};
use queen_engine::PageId;
use queen_engine_webkit::native::{HoverBox, click, on_action};

use super::{Commands, Stack, layout, palette};
use crate::shell::{Command, TabView};

const MAX_WIDTH: f64 = 220.0;
/// The button adds 2 points, so there are 6 between the icon and the title.
const ICON_MARGIN: f64 = 4.0;
/// In a narrower tab, a click on the tab could too easily hit a close button that has just
/// appeared under the pointer.
const MIN_WIDTH_FOR_CLOSE: f64 = 90.0;
/// In a narrower tab, there is only room for the icon and the first letters.
const MIN_WIDTH_WHEN_ACTIVE: f64 = 64.0;

struct Item {
    page: PageId,
    frame: Retained<HoverBox>,
    title: Retained<NSButton>,
    close: Retained<NSButton>,
    /// Around the close button.
    corner: Retained<HoverBox>,
    /// What it shows now.
    shown: RefCell<Option<TabView>>,
    active: Cell<bool>,
    hovered: Cell<bool>,
}

impl Item {
    fn show(&self, tab: &TabView) {
        if self.shown.borrow().as_ref() == Some(tab) {
            return;
        }
        let title = NSString::from_str(&tab.title);
        self.title.setTitle(&title);
        self.title.setToolTip(Some(&title));
        let icon = match &tab.host {
            _ if tab.private => palette::symbol_of("eye.slash.fill", "Private", 11.0, 0.0),
            None => Some(palette::crown(15.0, &palette::crown_red())),
            host => palette::tile(host.as_deref(), 15.0),
        };
        let icon = icon.map(|icon| palette::with_margin(&icon, ICON_MARGIN));
        self.title.setImage(icon.as_deref());
        self.active.set(tab.active);
        *self.shown.borrow_mut() = Some(tab.clone());
    }

    /// The active tab is a raised surface. The others are only words until the pointer
    /// comes.
    fn paint(&self) {
        let (active, hovered) = (self.active.get(), self.hovered.get());
        let fill = match (active, hovered) {
            (true, _) => palette::raised(),
            (false, true) => palette::light(),
            (false, false) => NSColor::clearColor(),
        };
        self.frame.setFillColor(&fill);
        self.frame.setShadow(active.then(shadow).as_deref());
        let text = if active { NSColor::labelColor() } else { palette::quiet() };
        self.title.setContentTintColor(Some(&text));
        let least = if active { MIN_WIDTH_WHEN_ACTIVE } else { MIN_WIDTH_FOR_CLOSE };
        let wide = self.frame.frame().size.width >= least;
        self.corner.setHidden(!(active || hovered) || !wide);
    }
}

fn shadow() -> Retained<NSShadow> {
    let shadow = NSShadow::new();
    shadow.setShadowColor(Some(&NSColor::blackColor().colorWithAlphaComponent(0.15)));
    shadow.setShadowBlurRadius(2.0);
    shadow.setShadowOffset(NSSize::new(0.0, -1.0));
    shadow
}

/// Sets the empty space at the left of the tabs.
pub fn set_left(row: &NSStackView, left: f64) {
    row.setEdgeInsets(NSEdgeInsets { top: 0.0, left, bottom: 0.0, right: 10.0 });
}

pub struct TabStrip {
    pub view: Stack,
    /// Only the tabs, without the "new tab" button.
    row: Stack,
    items: RefCell<Vec<Rc<Item>>>,
    commands: Commands,
    mtm: MainThreadMarker,
}

impl TabStrip {
    /// `left` is the space that the buttons of the window need.
    pub fn new(commands: Commands, left: f64, height: f64, mtm: MainThreadMarker) -> Self {
        let row = NSStackView::new(mtm);
        row.setSpacing(4.0);
        row.setDistribution(NSStackViewDistribution::FillEqually);
        // Many tabs share the space instead of making the window wider.
        row.setContentCompressionResistancePriority_forOrientation(
            200.0,
            NSLayoutConstraintOrientation::Horizontal,
        );
        let add = layout::symbol_button("plus", "New tab", mtm);
        layout::width(&add, 28.0);
        let new_tab = commands.clone();
        on_action(&add, move || new_tab.send(Command::NewTab));

        let view = layout::row(&[&row, &add, &layout::gap(mtm)], 6.0, mtm);
        set_left(&view, left);
        layout::height(&view, height);
        Self { view, row, items: RefCell::default(), commands, mtm }
    }

    pub fn show(&self, tabs: &[TabView]) {
        let mut items = self.items.borrow_mut();
        items.retain(|item| {
            let open = tabs.iter().any(|tab| tab.page == item.page);
            if !open {
                item.frame.removeFromSuperview();
            }
            open
        });
        // The order of the remaining tabs never changes, so only new ones need a place.
        for (index, tab) in tabs.iter().enumerate() {
            if items.get(index).is_none_or(|item| item.page != tab.page) {
                let item = self.new_item(tab.page);
                self.row.insertArrangedSubview_atIndex(&item.frame, index as isize);
                items.insert(index, item);
            }
            items[index].show(tab);
        }
        // How a tab looks also depends on the room that it has now.
        self.view.layoutSubtreeIfNeeded();
        items.iter().for_each(|item| item.paint());
    }

    /// There is a new icon.
    pub fn draw_icons(&self) {
        for item in self.items.borrow().iter() {
            let shown = item.shown.take();
            shown.iter().for_each(|tab| item.show(tab));
        }
    }

    fn new_item(&self, page: PageId) -> Rc<Item> {
        let mtm = self.mtm;
        let title = NSButton::new(mtm);
        title.setBordered(false);
        title.setFont(Some(&NSFont::systemFontOfSize(12.0)));
        title.setAlignment(NSTextAlignment::Left);
        title.setLineBreakMode(NSLineBreakMode::ByTruncatingTail);
        title.setImagePosition(NSCellImagePosition::ImageLeading);
        title.setImageHugsTitle(true);
        // The title comes from a page and must not decide the size of anything.
        layout::hug(&title, 1.0);
        layout::resist(&title, 1.0, 1.0);
        let select = self.commands.clone();
        on_action(&title, move || select.send(Command::SelectTab(page)));

        let close = layout::symbol_button("xmark", "Close tab", mtm);
        close.setBordered(false);
        close.setImage(palette::symbol_of("xmark", "Close tab", 9.0, 0.23).as_deref());
        let close_tab = self.commands.clone();
        on_action(&close, move || close_tab.send(Command::CloseTab(page)));
        let corner = HoverBox::new(mtm);
        layout::surface(&corner, &close, &NSColor::clearColor(), 5.0);
        layout::width(&corner, 18.0);
        layout::height(&corner, 18.0);
        corner.on_hover(palette::light_up);

        let content = layout::row(&[&title, &corner], 2.0, mtm);
        content.setEdgeInsets(NSEdgeInsets { top: 0.0, left: 3.0, bottom: 0.0, right: 5.0 });
        // A click anywhere in the tab selects it.
        title.heightAnchor().constraintEqualToAnchor(&content.heightAnchor()).setActive(true);
        let frame = HoverBox::new(mtm);
        layout::surface(&frame, &content, &NSColor::clearColor(), 8.0);
        frame.setWantsLayer(true);
        layout::height(&frame, 28.0);
        layout::width_up_to(&frame, MAX_WIDTH);

        let (active, hovered) = (Cell::new(false), Cell::new(false));
        let shown = RefCell::new(None);
        let item = Rc::new(Item { page, frame, title, close, corner, shown, active, hovered });
        let weak = Rc::downgrade(&item);
        item.frame.on_hover(move |_, inside| {
            if let Some(item) = weak.upgrade() {
                item.hovered.set(inside);
                item.paint();
            }
        });
        item
    }

    fn item(&self, index: usize) -> Option<Rc<Item>> {
        self.items.borrow().get(index).cloned()
    }

    pub fn titles(&self) -> Vec<String> {
        self.items.borrow().iter().map(|item| item.title.title().to_string()).collect()
    }

    /// The part of a tab that a person clicks to select it.
    pub fn title(&self, index: usize) -> Option<Retained<NSButton>> {
        self.item(index).map(|item| item.title.clone())
    }

    /// True if the title and the close button are inside their tab.
    pub fn contents_fit(&self) -> bool {
        self.items.borrow().iter().all(|item| {
            let tab = item.frame.bounds();
            let parts = [&item.title, &item.close];
            parts.iter().filter(|part| !part.isHiddenOrHasHiddenAncestor()).all(|view| {
                let part = view.convertRect_toView(view.bounds(), Some(&item.frame));
                part.size.width > 0.0
                    && part.origin.x >= 0.0
                    && part.origin.y >= 0.0
                    && part.origin.x + part.size.width <= tab.size.width
                    && part.origin.y + part.size.height <= tab.size.height
            })
        })
    }

    // The list must not be borrowed during a click, because the click changes it.
    pub fn click(&self, index: usize) {
        if let Some(item) = self.item(index) {
            click(&item.title);
        }
    }

    /// Moves the pointer there first, because the button is hidden before.
    pub fn click_close(&self, index: usize) {
        if let Some(item) = self.item(index) {
            item.frame.hover(true);
            click(&item.close);
        }
    }

    /// The row without the tabs, for tests of its empty part.
    pub fn row(&self) -> &NSView {
        &self.row
    }
}

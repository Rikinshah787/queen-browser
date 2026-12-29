// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The row of tabs.

use std::cell::RefCell;

use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2_app_kit::{
    NSBox, NSBoxType, NSButton, NSColor, NSFont, NSLayoutConstraintOrientation, NSLineBreakMode,
    NSStackView, NSStackViewDistribution, NSTextAlignment, NSView,
};
use objc2_foundation::NSString;
use queen_engine::PageId;
use queen_engine_webkit::native::{click, on_action};

use super::{Commands, Stack, layout};
use crate::shell::{Command, TabView};

const MAX_WIDTH: f64 = 220.0;

struct Item {
    page: PageId,
    frame: Retained<NSBox>,
    title: Retained<NSButton>,
    close: Retained<NSButton>,
}

pub struct TabStrip {
    pub view: Stack,
    /// Only the tabs, without the "new tab" button.
    row: Stack,
    items: RefCell<Vec<Item>>,
    commands: Commands,
    mtm: MainThreadMarker,
}

impl TabStrip {
    pub fn new(commands: Commands, mtm: MainThreadMarker) -> Self {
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
        let space = NSView::new(mtm);
        space.setContentHuggingPriority_forOrientation(
            1.0,
            NSLayoutConstraintOrientation::Horizontal,
        );

        let view = layout::row(&[&row, &add, &space], 4.0, mtm);
        layout::padding(&view, 4.0, 10.0);
        layout::height(&view, 36.0);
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
            let item = &items[index];
            let title = NSString::from_str(&tab.title);
            item.title.setTitle(&title);
            item.title.setToolTip(Some(&title));
            let color = if tab.active {
                NSColor::controlAccentColor().colorWithAlphaComponent(0.25)
            } else {
                NSColor::quaternaryLabelColor()
            };
            item.frame.setFillColor(&color);
        }
    }

    fn new_item(&self, page: PageId) -> Item {
        let mtm = self.mtm;
        let title = NSButton::new(mtm);
        title.setBordered(false);
        title.setFont(Some(&NSFont::systemFontOfSize(12.0)));
        title.setAlignment(NSTextAlignment::Left);
        title.setLineBreakMode(NSLineBreakMode::ByTruncatingTail);
        // The title comes from a page and must not decide the size of anything.
        title.setContentHuggingPriority_forOrientation(
            1.0,
            NSLayoutConstraintOrientation::Horizontal,
        );
        title.setContentCompressionResistancePriority_forOrientation(
            1.0,
            NSLayoutConstraintOrientation::Horizontal,
        );
        let select = self.commands.clone();
        on_action(&title, move || select.send(Command::SelectTab(page)));

        let close = layout::symbol_button("xmark", "Close tab", mtm);
        layout::width(&close, 16.0);
        let close_tab = self.commands.clone();
        on_action(&close, move || close_tab.send(Command::CloseTab(page)));

        let content = layout::row(&[&title, &close], 4.0, mtm);
        layout::padding(&content, 0.0, 8.0);
        let frame = NSBox::new(mtm);
        frame.setBoxType(NSBoxType::Custom);
        frame.setBorderWidth(0.0);
        frame.setCornerRadius(6.0);
        frame.setContentViewMargins(objc2_foundation::NSSize::ZERO);
        frame.setContentView(Some(&content));
        layout::fill(&content, &frame, 0.0, 0.0);
        layout::height(&frame, 26.0);
        let limit = frame.widthAnchor().constraintLessThanOrEqualToConstant(MAX_WIDTH);
        limit.setActive(true);
        let wish = frame.widthAnchor().constraintEqualToConstant(MAX_WIDTH);
        wish.setPriority(250.0);
        wish.setActive(true);
        Item { page, frame, title, close }
    }

    pub fn titles(&self) -> Vec<String> {
        self.items.borrow().iter().map(|item| item.title.title().to_string()).collect()
    }

    /// True if the title and the close button are inside their tab.
    pub fn contents_fit(&self) -> bool {
        self.items.borrow().iter().all(|item| {
            let tab = item.frame.bounds();
            [&item.title, &item.close].iter().all(|view| {
                let part = view.convertRect_toView(view.bounds(), Some(&item.frame));
                part.size.width > 0.0
                    && part.origin.x >= 0.0
                    && part.origin.y >= 0.0
                    && part.origin.x + part.size.width <= tab.size.width
                    && part.origin.y + part.size.height <= tab.size.height
            })
        })
    }

    // The borrow must end before the click, because the click changes the list.
    pub fn click(&self, index: usize) {
        let button = self.items.borrow().get(index).map(|item| item.title.clone());
        if let Some(button) = button {
            click(&button);
        }
    }

    pub fn click_close(&self, index: usize) {
        let button = self.items.borrow().get(index).map(|item| item.close.clone());
        if let Some(button) = button {
            click(&button);
        }
    }
}

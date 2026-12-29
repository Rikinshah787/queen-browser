// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What a new tab shows: a field for a search or an address, and the bookmarks. It is
//! made of our own views. A page can draw the same, but then the address bar names its site.

use std::cell::RefCell;

use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2_app_kit::{
    NSBox, NSButton, NSCellImagePosition, NSColor, NSFont, NSImageView, NSLayoutAttribute,
    NSLayoutConstraintOrientation, NSLineBreakMode, NSStackView, NSStackViewDistribution,
    NSTextAlignment, NSTextField, NSUserInterfaceLayoutOrientation, NSView,
};
use objc2_foundation::NSString;
use queen_engine_webkit::native::{AddressField, HoverBox, click, on_action};

use super::suggestions::SuggestionList;
use super::toolbar::{center_in, connect_field, prepare_field, show_ring, show_typed};
use super::{Commands, Stack, layout, palette};
use crate::brand;
use crate::library::Entry;
use crate::shell::{Command, ViewModel, short_host};

const WIDTH: f64 = 600.0;
const TILES_IN_A_ROW: usize = 6;
const MAX_TILES: usize = 12;
const HINT: &str = "Press ⌘D on a page to keep it here.";
const PRIVATE: &str = "When the last private tab closes, its history, cookies and site data \
    are gone.\nFiles you download stay.\nSites and your network can still see your visits.";

pub struct StartView {
    /// Covers the page area in our own colour.
    pub view: Retained<NSBox>,
    /// Hidden while the first page of the tab loads.
    column: Stack,
    crown: Retained<NSImageView>,
    pub field: Retained<AddressField>,
    pub suggestions: SuggestionList,
    /// Two rows of bookmarks.
    tiles: Stack,
    buttons: RefCell<Vec<Retained<NSButton>>>,
    note: Retained<NSTextField>,
    count: Retained<NSTextField>,
    commands: Commands,
    mtm: MainThreadMarker,
}

impl StartView {
    pub fn new(commands: &Commands, mtm: MainThreadMarker) -> Self {
        let crown = NSImageView::new(mtm);
        layout::height(&crown, 64.0);

        let field = AddressField::new(mtm);
        prepare_field(&field, 17.0);
        let glass = NSImageView::new(mtm);
        glass.setImage(palette::symbol("magnifyingglass", "").as_deref());
        glass.setContentTintColor(Some(&palette::quiet()));
        let inside = NSView::new(mtm);
        inside.addSubview(&field);
        center_in(&field, &inside, 42.0);
        inside.addSubview(&glass);
        glass.setTranslatesAutoresizingMaskIntoConstraints(false);
        let left =
            glass.leadingAnchor().constraintEqualToAnchor_constant(&inside.leadingAnchor(), 16.0);
        left.setActive(true);
        let middle = glass.centerYAnchor().constraintEqualToAnchor(&inside.centerYAnchor());
        middle.setActive(true);
        let bar = NSBox::new(mtm);
        layout::surface(&bar, &inside, &palette::raised(), 14.0);
        layout::height(&bar, 50.0);
        show_ring(&bar, false);
        let ring = bar.clone();
        connect_field(&field, commands, move |typing| show_ring(&ring, typing));

        let tiles = column(12.0, mtm);
        // As wide as a row. If macOS may choose the width, the row is not always in the middle.
        tiles.setHuggingPriority_forOrientation(751.0, NSLayoutConstraintOrientation::Horizontal);
        let note = layout::label(13.0, mtm);
        note.setTextColor(Some(&palette::quiet()));
        note.setAlignment(NSTextAlignment::Center);
        note.setLineBreakMode(NSLineBreakMode::ByWordWrapping);
        note.setMaximumNumberOfLines(0);
        // The smallest window has room for this.
        note.setPreferredMaxLayoutWidth(440.0);
        let count = layout::label(12.0, mtm);
        count.setTextColor(Some(&palette::quiet()));

        let column = column(28.0, mtm);
        for view in [&*crown as &NSView, &bar, &tiles, &note, &count] {
            column.addArrangedSubview(view);
        }
        let ground = NSView::new(mtm);
        ground.addSubview(&column);
        column.setTranslatesAutoresizingMaskIntoConstraints(false);
        layout::width_up_to(&bar, WIDTH);
        for constraint in [
            column.centerXAnchor().constraintEqualToAnchor(&ground.centerXAnchor()),
            column.topAnchor().constraintGreaterThanOrEqualToAnchor(&ground.topAnchor()),
            column
                .widthAnchor()
                .constraintLessThanOrEqualToAnchor_constant(&ground.widthAnchor(), -40.0),
        ] {
            constraint.setActive(true);
        }
        // The field stands a little above the middle, and stays there when bookmarks come.
        let middle =
            bar.centerYAnchor().constraintEqualToAnchor_constant(&ground.centerYAnchor(), -70.0);
        middle.setPriority(layout::WISH);
        middle.setActive(true);

        let suggestions = SuggestionList::new(&ground, &bar, commands, mtm);
        let view = NSBox::new(mtm);
        layout::surface(&view, &ground, &palette::ground(), 0.0);
        let (buttons, commands) = (RefCell::default(), commands.clone());
        let start = Self {
            view,
            column,
            crown,
            field,
            suggestions,
            tiles,
            buttons,
            note,
            count,
            commands,
            mtm,
        };
        start.show(&ViewModel::default(), &ViewModel::default());
        start.show_bookmarks(&[]);
        start
    }

    pub fn show(&self, view: &ViewModel, before: &ViewModel) {
        self.view.setHidden(!view.blank);
        self.column.setHidden(!view.start);
        let shown = view.suggestions.as_ref().filter(|_| view.start);
        self.suggestions.show(shown);
        if view.address_version != before.address_version {
            self.field.setStringValue(&NSString::new());
        } else {
            show_typed(&self.field, shown);
        }
        if view.bookmarks != before.bookmarks {
            self.show_bookmarks(&view.bookmarks);
        }

        let private = || palette::symbol_of("eye.slash.fill", "Private tab", 40.0, 0.0);
        let image = if view.private {
            private()
        } else {
            Some(palette::crown(64.0, &palette::crown_red()))
        };
        self.crown.setImage(image.as_deref());
        self.crown.setContentTintColor(Some(&palette::quiet()));
        let hint = format!("Search with {} or enter an address", view.search);
        self.field.set_hint(&hint, &palette::quiet());
        self.tiles.setHidden(view.private || view.bookmarks.is_empty());
        self.note.setHidden(!view.private && !view.bookmarks.is_empty());
        let note = if view.private { PRIVATE } else { HINT };
        self.note.setStringValue(&NSString::from_str(note));
        let blocked = match (view.no_blocking(), view.blocked_total) {
            (Some(text), _) => text.join(" "),
            (_, 0) => "No trackers blocked yet".into(),
            (_, 1) => format!("1 tracker blocked since you opened {}", brand::DISPLAY_NAME),
            (_, many) => {
                format!("{many} trackers blocked since you opened {}", brand::DISPLAY_NAME)
            }
        };
        self.count.setStringValue(&NSString::from_str(&blocked));
    }

    pub fn show_bookmarks(&self, bookmarks: &[Entry]) {
        for row in self.tiles.arrangedSubviews() {
            row.removeFromSuperview();
        }
        let shown = &bookmarks[..bookmarks.len().min(MAX_TILES)];
        let mut buttons = Vec::new();
        for entries in shown.chunks(TILES_IN_A_ROW) {
            let mut frames = Vec::new();
            for entry in entries {
                let (frame, button) = self.tile(entry);
                frames.push(frame);
                buttons.push(button);
            }
            // Empty places, so that a second row is as wide as the first one.
            let places = shown.len().min(TILES_IN_A_ROW) - entries.len();
            let places: Vec<_> = (0..places).map(|_| layout::gap(self.mtm)).collect();
            let views =
                frames.iter().map(|frame| &****frame).chain(places.iter().map(|gap| &**gap));
            let row = layout::row(&views.collect::<Vec<&NSView>>(), 6.0, self.mtm);
            // In a narrow window, all of them get smaller.
            row.setDistribution(NSStackViewDistribution::FillEqually);
            self.tiles.addArrangedSubview(&row);
        }
        self.buttons.replace(buttons);
    }

    /// A bookmark: the icon with the title under it.
    fn tile(&self, entry: &Entry) -> (Retained<HoverBox>, Retained<NSButton>) {
        let host = entry.address.host().unwrap_or_default();
        let name = if entry.title.is_empty() { short_host(&host) } else { entry.title.clone() };
        let button = NSButton::new(self.mtm);
        button.setBordered(false);
        button.setTitle(&NSString::from_str(&name));
        button.setToolTip(Some(&NSString::from_str(&format!("{name}\n{host}"))));
        button.setFont(Some(&NSFont::systemFontOfSize(11.0)));
        button.setContentTintColor(Some(&palette::quiet()));
        button.setLineBreakMode(NSLineBreakMode::ByTruncatingTail);
        button.setImage(palette::tile(Some(&host), 46.0).as_deref());
        button.setImagePosition(NSCellImagePosition::ImageAbove);
        layout::resist(&button, 1.0, 750.0);
        let (commands, address) = (self.commands.clone(), entry.address.display());
        on_action(&button, move || commands.send(Command::SubmitAddress(address.clone())));
        let frame = HoverBox::new(self.mtm);
        layout::surface(&frame, &button, &NSColor::clearColor(), 10.0);
        layout::width_up_to(&frame, 92.0);
        layout::height(&frame, 84.0);
        frame.on_hover(palette::light_up);
        (frame, button)
    }

    /// The names of the bookmarks on it, if the view is on screen.
    pub fn bookmarks(&self) -> Vec<String> {
        let hidden = self.tiles.isHiddenOrHasHiddenAncestor();
        let buttons = self.buttons.borrow();
        buttons.iter().filter(|_| !hidden).map(|button| button.title().to_string()).collect()
    }

    pub fn click_bookmark(&self, index: usize) {
        let button = self.buttons.borrow().get(index).cloned();
        if let Some(button) = button {
            click(&button);
        }
    }

    /// The rows of bookmarks.
    pub fn rows(&self) -> &NSView {
        &self.tiles
    }

    /// The quiet line about trackers.
    pub fn count(&self) -> String {
        self.count.stringValue().to_string()
    }

    /// True if the user sees the field, the crown and the bookmarks.
    pub fn is_open(&self) -> bool {
        !self.column.isHiddenOrHasHiddenAncestor()
    }
}

/// Views below each other, in the middle.
fn column(spacing: f64, mtm: MainThreadMarker) -> Stack {
    let column = NSStackView::new(mtm);
    column.setOrientation(NSUserInterfaceLayoutOrientation::Vertical);
    column.setAlignment(NSLayoutAttribute::CenterX);
    column.setSpacing(spacing);
    column
}

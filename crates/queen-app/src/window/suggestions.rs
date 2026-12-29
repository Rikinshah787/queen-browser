// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The list under a field for addresses: what Enter does, and pages that the user knows.

use std::cell::{OnceCell, RefCell};
use std::rc::Rc;

use objc2::rc::Retained;
use objc2::{MainThreadMarker, Message};
use objc2_app_kit::{
    NSBox, NSButton, NSColor, NSImage, NSImageView, NSLineBreakMode, NSTextField, NSView,
};
use objc2_foundation::NSString;
use queen_engine_webkit::native::{HoverBox, click, on_action};

use super::{Commands, layout, palette};
use crate::shell::{Command, Suggestions, short_host};

/// One for Enter and six pages.
const ROWS: usize = 7;

struct Row {
    frame: Retained<HoverBox>,
    icon: Retained<NSImageView>,
    title: Retained<NSTextField>,
    /// The title comes from a page, so the host has its own place, and the title cannot
    /// take it. In the first row, this place says in our words what Enter does.
    host: Retained<NSTextField>,
    path: Retained<NSTextField>,
    /// Covers the row.
    button: Retained<NSButton>,
    /// What a click opens.
    address: Rc<RefCell<String>>,
}

pub struct SuggestionList {
    root: Retained<NSView>,
    anchor: Retained<NSView>,
    commands: Commands,
    mtm: MainThreadMarker,
    /// Made when the user first types, because the window opens faster without it.
    list: OnceCell<List>,
}

struct List {
    frame: Retained<NSBox>,
    rows: Vec<Row>,
}

impl SuggestionList {
    /// Lies over everything in `root`, under `anchor` and as wide.
    pub fn new(root: &NSView, anchor: &NSView, commands: &Commands, mtm: MainThreadMarker) -> Self {
        let commands = commands.clone();
        Self { root: root.retain(), anchor: anchor.retain(), commands, mtm, list: OnceCell::new() }
    }

    fn make(&self) -> List {
        let (anchor, mtm) = (&self.anchor, self.mtm);
        let rows: Vec<_> = (0..ROWS).map(|_| Row::new(&self.commands, mtm)).collect();
        let views: Vec<&NSView> = rows.iter().map(|row| &***row.frame).collect();
        let stack = layout::rows(&views, mtm);
        let inside = NSView::new(mtm);
        inside.addSubview(&stack);
        layout::fill(&stack, &inside, 4.0, 4.0);
        let frame = layout::card(&inside, mtm);
        self.root.addSubview(&frame);
        for constraint in [
            frame.leadingAnchor().constraintEqualToAnchor(&anchor.leadingAnchor()),
            frame.trailingAnchor().constraintEqualToAnchor(&anchor.trailingAnchor()),
        ] {
            constraint.setActive(true);
        }
        let top = frame.topAnchor().constraintEqualToAnchor_constant(&anchor.bottomAnchor(), 4.0);
        top.setActive(true);
        List { frame, rows }
    }

    pub fn show(&self, suggestions: Option<&Suggestions>) {
        let Some(suggestions) = suggestions else {
            if let Some(list) = self.list.get() {
                list.frame.setHidden(true);
            }
            return;
        };
        let list = self.list.get_or_init(|| self.make());
        let mut rows = list.rows.iter();
        let mut show =
            |icon: Option<Retained<NSImage>>, texts: [&str; 3], opens: &str, selected| {
                let Some(row) = rows.next() else { return };
                row.show(icon, texts, opens);
                row.paint(selected);
            };
        if let Some(enter) = &suggestions.enter {
            let icon = if enter.search { "magnifyingglass" } else { "globe" };
            let texts = [enter.text.as_str(), &enter.note, ""];
            let selected = suggestions.selected.is_none();
            show(palette::symbol(icon, ""), texts, &suggestions.typed, selected);
        }
        for (index, entry) in suggestions.list.iter().enumerate() {
            let address = entry.address.display();
            let host = entry.address.host().unwrap_or_default();
            let path = address.split_once("://").and_then(|(_, end)| end.strip_prefix(&host));
            let path = path.filter(|path| *path != "/").unwrap_or_default();
            let texts = [entry.title.as_str(), &short_host(&host), path];
            let selected = suggestions.selected == Some(index);
            show(palette::tile(Some(&host), 16.0), texts, &address, selected);
        }
        for row in rows {
            row.frame.setHidden(true);
        }
        list.frame.setHidden(list.rows[0].frame.isHidden());
    }

    /// Title, host and rest of the address of each visible row.
    pub fn texts(&self) -> Vec<[String; 3]> {
        let text = |label: &NSTextField| label.stringValue().to_string();
        let rows = self.visible();
        rows.map(|row| [&row.title, &row.host, &row.path].map(|label| text(label))).collect()
    }

    pub fn click(&self, index: usize) {
        if let Some(row) = self.visible().nth(index) {
            click(&row.button);
        }
    }

    /// The host of a row, and the row itself.
    pub fn host(&self, index: usize) -> Option<(&NSTextField, &NSView)> {
        self.visible().nth(index).map(|row| (&*row.host, &***row.frame))
    }

    fn visible(&self) -> impl Iterator<Item = &Row> {
        let list = self.list.get().filter(|list| !list.frame.isHidden());
        list.into_iter().flat_map(|list| &list.rows).filter(|row| !row.frame.isHidden())
    }
}

impl Row {
    fn new(commands: &Commands, mtm: MainThreadMarker) -> Self {
        let icon = NSImageView::new(mtm);
        icon.setContentTintColor(Some(&palette::quiet()));
        layout::width(&icon, 16.0);
        let title = layout::label(13.0, mtm);
        let host = layout::label(13.0, mtm);
        host.setLineBreakMode(NSLineBreakMode::ByTruncatingHead);
        host.setTextColor(Some(&palette::quiet()));
        let path = layout::label(13.0, mtm);
        path.setTextColor(Some(&palette::quiet()));
        let parts = layout::row(&[&icon, &title, &host, &path], 8.0, mtm);
        // With these, the icon and the title stand right below those of the address bar.
        layout::padding(&parts, 0.0, 6.0);
        parts.setCustomSpacing_afterView(6.0, &icon);
        parts.setCustomSpacing_afterView(0.0, &host);
        for (label, width) in [(&title, 300.0), (&host, 400.0), (&path, 1.0)] {
            layout::hug(label, 750.0);
            layout::resist(label, width, 750.0);
        }
        layout::hug(&path, 1.0);
        let half = title
            .widthAnchor()
            .constraintLessThanOrEqualToAnchor_multiplier(&parts.widthAnchor(), 0.5);
        half.setActive(true);

        let button = NSButton::new(mtm);
        button.setTransparent(true);
        // Its text comes from a page and must not decide the size of anything.
        layout::resist(&button, 1.0, 1.0);
        let address: Rc<RefCell<String>> = Rc::default();
        let (commands, chosen) = (commands.clone(), address.clone());
        on_action(&button, move || {
            let address = chosen.borrow().clone();
            commands.send(Command::SubmitAddress(address));
        });

        let inside = NSView::new(mtm);
        inside.addSubview(&parts);
        layout::fill(&parts, &inside, 0.0, 0.0);
        inside.addSubview(&button);
        layout::fill(&button, &inside, 0.0, 0.0);
        let frame = HoverBox::new(mtm);
        layout::surface(&frame, &inside, &NSColor::clearColor(), 7.0);
        layout::height(&frame, 32.0);
        Self { frame, icon, title, host, path, button, address }
    }

    /// `texts` are the title, the host and the rest. `opens` is what a click opens.
    fn show(&self, icon: Option<Retained<NSImage>>, texts: [&str; 3], opens: &str) {
        self.frame.setHidden(false);
        self.icon.setImage(icon.as_deref());
        for (label, text) in [&self.title, &self.host, &self.path].into_iter().zip(texts) {
            label.setStringValue(&NSString::from_str(text));
        }
        self.title.setHidden(texts[0].is_empty());
        self.button.setTitle(&NSString::from_str(&texts.join(" ")));
        self.button.setToolTip(Some(&NSString::from_str(opens)));
        *self.address.borrow_mut() = opens.to_owned();
    }

    fn paint(&self, selected: bool) {
        let plain =
            if selected { NSColor::tertiarySystemFillColor() } else { NSColor::clearColor() };
        self.frame.setFillColor(&plain);
        self.frame.on_hover(move |frame, inside| {
            let color = if inside { palette::light() } else { plain.clone() };
            frame.setFillColor(&color);
        });
    }
}

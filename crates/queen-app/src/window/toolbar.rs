// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The row under the tabs: back, forward, reload, the address, and what belongs to the
//! page on screen.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use objc2::MainThreadMarker;
use objc2::rc::{Retained, Weak};
use objc2_app_kit::{
    NSBox, NSButton, NSCellImagePosition, NSColor, NSFocusRingType, NSFont, NSImageView,
    NSLayoutConstraintOrientation, NSLineBreakMode, NSStackView, NSStackViewDistribution,
    NSStackViewGravity, NSTextField, NSView,
};
use objc2_foundation::{NSRange, NSString};
use queen_engine_webkit::native::{AddressField, FieldEvent, click, on_action};

use super::{Commands, Stack, layout, palette};
use crate::shell::{Command, Suggestions, ViewModel};

const HINT: &str = "Search or enter an address";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToolbarButton {
    Back,
    Forward,
    ReloadOrStop,
    Shield,
    Star,
    Ask,
}

pub struct Toolbar {
    pub view: Stack,
    back: Retained<NSButton>,
    forward: Retained<NSButton>,
    reload: Retained<NSButton>,
    stop: Retained<NSButton>,
    shield: Retained<NSButton>,
    star: Retained<NSButton>,
    ask: Retained<NSButton>,
    pill: Rc<Pill>,
}

impl Toolbar {
    pub fn new(commands: &Commands, mtm: MainThreadMarker) -> Self {
        let button = |symbol, name, command: Command| {
            let button = layout::symbol_button(symbol, name, mtm);
            button.setImagePosition(NSCellImagePosition::ImageLeading);
            layout::height(&button, 28.0);
            button.widthAnchor().constraintGreaterThanOrEqualToConstant(30.0).setActive(true);
            let commands = commands.clone();
            on_action(&button, move || commands.send(command.clone()));
            button
        };
        let back = button("chevron.left", "Back", Command::Back);
        let forward = button("chevron.right", "Forward", Command::Forward);
        let reload = button("arrow.clockwise", "Reload this page", Command::Reload);
        let stop = button("xmark", "Stop loading", Command::Stop);
        stop.setHidden(true);
        let shield = button("shield", "Protection on this site", Command::ToggleShield);
        let star = button("star", "Bookmark this page", Command::ToggleBookmark);
        let ask = button("crown.fill", "Ask the assistant", Command::ToggleAssistant);
        ask.setImage(Some(&palette::crown(15.0, &palette::crown_red())));
        ask.setTitle(&NSString::from_str("Ask"));
        ask.setFont(Some(&NSFont::systemFontOfSize_weight(13.0, 0.23)));
        ask.setContentTintColor(Some(&palette::crown_red()));

        let pill = Pill::new(commands, mtm);
        let view = NSStackView::new(mtm);
        view.setDistribution(NSStackViewDistribution::GravityAreas);
        view.setSpacing(4.0);
        for button in [&back, &forward, &reload, &stop] {
            view.addView_inGravity(button, NSStackViewGravity::Leading);
        }
        view.addView_inGravity(&pill.frame, NSStackViewGravity::Center);
        for button in [&shield, &star, &ask] {
            view.addView_inGravity(button, NSStackViewGravity::Trailing);
        }
        layout::padding(&view, 0.0, 10.0);
        layout::height(&view, 44.0);
        Self { view, back, forward, reload, stop, shield, star, ask, pill }
    }

    pub fn show(&self, view: &ViewModel, before: &ViewModel) {
        self.back.setEnabled(view.can_go_back);
        self.forward.setEnabled(view.can_go_forward);
        self.reload.setHidden(view.loading);
        self.reload.setEnabled(!view.start);
        self.stop.setHidden(!view.loading);

        let site = view.site.is_some();
        self.shield.setEnabled(site);
        let off = view.trackers_allowed || view.no_blocking().is_some();
        let symbol = if off { "shield.slash" } else { "shield" };
        self.shield.setImage(palette::button_symbol(symbol, "Protection on this site").as_deref());
        let count = view.blocked.len();
        let count = if count == 0 { String::new() } else { count.to_string() };
        self.shield.setTitle(&NSString::from_str(&count));
        self.star.setEnabled(site);
        let (star, name) = if view.bookmarked {
            ("star.fill", "Remove this bookmark")
        } else {
            ("star", "Bookmark this page")
        };
        layout::set_symbol(&self.star, star, name);
        self.pill.show(view, before);
    }

    /// The field of the address bar.
    pub fn address(&self) -> &AddressField {
        &self.pill.field
    }

    pub fn pill(&self) -> &NSView {
        &self.pill.frame
    }

    pub fn warning(&self) -> &NSTextField {
        &self.pill.warning
    }

    pub fn host(&self) -> &NSTextField {
        &self.pill.host
    }

    /// The gray text after the host.
    pub fn rest(&self) -> &NSTextField {
        &self.pill.rest
    }

    pub fn private(&self) -> &NSView {
        &self.pill.private
    }

    pub fn zoom(&self) -> String {
        self.pill.zoom.stringValue().to_string()
    }

    pub fn site_text(&self) -> String {
        let host = self.pill.host.stringValue().to_string();
        if self.pill.warning.isHidden() {
            return host;
        }
        let warning = self.pill.warning.stringValue().to_string();
        if host.is_empty() { warning } else { format!("{warning}: {host}") }
    }

    pub fn click(&self, button: ToolbarButton) {
        click(match button {
            ToolbarButton::Back => &self.back,
            ToolbarButton::Forward => &self.forward,
            ToolbarButton::ReloadOrStop if self.stop.isHidden() => &self.reload,
            ToolbarButton::ReloadOrStop => &self.stop,
            ToolbarButton::Shield => &self.shield,
            ToolbarButton::Star => &self.star,
            ToolbarButton::Ask => &self.ask,
        });
    }
}

/// The address in the middle of the toolbar. While nobody types, labels show which site
/// is on screen. Below the pointer is always the field, which has the full address.
struct Pill {
    frame: Retained<NSBox>,
    /// The labels.
    parts: Stack,
    field: Retained<AddressField>,
    /// This mark and the sign after it are always there, so the text does not move when the
    /// user starts to type.
    private: Retained<NSBox>,
    sign: Retained<NSImageView>,
    /// The sign of the page on screen: its symbol and what it means.
    site: Cell<(&'static str, &'static str)>,
    /// Has its own view, so that a long host cannot push it out or cut it off.
    warning: Retained<NSTextField>,
    host: Retained<NSTextField>,
    rest: Retained<NSTextField>,
    zoom: Retained<NSTextField>,
    /// What the field comes back to when the user leaves it.
    address: RefCell<String>,
    /// There is no address, so the field shows what it is for.
    empty: Cell<bool>,
}

impl Pill {
    fn new(commands: &Commands, mtm: MainThreadMarker) -> Rc<Self> {
        let warning = layout::label(13.0, mtm);
        warning.setTextColor(Some(&palette::warning()));
        let host = layout::label(13.0, mtm);
        // If there is too little room, the start is left out and not the end, because the end
        // says who owns the site.
        host.setLineBreakMode(NSLineBreakMode::ByTruncatingHead);
        let rest = layout::label(13.0, mtm);
        rest.setTextColor(Some(&palette::quiet()));
        let zoom = layout::label(11.0, mtm);
        zoom.setTextColor(Some(&palette::quiet()));

        let views: [&NSView; 4] = [&warning, &host, &rest, &zoom];
        let parts = layout::row(&views, 6.0, mtm);
        // The address follows the host without a space, as in the address itself.
        parts.setCustomSpacing_afterView(0.0, &host);
        for (view, width) in views.into_iter().zip([900.0, 400.0, 1.0, 900.0]) {
            layout::hug(view, 750.0);
            // The host resists less than the window (500), so that it cannot make it wider.
            layout::resist(view, width, 750.0);
        }
        layout::hug(&rest, 1.0);

        let field = AddressField::new(mtm);
        prepare_field(&field, 13.0);
        field.set_hint(HINT, &palette::quiet());

        let texts = NSView::new(mtm);
        texts.addSubview(&parts);
        layout::fill(&parts, &texts, 0.0, 0.0);
        texts.addSubview(&field);
        center_in(&field, &texts, 0.0);
        let private = private_mark(mtm);
        let sign = NSImageView::new(mtm);
        layout::width(&sign, 16.0);
        let inside = layout::row(&[&private, &sign, &texts], 6.0, mtm);
        texts.heightAnchor().constraintEqualToAnchor(&inside.heightAnchor()).setActive(true);
        layout::padding(&inside, 0.0, 10.0);
        let frame = NSBox::new(mtm);
        layout::surface(&frame, &inside, &palette::raised(), 10.0);
        layout::height(&frame, 32.0);
        layout::width_up_to(&frame, 700.0);
        let least = frame.widthAnchor().constraintGreaterThanOrEqualToConstant(160.0);
        least.setActive(true);

        let (address, empty) = (RefCell::default(), Cell::new(true));
        let site = Cell::new(("globe", ""));
        let pill = Rc::new(Self {
            frame,
            parts,
            field,
            private,
            sign,
            site,
            warning,
            host,
            rest,
            zoom,
            address,
            empty,
        });
        let weak = Rc::downgrade(&pill);
        connect_field(&pill.field, commands, move |typing| {
            if let Some(pill) = weak.upgrade() {
                pill.paint(typing);
            }
        });
        pill.paint(false);
        pill
    }

    fn show(&self, view: &ViewModel, before: &ViewModel) {
        // The start view has a field of its own.
        self.frame.setHidden(view.start);
        self.show_site(view);
        self.address.replace(view.address.clone());
        // Do not take away what the user is typing, unless the shell says so.
        let forced = view.address_version != before.address_version;
        let typing = self.field.currentEditor().is_some();
        if forced || !typing {
            self.field.setStringValue(&NSString::from_str(&view.address));
        } else {
            show_typed(&self.field, view.suggestions.as_ref());
        }
        self.paint(typing);
    }

    fn show_site(&self, view: &ViewModel) {
        let site = view.site.as_ref();
        let host = site.map(|site| site.host.as_str()).unwrap_or_default();
        let (symbol, warning) = match site {
            None if view.unconfirmed => ("questionmark.circle", "Site not confirmed"),
            Some(site) if !site.encrypted => ("exclamationmark.triangle.fill", "Not secure"),
            Some(_) => ("lock.fill", ""),
            None => ("globe", ""),
        };
        self.site.set((symbol, warning));
        self.warning.setHidden(warning.is_empty());
        self.warning.setStringValue(&NSString::from_str(warning));
        self.host.setHidden(host.is_empty());
        layout::set_text(&self.host, host);

        // Gray means: this is not what tells you where you are.
        let rest = if view.address_pending {
            // Another page is on screen until this one comes.
            let arrow = if host.is_empty() { "" } else { "  →  " };
            format!("{arrow}{}", view.address)
        } else {
            let end = view.address.split_once("://").and_then(|(_, end)| end.strip_prefix(host));
            let end = end.filter(|end| !host.is_empty() && *end != "/");
            end.unwrap_or(if host.is_empty() { &view.address } else { "" }).to_owned()
        };
        layout::set_text(&self.rest, &rest);
        self.private.setHidden(!view.private);
        self.zoom.setHidden(view.zoom.is_none());
        let zoom = view.zoom.map(|percent| format!("{percent}%")).unwrap_or_default();
        self.zoom.setStringValue(&NSString::from_str(&zoom));
        self.empty.set(host.is_empty() && warning.is_empty() && view.address.is_empty());
    }

    /// Shows the field while the user types in it, and the labels at all other times.
    fn paint(&self, typing: bool) {
        if !typing {
            let address = NSString::from_str(&self.address.borrow());
            if self.field.stringValue() != address {
                self.field.setStringValue(&address);
            }
        }
        let field = typing || self.empty.get();
        // The sign says something about the page only while the labels do, too.
        let (symbol, meaning) = match self.site.get() {
            _ if field => ("magnifyingglass", ""),
            ("lock.fill", _) => ("lock.fill", "The connection is encrypted"),
            sign => sign,
        };
        let warns = symbol != "lock.fill" && !meaning.is_empty();
        let color = if warns { palette::warning() } else { palette::quiet() };
        self.sign.setImage(palette::symbol(symbol, meaning).as_deref());
        self.sign.setContentTintColor(Some(&color));
        self.parts.setHidden(field);
        // It is still there for the pointer.
        self.field.setAlphaValue(if field { 1.0 } else { 0.0 });
        show_ring(&self.frame, typing);
    }
}

/// The eye and the word stay in the address bar of a private tab, also while the user types.
fn private_mark(mtm: MainThreadMarker) -> Retained<NSBox> {
    let eye = NSImageView::new(mtm);
    eye.setImage(palette::symbol_of("eye.slash.fill", "", 9.0, 0.0).as_deref());
    eye.setContentTintColor(Some(&palette::on_mark()));
    let word = layout::label(11.0, mtm);
    word.setFont(Some(&NSFont::systemFontOfSize_weight(11.0, 0.23)));
    word.setStringValue(&NSString::from_str("Private"));
    word.setTextColor(Some(&palette::on_mark()));
    let both = layout::row(&[&eye, &word], 3.0, mtm);
    layout::padding(&both, 0.0, 6.0);
    let mark = NSBox::new(mtm);
    layout::surface(&mark, &both, &palette::mark(), 6.0);
    layout::height(&mark, 20.0);
    layout::hug(&mark, 750.0);
    layout::resist(&mark, 900.0, 750.0);
    mark
}

/// The ring says that the user is typing here.
pub fn show_ring(frame: &NSBox, typing: bool) {
    frame.setBorderWidth(if typing { 2.0 } else { 1.0 });
    let color = if typing { palette::crown_red() } else { NSColor::separatorColor() };
    frame.setBorderColor(&color);
}

/// A field without a shape of its own, for a surface that has one.
pub fn prepare_field(field: &AddressField, size: f64) {
    field.setFont(Some(&NSFont::systemFontOfSize(size)));
    field.setBordered(false);
    field.setBezeled(false);
    field.setDrawsBackground(false);
    field.setFocusRingType(NSFocusRingType::None);
    field.setUsesSingleLineMode(true);
    field.setLineBreakMode(NSLineBreakMode::ByTruncatingTail);
    layout::hug(field, 1.0);
    field.setContentCompressionResistancePriority_forOrientation(
        200.0,
        NSLayoutConstraintOrientation::Horizontal,
    );
}

/// Places a field in the middle of a view, with a margin at both sides.
pub fn center_in(field: &NSView, outer: &NSView, margin: f64) {
    field.setTranslatesAutoresizingMaskIntoConstraints(false);
    for constraint in [
        field.leadingAnchor().constraintEqualToAnchor_constant(&outer.leadingAnchor(), margin),
        field.trailingAnchor().constraintEqualToAnchor_constant(&outer.trailingAnchor(), -margin),
        field.centerYAnchor().constraintEqualToAnchor(&outer.centerYAnchor()),
    ] {
        constraint.setActive(true);
    }
}

/// Sends what the user does in a field for addresses and searches to the shell. `focus` is
/// called with true when the cursor comes, and with false when it goes.
pub fn connect_field(
    field: &Retained<AddressField>,
    commands: &Commands,
    focus: impl Fn(bool) + 'static,
) {
    // The field is the owner of this closure, so it holds only a weak reference.
    let (weak, commands) = (Weak::from_retained(field), commands.clone());
    field.on_event(move |event| {
        let Some(field) = weak.load() else { return false };
        let text = || field.stringValue().to_string();
        commands.send(match event {
            FieldEvent::Focus(true) => {
                focus(true);
                return false;
            }
            FieldEvent::Focus(false) => {
                focus(false);
                Command::LeaveAddress
            }
            FieldEvent::Change => Command::TypeAddress(text()),
            FieldEvent::Enter => Command::SubmitAddress(text()),
            FieldEvent::Cancel => Command::CancelAddress,
            FieldEvent::Up => Command::PreviousSuggestion,
            FieldEvent::Down => Command::NextSuggestion,
        });
        true
    });
}

/// Puts the suggestion that the user has chosen into the field, or gives back the text
/// that the user has typed.
pub fn show_typed(field: &AddressField, suggestions: Option<&Suggestions>) {
    let Some(suggestions) = suggestions else { return };
    let text = NSString::from_str(suggestions.text());
    if field.stringValue() == text {
        return;
    }
    field.setStringValue(&text);
    if let Some(editor) = field.currentEditor() {
        editor.setSelectedRange(NSRange::new(text.length(), 0));
    }
}

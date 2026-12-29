// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Back, forward, reload, the site label and the address bar.

use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2_app_kit::{
    NSButton, NSColor, NSFont, NSLayoutConstraintOrientation, NSLineBreakMode, NSTextField,
    NSTextFieldBezelStyle,
};
use objc2_foundation::NSString;
use queen_engine_webkit::native::{AddressField, click, on_action};

use super::{Commands, Stack, layout};
use crate::shell::{Command, ViewModel};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToolbarButton {
    Back,
    Forward,
    ReloadOrStop,
}

pub struct Toolbar {
    pub view: Stack,
    pub address: Retained<AddressField>,
    back: Retained<NSButton>,
    forward: Retained<NSButton>,
    reload: Retained<NSButton>,
    stop: Retained<NSButton>,
    /// Has its own view, so that a long host cannot push it out or cut it off.
    warning: Retained<NSTextField>,
    host: Retained<NSTextField>,
}

impl Toolbar {
    pub fn new(commands: &Commands, mtm: MainThreadMarker) -> Self {
        let button = |symbol, name, command: Command| {
            let button = layout::symbol_button(symbol, name, mtm);
            layout::width(&button, 28.0);
            let commands = commands.clone();
            on_action(&button, move || commands.send(command.clone()));
            button
        };
        let back = button("chevron.left", "Back", Command::Back);
        let forward = button("chevron.right", "Forward", Command::Forward);
        let reload = button("arrow.clockwise", "Reload this page", Command::Reload);
        let stop = button("xmark", "Stop loading", Command::Stop);
        stop.setHidden(true);

        let (warning, host) = (warning_label(mtm), host_label(mtm));
        let address = address_field(commands, mtm);
        let view =
            layout::row(&[&back, &forward, &reload, &stop, &warning, &host, &address], 6.0, mtm);
        layout::padding(&view, 6.0, 10.0);
        layout::height(&view, 40.0);
        Self { view, address, back, forward, reload, stop, warning, host }
    }

    pub fn show(&self, view: &ViewModel, before: &ViewModel) {
        self.back.setEnabled(view.can_go_back);
        self.forward.setEnabled(view.can_go_forward);
        self.reload.setHidden(view.loading);
        self.stop.setHidden(!view.loading);
        self.show_site(view);

        // Gray means: this is not the page that you see.
        let color = if view.address_pending {
            NSColor::secondaryLabelColor()
        } else {
            NSColor::controlTextColor()
        };
        self.address.setTextColor(Some(&color));

        // Do not take away what the user is typing, unless the shell says so.
        let forced = view.address_version != before.address_version;
        let typing = self.address.currentEditor().is_some();
        if forced || !typing {
            self.address.setStringValue(&NSString::from_str(&view.address));
        }
    }

    fn show_site(&self, view: &ViewModel) {
        let site = view.site.as_ref();
        let host = site.map(|site| site.host.as_str()).unwrap_or_default();
        let warning = match site {
            None if view.unconfirmed => "Site not confirmed",
            Some(site) if !site.encrypted => "Not secure",
            _ => "",
        };
        self.warning.setHidden(warning.is_empty());
        self.warning.setStringValue(&NSString::from_str(warning));
        self.host.setHidden(host.is_empty());
        let host = NSString::from_str(host);
        self.host.setStringValue(&host);
        self.host.setToolTip(Some(&host));
    }

    pub fn warning(&self) -> &NSTextField {
        &self.warning
    }

    pub fn host(&self) -> &NSTextField {
        &self.host
    }

    pub fn site_text(&self) -> String {
        let host = self.host.stringValue().to_string();
        if self.warning.isHidden() {
            return host;
        }
        let warning = self.warning.stringValue().to_string();
        if host.is_empty() { warning } else { format!("{warning}: {host}") }
    }

    pub fn click(&self, button: ToolbarButton) {
        click(match button {
            ToolbarButton::Back => &self.back,
            ToolbarButton::Forward => &self.forward,
            ToolbarButton::ReloadOrStop if self.stop.isHidden() => &self.reload,
            ToolbarButton::ReloadOrStop => &self.stop,
        });
    }
}

fn warning_label(mtm: MainThreadMarker) -> Retained<NSTextField> {
    let label = NSTextField::labelWithString(&NSString::from_str("Not secure"), mtm);
    label.setFont(Some(&NSFont::boldSystemFontOfSize(12.0)));
    label.setTextColor(Some(&NSColor::systemOrangeColor()));
    label.setHidden(true);
    layout::resist(&label, 1000.0, 1000.0);
    label
}

/// The host of the page on screen. If there is too little room, the start is
/// cut off and not the end, because the end says who owns the site.
fn host_label(mtm: MainThreadMarker) -> Retained<NSTextField> {
    let label = NSTextField::labelWithString(&NSString::new(), mtm);
    label.setFont(Some(&NSFont::boldSystemFontOfSize(12.0)));
    label.setLineBreakMode(NSLineBreakMode::ByTruncatingHead);
    label
        .setContentHuggingPriority_forOrientation(750.0, NSLayoutConstraintOrientation::Horizontal);
    label.setContentCompressionResistancePriority_forOrientation(
        // Less than what keeps the window at its size (500).
        400.0,
        NSLayoutConstraintOrientation::Horizontal,
    );
    let limit = label.widthAnchor().constraintLessThanOrEqualToConstant(320.0);
    limit.setActive(true);
    label
}

fn address_field(commands: &Commands, mtm: MainThreadMarker) -> Retained<AddressField> {
    let field = AddressField::new(mtm);
    field.setPlaceholderString(Some(&NSString::from_str("Search or enter address")));
    field.setBezelStyle(NSTextFieldBezelStyle::RoundedBezel);
    field.setUsesSingleLineMode(true);
    field.setLineBreakMode(NSLineBreakMode::ByTruncatingTail);
    field.setContentHuggingPriority_forOrientation(1.0, NSLayoutConstraintOrientation::Horizontal);
    field.setContentCompressionResistancePriority_forOrientation(
        200.0,
        NSLayoutConstraintOrientation::Horizontal,
    );
    let least = field.widthAnchor().constraintGreaterThanOrEqualToConstant(120.0);
    least.setActive(true);
    // Enter submits. Clicking elsewhere does not.
    if let Some(cell) = field.cell() {
        cell.setSendsActionOnEndEditing(false);
    }
    let submit = commands.clone();
    // The field is the owner of this closure, so it holds only a weak reference.
    let text = objc2::rc::Weak::from_retained(&field);
    on_action(&field, move || {
        if let Some(field) = text.load() {
            submit.send(Command::SubmitAddress(field.stringValue().to_string()));
        }
    });
    let cancel = commands.clone();
    field.on_cancel(move || cancel.send(Command::CancelAddress));
    field
}

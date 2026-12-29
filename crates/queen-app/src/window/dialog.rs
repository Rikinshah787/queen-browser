// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Alert, confirm and prompt boxes of pages.
//!
//! They are inside the page area and belong to one tab. The toolbar and the
//! other tabs keep working, so a page cannot lock the browser with them.

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2_app_kit::{
    NSBox, NSBoxType, NSButton, NSColor, NSFont, NSLayoutConstraintOrientation, NSLineBreakMode,
    NSResponder, NSTextField, NSView,
};
use objc2_foundation::{NSSize, NSString};
use queen_engine::{DialogAnswer, DialogId, DialogKind};
use queen_engine_webkit::native::{AddressField, after, click, on_action};

use super::{Commands, layout};
use crate::shell::Command;
use crate::tabs::Dialog;

/// The buttons of a new question wait this long, so that the second half of a
/// double-click cannot answer it.
const BUTTON_DELAY: Duration = Duration::from_millis(500);
const WIDTH: f64 = 420.0;
const MARGIN: f64 = 16.0;

pub struct DialogPanel {
    frame: Retained<NSBox>,
    heading: Retained<NSTextField>,
    text: Retained<NSTextField>,
    input: Retained<AddressField>,
    accept: Retained<NSButton>,
    cancel: Retained<NSButton>,
    /// No more questions from this site.
    stop: Retained<NSButton>,
    /// The question on screen. What the user types belongs to it and to no other.
    shown: Rc<Cell<Option<DialogId>>>,
}

impl DialogPanel {
    pub(super) fn new(commands: &Commands, mtm: MainThreadMarker) -> Self {
        let heading = NSTextField::labelWithString(&NSString::new(), mtm);
        heading.setFont(Some(&NSFont::boldSystemFontOfSize(13.0)));
        let text = NSTextField::wrappingLabelWithString(&NSString::new(), mtm);
        // Both texts come from a page. If there is too little room, they are cut off, and
        // never the buttons. A cut heading keeps the end of the host.
        heading.setLineBreakMode(NSLineBreakMode::ByTruncatingHead);
        layout::resist(&heading, 1.0, 1000.0);
        text.setMaximumNumberOfLines(12);
        text.setPreferredMaxLayoutWidth(WIDTH - 2.0 * MARGIN);
        if let Some(cell) = text.cell() {
            cell.setTruncatesLastVisibleLine(true);
        }
        layout::resist(&text, 1.0, 1.0);
        let input = AddressField::new(mtm);
        // Return answers. Clicking elsewhere does not.
        if let Some(cell) = input.cell() {
            cell.setSendsActionOnEndEditing(false);
        }
        let accept = NSButton::new(mtm);
        accept.setTitle(&NSString::from_str("OK"));
        accept.setKeyEquivalent(&NSString::from_str("\r"));
        let cancel = NSButton::new(mtm);
        cancel.setTitle(&NSString::from_str("Cancel"));
        cancel.setKeyEquivalent(&NSString::from_str("\u{1b}"));
        let stop = NSButton::new(mtm);
        stop.setTitle(&NSString::from_str("Stop these questions"));

        // The buttons outlive nothing: the panel owns the field and both buttons.
        let shown: Rc<Cell<Option<DialogId>>> = Rc::default();
        let (send, field, current) = (commands.clone(), input.clone(), shown.clone());
        on_action(&accept, move || {
            let Some(dialog) = current.get() else { return };
            let answer = if field.isHidden() {
                DialogAnswer::Accept
            } else {
                DialogAnswer::AcceptText(field.stringValue().to_string())
            };
            send.send(Command::AnswerDialog(dialog, answer));
        });
        let (send, current) = (commands.clone(), shown.clone());
        on_action(&cancel, move || {
            if let Some(dialog) = current.get() {
                send.send(Command::AnswerDialog(dialog, DialogAnswer::Cancel));
            }
        });

        // In the field, the keys mean the same. A button that does not work yet ignores them.
        let (ok, no) = (accept.clone(), cancel.clone());
        on_action(&input, move || click(&ok));
        input.on_cancel(move || click(&no));

        let (send, current) = (commands.clone(), shown.clone());
        on_action(&stop, move || {
            if let Some(dialog) = current.get() {
                send.send(Command::StopDialogs(dialog));
            }
        });

        let space = NSView::new(mtm);
        space.setContentHuggingPriority_forOrientation(
            1.0,
            NSLayoutConstraintOrientation::Horizontal,
        );
        let buttons = layout::row(&[&stop, &space, &cancel, &accept], 8.0, mtm);
        let rows = layout::rows(&[&heading, &text, &input, &buttons], mtm);
        rows.setSpacing(10.0);

        let frame = NSBox::new(mtm);
        frame.setBoxType(NSBoxType::Custom);
        frame.setFillColor(&NSColor::windowBackgroundColor());
        frame.setBorderColor(&NSColor::separatorColor());
        frame.setCornerRadius(10.0);
        frame.setContentViewMargins(NSSize::ZERO);
        frame.setContentView(Some(&rows));
        layout::fill(&rows, &frame, MARGIN, 14.0);
        frame.setHidden(true);
        layout::width(&frame, WIDTH);
        Self { frame, heading, text, input, accept, cancel, stop, shown }
    }

    /// Places the panel at the top middle of the page area.
    pub(super) fn attach(&self, content: &NSView) {
        self.frame.setTranslatesAutoresizingMaskIntoConstraints(false);
        content.addSubview(&self.frame);
        let top =
            self.frame.topAnchor().constraintEqualToAnchor_constant(&content.topAnchor(), 12.0);
        top.setActive(true);
        let bottom = self
            .frame
            .bottomAnchor()
            .constraintLessThanOrEqualToAnchor_constant(&content.bottomAnchor(), -12.0);
        bottom.setActive(true);
        let middle = self.frame.centerXAnchor().constraintEqualToAnchor(&content.centerXAnchor());
        middle.setActive(true);
    }

    pub(super) fn show(&self, dialog: Option<&Dialog>) {
        self.frame.setHidden(dialog.is_none());
        let id = dialog.map(|dialog| dialog.id);
        if self.shown.replace(id) == id {
            // The same question. Leave alone what the user has typed.
            return;
        }
        // Whatever was typed was an answer to another question, perhaps of another site.
        self.input.abortEditing();
        self.input.setStringValue(&NSString::new());
        let Some(dialog) = dialog else { return };
        self.delay_buttons(dialog.id);
        self.stop.setHidden(!dialog.may_stop);
        self.heading.setStringValue(&NSString::from_str(&format!("{} says", dialog.site)));
        self.text.setStringValue(&NSString::from_str(&dialog.text));
        self.cancel.setHidden(dialog.kind == DialogKind::Alert);
        match &dialog.kind {
            DialogKind::Prompt { default } => {
                self.input.setHidden(false);
                self.input.setStringValue(&NSString::from_str(&default.display_line(1000)));
            }
            DialogKind::Alert | DialogKind::Confirm => self.input.setHidden(true),
        }
    }

    pub(super) fn is_open(&self) -> bool {
        !self.frame.isHidden()
    }

    /// Now Return means OK, and Escape means Cancel. The answer to a prompt can be typed.
    pub(super) fn take_keyboard(&self) {
        if let Some(window) = self.frame.window() {
            let field: Option<&NSResponder> = match self.input.isHidden() {
                true => None,
                false => Some(&self.input),
            };
            window.makeFirstResponder(field);
        }
    }

    fn delay_buttons(&self, id: DialogId) {
        let buttons = [self.accept.clone(), self.cancel.clone(), self.stop.clone()];
        buttons.iter().for_each(|button| button.setEnabled(false));
        let shown = self.shown.clone();
        after(BUTTON_DELAY, move || {
            if shown.get() == Some(id) {
                buttons.iter().for_each(|button| button.setEnabled(true));
            }
        });
    }

    /// Heading and text, if a dialog is open.
    pub fn texts(&self) -> Option<(String, String)> {
        let texts =
            || (self.heading.stringValue().to_string(), self.text.stringValue().to_string());
        self.is_open().then(texts)
    }

    pub fn panel(&self) -> &NSView {
        &self.frame
    }

    pub fn heading(&self) -> &NSView {
        &self.heading
    }

    pub fn buttons(&self) -> [&NSView; 3] {
        [&self.accept, &self.cancel, &self.stop]
    }

    /// The field of a prompt.
    pub fn input(&self) -> &NSTextField {
        &self.input
    }

    /// The buttons work. They do not in the first moment of a question.
    pub fn is_ready(&self) -> bool {
        self.is_open() && self.accept.isEnabled()
    }

    /// False if the button is not there.
    pub fn click_stop(&self) -> bool {
        let there = self.is_ready() && !self.stop.isHidden();
        if there {
            click(&self.stop);
        }
        there
    }

    pub fn click_ok(&self) {
        click(&self.accept);
    }

    pub fn click_cancel(&self) {
        click(&self.cancel);
    }
}

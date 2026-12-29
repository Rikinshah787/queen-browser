// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The small bar for finding a text in the page.

use objc2::MainThreadMarker;
use objc2::rc::{Retained, Weak};
use objc2_app_kit::{NSBox, NSTextField, NSView};
use objc2_foundation::NSString;
use queen_engine_webkit::native::{AddressField, FieldEvent, on_action};

use super::toolbar::prepare_field;
use super::{Commands, layout, palette};
use crate::shell::Command;
use crate::tabs::Find;

pub struct FindBar {
    pub view: Retained<NSBox>,
    pub field: Retained<AddressField>,
    missing: Retained<NSTextField>,
}

impl FindBar {
    /// Lies at the top right of the page area.
    pub fn new(content: &NSView, commands: &Commands, mtm: MainThreadMarker) -> Self {
        let field = AddressField::new(mtm);
        prepare_field(&field, 13.0);
        field.set_hint("Find in page", &palette::quiet());
        layout::width(&field, 190.0);
        let (weak, send) = (Weak::from_retained(&field), commands.clone());
        field.on_event(move |event| {
            let Some(field) = weak.load() else { return false };
            send.send(match event {
                FieldEvent::Change => Command::FindText(field.stringValue().to_string()),
                FieldEvent::Enter | FieldEvent::Down => Command::FindNext,
                FieldEvent::Up => Command::FindPrevious,
                FieldEvent::Cancel => Command::CloseFind,
                FieldEvent::Focus(_) => return false,
            });
            true
        });
        let missing = layout::label(12.0, mtm);
        missing.setTextColor(Some(&palette::quiet()));
        missing.setStringValue(&NSString::from_str("Not found"));
        let button = |symbol, name, command: Command| {
            let button = layout::symbol_button(symbol, name, mtm);
            layout::width(&button, 26.0);
            let commands = commands.clone();
            on_action(&button, move || commands.send(command.clone()));
            button
        };
        let up = button("chevron.up", "Previous match", Command::FindPrevious);
        let down = button("chevron.down", "Next match", Command::FindNext);
        let close = button("xmark", "Close", Command::CloseFind);
        let row = layout::row(&[&field, &missing, &up, &down, &close], 2.0, mtm);
        layout::padding(&row, 5.0, 8.0);
        let view = layout::card(&row, mtm);
        view.setHidden(true);
        layout::pin_top_right(&view, content);
        Self { view, field, missing }
    }

    pub fn show(&self, find: Option<&Find>) {
        self.view.setHidden(find.is_none());
        let Some(find) = find else { return };
        // While the user types, both are the same, and the cursor must stay where it is.
        let text = NSString::from_str(&find.text);
        if self.field.stringValue() != text {
            self.field.setStringValue(&text);
        }
        self.missing.setHidden(!find.missing);
    }

    /// The text in the bar, and if it is missing in the page. Nothing if the bar is closed.
    pub fn text(&self) -> Option<(String, bool)> {
        let text = || (self.field.stringValue().to_string(), !self.missing.isHidden());
        (!self.view.isHidden()).then(text)
    }
}

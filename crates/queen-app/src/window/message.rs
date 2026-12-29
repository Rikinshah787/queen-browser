// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! One line of our own text for the user, for example why a page did not open.

use std::cell::RefCell;
use std::rc::Rc;

use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2_app_kit::{NSBezelStyle, NSBox, NSButton, NSControlSize, NSTextField, NSView};
use objc2_foundation::NSString;
use queen_engine_webkit::native::{click, on_action};

use super::{Commands, layout, palette};
use crate::shell::{Command, Message};

pub struct MessageBar {
    /// The bar with some space around it.
    pub view: Retained<NSView>,
    text: Retained<NSTextField>,
    button: Retained<NSButton>,
    close: Retained<NSButton>,
    /// What the button does now.
    command: Rc<RefCell<Option<Command>>>,
}

impl MessageBar {
    pub fn new(commands: &Commands, mtm: MainThreadMarker) -> Self {
        let text = layout::label(13.0, mtm);
        text.setSelectable(true);
        layout::hug(&text, 1.0);
        layout::resist(&text, 1.0, 750.0);
        let button = NSButton::new(mtm);
        button.setBezelStyle(NSBezelStyle::Push);
        button.setControlSize(NSControlSize::Small);
        let command: Rc<RefCell<Option<Command>>> = Rc::default();
        let (send, now) = (commands.clone(), command.clone());
        on_action(&button, move || {
            let command = now.borrow().clone();
            if let Some(command) = command {
                send.send(command);
            }
        });
        let close = layout::symbol_button("xmark", "Close this message", mtm);
        layout::width(&close, 24.0);
        let send = commands.clone();
        on_action(&close, move || send.send(Command::DismissMessage));

        let row = layout::row(&[&text, &button, &close], 8.0, mtm);
        layout::padding(&row, 0.0, 12.0);
        let bar = NSBox::new(mtm);
        layout::surface(&bar, &row, &palette::light(), 9.0);
        layout::height(&bar, 34.0);
        let view = NSView::new(mtm);
        view.addSubview(&bar);
        layout::fill(&bar, &view, 10.0, 4.0);
        view.setHidden(true);
        Self { view, text, button, close, command }
    }

    pub fn show(&self, message: Option<&Message>) {
        self.view.setHidden(message.is_none());
        let Some(message) = message else { return };
        layout::set_text(&self.text, &message.text);
        let button = message.button.as_ref();
        self.button.setHidden(button.is_none());
        let label = button.map(|(label, _)| *label).unwrap_or_default();
        self.button.setTitle(&NSString::from_str(label));
        self.command.replace(button.map(|(_, command)| command.clone()));
    }

    pub fn text(&self) -> Option<String> {
        (!self.view.isHidden()).then(|| self.text.stringValue().to_string())
    }

    /// False if the message has no button.
    pub fn click_button(&self) -> bool {
        let there = !self.view.isHidden() && !self.button.isHidden();
        if there {
            click(&self.button);
        }
        there
    }

    pub fn click_close(&self) {
        click(&self.close);
    }
}

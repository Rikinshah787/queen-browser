// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The menu bar.

use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2_app_kit::{NSApplication, NSMenu, NSMenuItem};
use objc2_foundation::NSString;
use queen_engine_webkit::native::{StandardAction, menu_item, standard_menu_item};

use super::Commands;
use crate::brand;
use crate::shell::Command;

pub fn install(commands: &Commands, mtm: MainThreadMarker) {
    let command = |title: &str, key: &str, shift: bool, command: Command| {
        let commands = commands.clone();
        menu_item(title, key, shift, move || commands.send(command.clone()), mtm)
    };
    let standard = |title: &str, key: &str, action| standard_menu_item(title, key, action, mtm);

    let bar = NSMenu::new(mtm);
    let name = brand::DISPLAY_NAME;
    add_menu(
        &bar,
        name,
        mtm,
        &[
            standard(&format!("Hide {name}"), "h", StandardAction::Hide),
            NSMenuItem::separatorItem(mtm),
            standard(&format!("Quit {name}"), "q", StandardAction::Quit),
        ],
    );
    add_menu(
        &bar,
        "File",
        mtm,
        &[
            command("New Tab", "t", false, Command::NewTab),
            command("Open Address…", "l", false, Command::FocusAddress),
            NSMenuItem::separatorItem(mtm),
            command("Close Tab", "w", false, Command::CloseActiveTab),
        ],
    );
    add_menu(
        &bar,
        "Edit",
        mtm,
        &[
            standard("Undo", "z", StandardAction::Undo),
            standard("Redo", "Z", StandardAction::Redo),
            NSMenuItem::separatorItem(mtm),
            standard("Cut", "x", StandardAction::Cut),
            standard("Copy", "c", StandardAction::Copy),
            standard("Paste", "v", StandardAction::Paste),
            standard("Select All", "a", StandardAction::SelectAll),
        ],
    );
    add_menu(
        &bar,
        "View",
        mtm,
        &[
            command("Reload Page", "r", false, Command::Reload),
            command("Stop", ".", false, Command::Stop),
        ],
    );
    add_menu(
        &bar,
        "History",
        mtm,
        &[
            command("Back", "[", false, Command::Back),
            command("Forward", "]", false, Command::Forward),
        ],
    );
    add_menu(
        &bar,
        "Window",
        mtm,
        &[
            standard("Minimize", "m", StandardAction::Minimize),
            NSMenuItem::separatorItem(mtm),
            command("Show Previous Tab", "[", true, Command::PreviousTab),
            command("Show Next Tab", "]", true, Command::NextTab),
        ],
    );
    NSApplication::sharedApplication(mtm).setMainMenu(Some(&bar));
}

fn add_menu(bar: &NSMenu, title: &str, mtm: MainThreadMarker, items: &[Retained<NSMenuItem>]) {
    let title = NSString::from_str(title);
    let menu = NSMenu::new(mtm);
    menu.setTitle(&title);
    for item in items {
        menu.addItem(item);
    }
    let holder = NSMenuItem::new(mtm);
    holder.setTitle(&title);
    holder.setSubmenu(Some(&menu));
    bar.addItem(&holder);
}

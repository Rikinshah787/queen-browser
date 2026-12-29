// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The menu bar.

use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2_app_kit::{NSApplication, NSEventModifierFlags, NSMenu, NSMenuItem};
use objc2_foundation::NSString;
use queen_engine_webkit::native::{StandardAction, menu_item, standard_menu_item};

use super::Commands;
use crate::brand;
use crate::library::Entry;
use crate::shell::{Command, short_host};

const BOOKMARKS: &str = "Bookmarks";

type Items = Vec<Retained<NSMenuItem>>;

pub fn install(commands: &Commands, mtm: MainThreadMarker) {
    let command = |title: &str, key: &str, shift: bool, command: Command| {
        let commands = commands.clone();
        menu_item(title, key, shift, move || commands.send(command.clone()), mtm)
    };
    let with_control = |title: &str, shift: bool, to: Command| {
        let item = command(title, "\t", shift, to);
        let shift = if shift { NSEventModifierFlags::Shift } else { NSEventModifierFlags::empty() };
        item.setKeyEquivalentModifierMask(NSEventModifierFlags::Control | shift);
        item
    };
    let standard = |title: &str, key: &str, action| standard_menu_item(title, key, action, mtm);
    let line = || NSMenuItem::separatorItem(mtm);

    let name = brand::DISPLAY_NAME;
    let app = vec![
        standard(&format!("Hide {name}"), "h", StandardAction::Hide),
        line(),
        standard(&format!("Quit {name}"), "q", StandardAction::Quit),
    ];
    let file = vec![
        command("New Tab", "t", false, Command::NewTab),
        command("New Private Tab", "n", true, Command::NewPrivateTab),
        command("Reopen Closed Tab", "t", true, Command::ReopenTab),
        command("Open Address…", "l", false, Command::FocusAddress),
        line(),
        command("Close Tab", "w", false, Command::CloseActiveTab),
        line(),
        command("Print…", "p", false, Command::Print),
    ];
    let edit = vec![
        standard("Undo", "z", StandardAction::Undo),
        standard("Redo", "Z", StandardAction::Redo),
        line(),
        standard("Cut", "x", StandardAction::Cut),
        standard("Copy", "c", StandardAction::Copy),
        standard("Paste", "v", StandardAction::Paste),
        standard("Select All", "a", StandardAction::SelectAll),
        line(),
        command("Find in Page…", "f", false, Command::Find),
        command("Find Next", "g", false, Command::FindNext),
        command("Find Previous", "g", true, Command::FindPrevious),
    ];
    let view = vec![
        command("Reload Page", "r", false, Command::Reload),
        command("Stop", ".", false, Command::Stop),
        line(),
        command("Zoom In", "+", false, Command::ZoomIn),
        command("Zoom Out", "-", false, Command::ZoomOut),
        command("Actual Size", "0", false, Command::ZoomReset),
        line(),
        command("Protection on This Site…", "", false, Command::ToggleShield),
        command("Assistant", "j", false, Command::ToggleAssistant),
    ];
    let history = vec![
        command("Back", "[", false, Command::Back),
        command("Forward", "]", false, Command::Forward),
        line(),
        command("Clear History…", "", false, Command::AskToClearHistory),
    ];
    let window = vec![
        standard("Minimize", "m", StandardAction::Minimize),
        line(),
        with_control("Show Next Tab", false, Command::NextTab),
        with_control("Show Previous Tab", true, Command::PreviousTab),
    ];

    let bar = NSMenu::new(mtm);
    for (title, items) in [
        (name, app),
        ("File", file),
        ("Edit", edit),
        ("View", view),
        ("History", history),
        (BOOKMARKS, bookmark_items(&[], commands, mtm)),
        ("Window", window),
    ] {
        let title = NSString::from_str(title);
        let menu = NSMenu::new(mtm);
        menu.setTitle(&title);
        items.iter().for_each(|item| menu.addItem(item));
        let holder = NSMenuItem::new(mtm);
        holder.setTitle(&title);
        holder.setSubmenu(Some(&menu));
        bar.addItem(&holder);
    }
    NSApplication::sharedApplication(mtm).setMainMenu(Some(&bar));
}

/// Puts the bookmarks into their menu, if there is a menu bar.
pub fn show_bookmarks(bookmarks: &[Entry], commands: &Commands, mtm: MainThreadMarker) {
    let bar = NSApplication::sharedApplication(mtm).mainMenu();
    let holder = bar.and_then(|bar| bar.itemWithTitle(&NSString::from_str(BOOKMARKS)));
    let Some(menu) = holder.and_then(|holder| holder.submenu()) else { return };
    menu.removeAllItems();
    for item in bookmark_items(bookmarks, commands, mtm) {
        menu.addItem(&item);
    }
}

fn bookmark_items(bookmarks: &[Entry], commands: &Commands, mtm: MainThreadMarker) -> Items {
    let item = |title: &str, key: &str, command: Command| {
        let commands = commands.clone();
        menu_item(title, key, false, move || commands.send(command.clone()), mtm)
    };
    let mut items = vec![item("Bookmark This Page", "d", Command::ToggleBookmark)];
    if !bookmarks.is_empty() {
        items.push(NSMenuItem::separatorItem(mtm));
    }
    for bookmark in bookmarks {
        let address = bookmark.address.display();
        let host = short_host(&bookmark.address.host().unwrap_or_default());
        let title = if bookmark.title.is_empty() { &host } else { &bookmark.title };
        let open = item(title, "", Command::SubmitAddress(address.clone()));
        open.setToolTip(Some(&NSString::from_str(&address)));
        items.push(open);
    }
    items
}

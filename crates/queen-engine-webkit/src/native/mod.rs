// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Safe wrappers for the few AppKit calls that need `unsafe` code.
//!
//! The window code in `queen-app` forbids `unsafe`. AppKit's targets, delegates
//! and subclasses need it, so they are here. Nothing here knows about web pages.

mod action;
mod color;
mod field;
mod hover;
mod image;
mod links;
mod signal;
mod timer;
mod window;

pub use action::{StandardAction, click, menu_item, on_action, standard_menu_item};
pub use color::{color, looks_dark, serif};
pub use field::{AddressField, FieldEvent};
pub use hover::HoverBox;
pub use image::{copy_picture, image_of_dots, image_to_png, view_to_png, window_to_png};
pub use links::{ask_to_be_default_browser, on_open_link};
pub use signal::on_terminate_signal;
pub use timer::after;
pub use window::ShellWindow;

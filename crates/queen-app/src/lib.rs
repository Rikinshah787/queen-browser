// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The browser: window, tabs and toolbar.
//!
//! - `shell` holds all decisions. It talks to the engine and to the window
//!   through traits, so tests can run it without either.
//! - `window` draws what `shell` says and reports what the user does.
//! - Everything else is small and has no state.

#![forbid(unsafe_code)]

pub mod address;
pub mod brand;
pub mod cli;
pub mod headless;
pub mod profile;
pub mod settings;
pub mod shell;
pub mod shortcuts;
pub mod tabs;
pub mod window;

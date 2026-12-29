// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The browser: window, tabs and toolbar.
//!
//! - `shell` holds all decisions. It talks to the engine and to the window
//!   through traits, so tests can run it without either.
//! - `window` draws what `shell` says and reports what the user does.
//! - `library` keeps the history and the bookmarks.
//! - `assistant` connects the AI agent with the panel next to the page.
//! - Everything else is small and has no state.

#![forbid(unsafe_code)]

pub mod address;
pub mod assistant;
pub mod brand;
pub mod cli;
pub mod headless;
pub mod library;
pub mod mcp;
pub mod profile;
pub mod settings;
pub mod shell;
pub mod shortcuts;
pub mod tabs;
pub mod window;

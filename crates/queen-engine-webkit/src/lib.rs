// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The engine interface on top of the WebKit that ships with macOS.
//!
//! This is the only crate in the project that may contain `unsafe` code. The
//! rest of the browser uses [`WebKitEngine`] through `queen_engine::Engine`, plus
//! the few safe AppKit helpers in [`native`] that need `unsafe` inside.

mod block;
mod delegate;
mod download;
mod elements;
mod engine;
mod frames;
mod input;
pub mod native;
mod page;
mod pending;
mod print;
mod reply;
mod script;
mod session;
mod snapshot;
mod trackers;
mod view;

pub use engine::WebKitEngine;

// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Helpers for tests that need a real window, a real engine and a web server.
//! Tests never use the internet.

#![forbid(unsafe_code)]

mod runner;
mod server;

pub use runner::{Test, pump_for, run_all, wait_for, wait_until};
pub use server::{Request, Response, Server};

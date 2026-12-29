// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! An AI agent for web pages, in parts that do not trust each other.
//!
//! - `hands` can look at a page and use it. It decides nothing.
//! - `rules` decides what needs the OK of the user. It is plain code: no model and no
//!   page can change its mind.
//! - `task` follows a small fixed plan, and asks a model only small questions: what the
//!   request is about, one name from a short list, and the answer. `compare` finds the
//!   cheapest row of a list without a model.
//! - `run` lets all of this wait for answers without blocking the window.
//!
//! Nothing here knows a web engine, a model or a window by name.

#![forbid(unsafe_code)]

mod compare;
pub mod hands;
pub mod rules;
pub mod run;
pub mod task;
mod words;

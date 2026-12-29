// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The engine interface. Shell, privacy and agent code use these traits and
//! types and never call a web engine directly, so the engine can be replaced.
//!
//! Nothing in this crate names WebKit or any other engine. An engine that lacks
//! a feature reports it in [`Capabilities`] and returns
//! [`EngineError::Unsupported`]. It never does nothing silently.

#![forbid(unsafe_code)]

mod address;
mod engine;
mod error;
mod event;
mod ids;
mod policy;
mod types;
mod untrusted;

pub use address::{AddressRefused, WebAddress};
pub use engine::{Capabilities, Engine, Reply, RequestControl};
pub use error::{EngineError, Feature, LoadError, LoadErrorKind, Result};
pub use event::{DialogKind, Event, Permission};
pub use ids::{DialogId, ElementRef, FileChooserId, FrameId, PageId, SessionId};
pub use policy::{
    BlockReason, NavigationCause, NavigationDecision, NavigationRequest, Reach, check_address,
    check_reach,
};
pub use types::{
    DialogAnswer, ElementInfo, Exceptions, Image, InputEvent, Key, PageState, Point, Rect,
    SessionKind, SessionName,
};
pub use untrusted::Untrusted;

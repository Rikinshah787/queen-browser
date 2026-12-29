// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use std::fmt;

pub type Result<T, E = EngineError> = std::result::Result<T, E>;

/// A part of the interface that an engine may not have.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Feature {
    /// Scripts that the page cannot see or change.
    IsolatedScripts,
    /// Scripts in frames from other sites.
    CrossSiteFrames,
    /// Clicking elements inside frames.
    FramePositions,
    Screenshots,
    /// Input that a page cannot tell from that of a person.
    TrustedInput,
    Downloads,
    /// Input to a page that is not the one on screen.
    BackgroundInput,
    /// This key or input kind.
    InputKind,
    /// Events when the content of a page changes.
    PageChangeEvents,
    /// Seeing or stopping every request, not only navigations.
    RequestControl,
    /// Seeing when every request starts and ends.
    RequestLog,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EngineError {
    /// This engine cannot do it. The caller must use another way.
    Unsupported(Feature),
    NoSuchSession,
    NoSuchPage,
    /// The document is gone. Look at the page again.
    StaleFrame,
    /// The element is gone. Look at the page again.
    StaleElement,
    /// The process of the page ended before it could answer.
    PageCrashed,
    /// The dialog or file chooser was already answered or its page is gone.
    AlreadyAnswered,
    SessionInUse,
    TimedOut,
    /// There is no page to go back or forward to.
    NoHistory,
    /// The script stopped with an error. The text can come from the page.
    Script(String),
    /// A selector or other argument was not valid.
    InvalidArgument(String),
    Engine(String),
}

impl fmt::Display for EngineError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unsupported(feature) => write!(f, "this engine does not support {feature:?}"),
            Self::NoSuchSession => write!(f, "the session does not exist"),
            Self::NoSuchPage => write!(f, "the page does not exist"),
            Self::StaleFrame => write!(f, "the document is no longer there"),
            Self::StaleElement => write!(f, "the element is no longer there"),
            Self::PageCrashed => write!(f, "the page stopped working"),
            Self::AlreadyAnswered => write!(f, "the request is no longer open"),
            Self::SessionInUse => write!(f, "the session still has open pages"),
            Self::TimedOut => write!(f, "it took too long"),
            Self::NoHistory => write!(f, "there is no page to go to"),
            Self::Script(text) => write!(f, "script error: {text}"),
            Self::InvalidArgument(text) => write!(f, "invalid argument: {text}"),
            Self::Engine(text) => write!(f, "engine error: {text}"),
        }
    }
}

impl std::error::Error for EngineError {}

/// Why a page did not load.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LoadError {
    pub kind: LoadErrorKind,
    /// The engine's own explanation.
    pub message: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LoadErrorKind {
    /// Stopped by the user, the browser, the page or a newer load. Not a fault.
    Cancelled,
    /// The address or the file is not allowed, or the engine cannot open it. If our
    /// own rules refused it, another event says why.
    Refused,
    HostNotFound,
    CannotConnect,
    Offline,
    TimedOut,
    /// The certificate or the encrypted connection is not valid.
    Insecure,
    Other,
}

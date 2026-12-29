// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use crate::{ElementRef, FrameId, SessionId, Untrusted, WebAddress};

/// How a session keeps its data.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SessionKind {
    /// Kept in memory only. Two temporary sessions share nothing.
    Temporary,
    /// Kept on disk and found again by name.
    Named(SessionName),
}

/// 1 to 64 lower-case letters, digits or hyphens.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct SessionName(String);

impl SessionName {
    pub fn new(name: &str) -> Option<Self> {
        let valid = (1..=64).contains(&name.len())
            && name.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-');
        valid.then(|| Self(name.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Sites, as host names, for which the user turned a protection off. A name also
/// covers its subdomains. A port in a name does not count. IPv6 addresses do not work here.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Exceptions {
    /// These sites may load trackers.
    pub trackers: Vec<String>,
    /// These sites may open video call connections (WebRTC).
    pub calls: Vec<String>,
}

/// What a page is doing now.
#[derive(Clone, Debug)]
pub struct PageState {
    pub session: SessionId,
    /// The address of the document that is on screen, as told by that document.
    /// It is never the address of a load that has not replaced the page yet.
    /// `None` for a moment after a new document appears, until it is certain.
    pub address: Option<WebAddress>,
    /// The connection and everything that the page has loaded are encrypted.
    pub encrypted: bool,
    /// The document on screen has not told its address for half a second, perhaps
    /// because it is busy. It can show anything, so the user should know.
    pub unconfirmed: bool,
    pub title: Untrusted<String>,
    pub loading: bool,
    pub can_go_back: bool,
    pub can_go_forward: bool,
    /// The main document, once it has started.
    pub main_frame: Option<FrameId>,
    /// Hosts of trackers that the document tried to load and that were blocked. The
    /// engine does not see all of them, so there can be more.
    pub blocked: Vec<String>,
}

/// A position in the page's visible area, in CSS pixels from the top left.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl Rect {
    pub fn center(&self) -> Point {
        Point { x: self.x + self.width / 2.0, y: self.y + self.height / 2.0 }
    }
}

/// An element and where it is. Positions are relative to the frame it is in.
#[derive(Clone, Debug)]
pub struct ElementInfo {
    pub element: ElementRef,
    pub tag: Untrusted<String>,
    pub text: Untrusted<String>,
    pub rect: Rect,
    /// It has a size, is not hidden by style, and is inside the visible area.
    pub visible: bool,
}

/// A picture in PNG format.
#[derive(Clone, Debug)]
pub struct Image {
    pub width: u32,
    pub height: u32,
    pub png: Vec<u8>,
}

/// Input that the page sees as coming from a person.
#[derive(Clone, Debug, PartialEq)]
pub enum InputEvent {
    Click(Point),
    /// Scroll with the pointer at a place. Positive `dy` moves down the page.
    Scroll {
        at: Point,
        dy: f64,
    },
    /// Insert text where the cursor is.
    Text(String),
    Key(Key),
    /// The next script presses something for the user. The page sees nothing of this, but like
    /// a click it allows one new window.
    Script,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Enter,
    Tab,
    Escape,
    Backspace,
    ArrowUp,
    ArrowDown,
    ArrowLeft,
    ArrowRight,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DialogAnswer {
    Cancel,
    Accept,
    /// Accept a prompt with this text.
    AcceptText(String),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn session_names() {
        assert!(SessionName::new("work-2").is_some());
        for bad in ["", "Work", "a/b", "..", "a b", &"x".repeat(65)] {
            assert!(SessionName::new(bad).is_none(), "{bad}");
        }
    }
}

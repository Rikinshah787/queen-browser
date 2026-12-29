// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The documents that are in a page now.

use objc2::rc::Retained;
use objc2_web_kit::WKFrameInfo;
use queen_engine::FrameId;

/// A page could add frames without end, so we stop counting at some point.
const MAX_FRAMES: usize = 512;

pub struct Frame {
    pub id: FrameId,
    pub main: bool,
    /// Random number that our script gave to this document. A frame that has
    /// loaded something else has another one, so old labels cannot reach it.
    pub document: String,
    pub info: Retained<WKFrameInfo>,
}

#[derive(Default)]
pub struct Frames(Vec<Frame>);

impl Frames {
    pub fn clear(&mut self) {
        self.0.clear();
    }

    /// False if the document is already known or there are too many.
    pub fn add(&mut self, frame: Frame) -> bool {
        if self.has(&frame.document) || self.0.len() >= MAX_FRAMES {
            return false;
        }
        if frame.main {
            self.0.retain(|f| !f.main);
            self.0.insert(0, frame);
        } else {
            self.0.push(frame);
        }
        true
    }

    pub fn remove(&mut self, document: &str) -> Option<FrameId> {
        let index = self.0.iter().position(|f| f.document == document)?;
        Some(self.0.remove(index).id)
    }

    pub fn get(&self, id: FrameId) -> Option<&Frame> {
        self.0.iter().find(|f| f.id == id)
    }

    pub fn has(&self, document: &str) -> bool {
        self.0.iter().any(|f| f.document == document)
    }

    pub fn main(&self) -> Option<FrameId> {
        self.0.iter().find(|f| f.main).map(|f| f.id)
    }

    pub fn ids(&self) -> Vec<FrameId> {
        self.0.iter().map(|f| f.id).collect()
    }
}

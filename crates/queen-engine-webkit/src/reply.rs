// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Replies that are sent exactly once, even with a time limit.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use queen_engine::{EngineError, Reply, Result};

use crate::native::after;

/// A reply that several callbacks can hold. The first answer wins.
pub struct Once<T>(Rc<RefCell<Option<Reply<T>>>>);

impl<T> Clone for Once<T> {
    fn clone(&self) -> Self {
        Self(self.0.clone())
    }
}

impl<T: 'static> Once<T> {
    pub fn new(reply: Reply<T>) -> Self {
        Self(Rc::new(RefCell::new(Some(reply))))
    }

    /// Answers with `TimedOut` if nothing else has answered by then.
    pub fn with_limit(reply: Reply<T>, limit: Duration) -> Self {
        let once = Self::new(reply);
        let late = once.clone();
        after(limit, move || late.send(Err(EngineError::TimedOut)));
        once
    }

    pub fn send(&self, result: Result<T>) {
        // The borrow ends before the call, because the reply can start new work.
        let reply = self.0.borrow_mut().take();
        if let Some(reply) = reply {
            reply(result);
        }
    }

    /// Answer soon, but not before the current call has returned.
    pub fn send_later(&self, result: Result<T>) {
        let this = self.clone();
        after(Duration::ZERO, move || this.send(result));
    }
}

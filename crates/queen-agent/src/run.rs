// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Runs async tasks on the main thread.
//!
//! The engine, the model and the user all answer by calling a function later. With this,
//! code that needs many answers can still be read from top to bottom.

use std::cell::RefCell;
use std::future::poll_fn;
use std::pin::{Pin, pin};
use std::rc::{Rc, Weak};
use std::task::{Context, Poll, Waker};
use std::time::{Duration, Instant};

/// Calls a function once, after some time, on the main thread. In the app this is
/// `queen_engine_webkit::native::after`.
pub type Later = Rc<dyn Fn(Duration, Box<dyn FnOnce()>)>;

/// A task checks this often if its answer has come. That is short next to the work of a
/// page or a model, and it saves a real waker, which would need `unsafe` code.
const TICK: Duration = Duration::from_millis(10);

/// A task that runs. When this is dropped, the task stops and does nothing more.
#[must_use = "the task stops when this is dropped"]
pub struct Running(Rc<()>);

impl Running {
    pub fn is_done(&self) -> bool {
        Rc::weak_count(&self.0) == 0
    }
}

pub fn start(later: Later, task: impl Future<Output = ()> + 'static) -> Running {
    let running = Running(Rc::new(()));
    go_on(later, Rc::downgrade(&running.0), Box::pin(task));
    running
}

fn go_on(later: Later, owner: Weak<()>, mut task: Pin<Box<dyn Future<Output = ()>>>) {
    let again = later.clone();
    let step = move || {
        let wanted = owner.strong_count() > 0;
        if wanted && task.as_mut().poll(&mut Context::from_waker(Waker::noop())).is_pending() {
            go_on(again, owner, task);
        }
    };
    later(TICK, Box::new(step));
}

/// Asks something that answers by calling a function, and waits for the answer.
pub async fn answer<T: 'static>(ask: impl FnOnce(Box<dyn FnOnce(T)>)) -> T {
    let slot = Rc::new(RefCell::new(None));
    let put = slot.clone();
    ask(Box::new(move |value| *put.borrow_mut() = Some(value)));
    poll_fn(|_| slot.borrow_mut().take().map_or(Poll::Pending, Poll::Ready)).await
}

pub async fn sleep(time: Duration) {
    let end = Instant::now() + time;
    poll_fn(|_| if Instant::now() < end { Poll::Pending } else { Poll::Ready(()) }).await;
}

/// `None` if the work is not done in time.
pub async fn within<T>(limit: Duration, work: impl Future<Output = T>) -> Option<T> {
    let end = Instant::now() + limit;
    let mut work = pin!(work);
    poll_fn(|context| match work.as_mut().poll(context) {
        Poll::Ready(value) => Poll::Ready(Some(value)),
        Poll::Pending if Instant::now() < end => Poll::Pending,
        Poll::Pending => Poll::Ready(None),
    })
    .await
}

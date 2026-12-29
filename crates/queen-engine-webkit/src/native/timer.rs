// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use std::cell::Cell;
use std::ptr::NonNull;
use std::time::Duration;

use block2::RcBlock;
use objc2_foundation::{NSRunLoop, NSRunLoopCommonModes, NSTimer};

/// Calls `f` once on the main thread, after the current work and after `delay`.
pub fn after(delay: Duration, f: impl FnOnce() + 'static) {
    let f = Cell::new(Some(f));
    let block = RcBlock::new(move |_: NonNull<NSTimer>| {
        if let Some(f) = f.take() {
            f();
        }
    });
    // SAFETY: The timer copies the block and calls it on this thread's run loop. The common
    // modes make it run also while a menu is open or the window is being resized.
    unsafe {
        let timer =
            NSTimer::timerWithTimeInterval_repeats_block(delay.as_secs_f64(), false, &block);
        NSRunLoop::currentRunLoop().addTimer_forMode(&timer, NSRunLoopCommonModes);
    }
}

// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use std::io;

use dispatch2::{DispatchQueue, MainThreadBound};
use objc2::MainThreadMarker;

/// Calls `f` on the main thread when the program is asked to end with SIGTERM.
/// A second SIGTERM ends it at once, in case the main thread is stuck.
///
/// Call this before anything starts a thread. New threads copy the signal
/// settings, so then none of them can receive the signal instead of us.
pub fn on_terminate_signal(f: impl FnOnce() + 'static) -> io::Result<()> {
    let mtm = MainThreadMarker::new()
        .ok_or_else(|| io::Error::other("signals must be set up on the main thread"))?;
    let f = MainThreadBound::new(f, mtm);
    // SAFETY: `signals` is filled in by `sigemptyset` before it is read, and all pointers
    // are valid during the calls.
    let signals = unsafe {
        let mut signals = std::mem::zeroed();
        libc::sigemptyset(&mut signals);
        libc::sigaddset(&mut signals, libc::SIGTERM);
        match libc::pthread_sigmask(libc::SIG_BLOCK, &signals, std::ptr::null_mut()) {
            0 => signals,
            error => return Err(io::Error::from_raw_os_error(error)),
        }
    };
    std::thread::Builder::new().name("signals".into()).spawn(move || {
        wait(&signals);
        DispatchQueue::main().exec_async(move || {
            if let Some(mtm) = MainThreadMarker::new() {
                f.into_inner(mtm)();
            }
        });
        wait(&signals);
        std::process::exit(1);
    })?;
    Ok(())
}

fn wait(signals: &libc::sigset_t) {
    let mut signal = 0;
    // SAFETY: Both pointers are valid during the call. It fails only for an invalid set.
    unsafe { libc::sigwait(signals, &mut signal) };
}

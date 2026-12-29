// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! macOS allows windows only on the main thread, and Rust runs tests on other
//! threads. These tests therefore have their own `main`, which calls `run_all`.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::process::ExitCode;
use std::sync::Once;
use std::time::{Duration, Instant};

use objc2_app_kit::{NSApplication, NSEventMask, NSEventType};
use objc2_foundation::{MainThreadMarker, NSDate, ns_string};

pub type Test = (&'static str, fn());

/// Runs the tests one after another. Arguments select tests by part of their name.
/// `QUEEN_SKIP_TESTS` has the full names of those that a Mac without a real screen cannot do.
pub fn run_all(tests: &[Test]) -> ExitCode {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "--list") {
        tests.iter().for_each(|(name, _)| println!("{name}: test"));
        return ExitCode::SUCCESS;
    }
    let wanted: Vec<_> = args.iter().filter(|a| !a.starts_with('-')).collect();
    let is_wanted = |name: &str| wanted.is_empty() || wanted.iter().any(|w| name.contains(*w));

    let skipped = std::env::var("QUEEN_SKIP_TESTS").unwrap_or_default();

    let (mut passed, mut failed) = (0, Vec::new());
    for (name, test) in tests.iter().filter(|(name, _)| is_wanted(name)) {
        if skipped.split(' ').any(|skip| skip == *name) {
            println!("test {name} ... SKIPPED, as QUEEN_SKIP_TESTS wants");
            continue;
        }
        let start = Instant::now();
        let ok = catch_unwind(AssertUnwindSafe(test)).is_ok();
        let time = start.elapsed().as_secs_f64();
        println!("test {name} ... {} ({time:.2}s)", if ok { "ok" } else { "FAILED" });
        if ok { passed += 1 } else { failed.push(*name) }
    }
    remove_own_folders();
    println!("\ntest result: {passed} passed; {} failed {failed:?}", failed.len());
    if failed.is_empty() && passed > 0 { ExitCode::SUCCESS } else { ExitCode::FAILURE }
}

/// macOS makes folders for each program that shows web pages. The name of a test
/// program has a random part, so every new build would leave more behind.
fn remove_own_folders() {
    let exe = std::env::current_exe().ok();
    let name = exe.as_deref().and_then(|p| p.file_name()).and_then(|n| n.to_str());
    let (Some(name), Some(home)) = (name, std::env::home_dir()) else {
        return;
    };
    // Cargo's names end in a 16-digit hash. Do not touch the folder of anything else.
    let hash = name.rsplit('-').next().unwrap_or_default();
    if hash.len() != 16 || !hash.bytes().all(|b| b.is_ascii_hexdigit()) {
        return;
    }
    for parent in ["WebKit", "Caches", "HTTPStorages"] {
        // Not every folder exists.
        let _ = std::fs::remove_dir_all(home.join("Library").join(parent).join(name));
    }
    let _ = std::fs::remove_file(home.join(format!("Library/Preferences/{name}.plist")));
}

/// Lets the window system and the engine work for a moment.
fn pump() {
    let mtm = MainThreadMarker::new().expect("tests run on the main thread");
    let app = NSApplication::sharedApplication(mtm);
    let until = NSDate::dateWithTimeIntervalSinceNow(0.01);
    let event = app.nextEventMatchingMask_untilDate_inMode_dequeue(
        NSEventMask::Any,
        Some(&until),
        ns_string!("kCFRunLoopDefaultMode"),
        true,
    );
    let Some(event) = event else { return };
    if is_from_the_user(event.r#type()) {
        // The windows are visible, so someone at this Mac can click on them. The
        // tests give their own input directly to the window, not through here.
        static TOLD: Once = Once::new();
        TOLD.call_once(|| println!("(someone uses this Mac: real clicks and keys are ignored)"));
        return;
    }
    app.sendEvent(&event);
}

fn is_from_the_user(kind: NSEventType) -> bool {
    [
        NSEventType::KeyDown,
        NSEventType::LeftMouseDown,
        NSEventType::RightMouseDown,
        NSEventType::OtherMouseDown,
        NSEventType::ScrollWheel,
    ]
    .contains(&kind)
}

pub fn pump_for(time: Duration) {
    let end = Instant::now() + time;
    while Instant::now() < end {
        pump();
    }
}

/// Works until `done` is true. False if it takes longer than ten seconds.
pub fn wait_until(mut done: impl FnMut() -> bool) -> bool {
    let end = Instant::now() + Duration::from_secs(10);
    while !done() {
        if Instant::now() > end {
            return false;
        }
        pump();
    }
    true
}

/// Works until `get` has a value.
#[track_caller]
pub fn wait_for<T>(what: &str, mut get: impl FnMut() -> Option<T>) -> T {
    let end = Instant::now() + Duration::from_secs(10);
    loop {
        if let Some(value) = get() {
            return value;
        }
        assert!(Instant::now() < end, "timed out waiting for {what}");
        pump();
    }
}

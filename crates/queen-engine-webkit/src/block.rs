// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Requests of scripts, images and the like that a page may not make.
//!
//! WebKit does not show them to us, but it follows a block list. The rules say the
//! same as `queen_engine::check_reach`: a page may not ask for anything that is closer
//! to the user than itself.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use block2::RcBlock;
use objc2::rc::Retained;
use objc2::{MainThreadMarker, Message};
use objc2_foundation::{NSDate, NSDefaultRunLoopMode, NSError, NSRunLoop, NSString};
use objc2_web_kit::{WKContentRuleList, WKContentRuleListStore};
use serde_json::{Value, json};

const THIS_COMPUTER: &[&str] =
    &[r"127\.[0-9.]+", r"0\.[0-9.]+", r"([^/:@]*\.)?localhost\.?", r"\[::1?\]", r"\[::ffff:.*\]"];
const LOCAL_NETWORK: &[&str] = &[
    r"10\.[0-9.]+",
    r"172\.1[6-9]\.[0-9.]+",
    r"172\.2[0-9]\.[0-9.]+",
    r"172\.3[01]\.[0-9.]+",
    r"192\.168\.[0-9.]+",
    r"169\.254\.[0-9.]+",
    r"100\.6[4-9]\.[0-9.]+",
    r"100\.[7-9][0-9]\.[0-9.]+",
    r"100\.1[01][0-9]\.[0-9.]+",
    r"100\.12[0-7]\.[0-9.]+",
    r"\[f[cd][0-9a-f][0-9a-f]:.*\]",
    r"\[fe[89ab][0-9a-f]:.*\]",
    r"[^/:@.\[]+\.?",
    r"[^/:@]*\.local\.?",
    r"[^/:@]*\.internal\.?",
    r"[^/:@]*\.home\.arpa\.?",
];

fn rules() -> String {
    let addresses = |hosts: &[&str]| -> Vec<String> {
        hosts.iter().map(|host| format!("^[a-z]+://([^/@]*@)?{host}[:/]")).collect()
    };
    let (here, near) = (addresses(THIS_COMPUTER), addresses(LOCAL_NETWORK));
    let all = [&here[..], &near[..]].concat();
    let block = |to: &String, from: &[String]| {
        let trigger = json!({ "url-filter": to, "unless-top-url": from });
        json!({ "trigger": trigger, "action": { "type": "block" } })
    };
    let rules = here.iter().map(|to| block(to, &here));
    rules.chain(near.iter().map(|to| block(to, &all))).collect::<Value>().to_string()
}

/// Compiles the rules and waits for them, which takes some milliseconds. A page never
/// opens without them.
pub fn compile(mtm: MainThreadMarker) -> Retained<WKContentRuleList> {
    let result = Rc::new(RefCell::new(None));
    let done = result.clone();
    let done = RcBlock::new(move |list: *mut WKContentRuleList, error: *mut NSError| {
        // SAFETY: WebKit passes null or a valid object that lives during this call.
        let (list, error) = unsafe { (list.as_ref(), error.as_ref()) };
        *done.borrow_mut() = Some(list.map(Message::retain).ok_or_else(|| format!("{error:?}")));
    });
    // SAFETY: On the main thread, and WebKit copies the block.
    unsafe {
        WKContentRuleListStore::defaultStore(mtm)
            .expect("WebKit has a store for block lists")
            .compileContentRuleListForIdentifier_encodedContentRuleList_completionHandler(
                Some(&NSString::from_str("queen-local-network")),
                Some(&NSString::from_str(&rules())),
                Some(&done),
            );
    }
    let start = Instant::now();
    while result.borrow().is_none() && start.elapsed() < Duration::from_secs(10) {
        let soon = NSDate::dateWithTimeIntervalSinceNow(0.01);
        // SAFETY: The mode is a constant of the system.
        NSRunLoop::currentRunLoop().runMode_beforeDate(unsafe { NSDefaultRunLoopMode }, &soon);
    }
    let list = result.borrow_mut().take();
    list.expect("WebKit compiles the block list").expect("the block list is valid")
}

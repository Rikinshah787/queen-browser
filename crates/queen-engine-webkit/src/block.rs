// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Requests of scripts, images and the like that a page may not make.
//!
//! WebKit does not show them to us, but it follows a block list. The rules say the
//! same as `queen_engine::check_reach`: a page may not ask for anything that is closer
//! to the user than itself.

use std::cell::{Cell, RefCell};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::rc::Rc;
use std::time::{Duration, Instant};

use block2::RcBlock;
use objc2::rc::Retained;
use objc2::{MainThreadMarker, Message};
use objc2_foundation::{NSArray, NSDate, NSDefaultRunLoopMode, NSError, NSRunLoop, NSString};
use objc2_web_kit::{WKContentRuleList, WKContentRuleListStore};
use serde_json::{Value, json};

use crate::native::after;
use crate::trackers;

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

type Compiled = Result<Retained<WKContentRuleList>, String>;
type Then = Box<dyn FnOnce(Compiled)>;

/// How often a list may fail to compile.
const TRIES: u32 = 20;
const PAUSE: Duration = Duration::from_millis(100);

/// A list that WebKit keeps on disk, once it has compiled it. The name contains a hash of
/// the rules, so that a new version of them never finds the old ones.
#[derive(Clone)]
pub struct RuleList {
    store: Retained<WKContentRuleListStore>,
    kind: &'static str,
    name: String,
}

impl RuleList {
    pub fn new(
        store: Retained<WKContentRuleListStore>,
        kind: &'static str,
        rules: impl Hash,
    ) -> Self {
        let mut hasher = DefaultHasher::new();
        rules.hash(&mut hasher);
        Self { store, kind, name: format!("{kind}-{:016x}", hasher.finish()) }
    }

    /// Takes a moment. Gives an error if there is no such list, or if WebKit cannot read it.
    pub fn look_up(&self, then: Then) {
        let name = NSString::from_str(&self.name);
        // SAFETY: On the main thread, and WebKit copies the block.
        unsafe {
            self.store.lookUpContentRuleListForIdentifier_completionHandler(
                Some(&name),
                Some(&callback(then)),
            );
        }
    }

    pub fn compile(self, rules: &str, then: Then) {
        self.try_to_compile(NSString::from_str(rules), TRIES, then);
    }

    /// When two programs compile the same list at the same moment, WebKit fails in one of
    /// them. So this looks for the list of the other program before it tries again.
    fn try_to_compile(self, rules: Retained<NSString>, tries: u32, then: Then) {
        let (store, name) = (self.store.clone(), NSString::from_str(&self.name));
        let own_rules = rules.clone();
        let done = callback(Box::new(move |result| match result {
            Err(_) if tries > 1 => after(PAUSE, move || {
                self.clone().look_up(Box::new(move |found| match found {
                    Ok(list) => then(Ok(list)),
                    Err(_) => self.try_to_compile(own_rules, tries - 1, then),
                }));
            }),
            Ok(list) => {
                self.remove_older();
                then(Ok(list));
            }
            failed => then(failed),
        }));
        // SAFETY: On the main thread, and WebKit copies the block.
        unsafe {
            store.compileContentRuleListForIdentifier_encodedContentRuleList_completionHandler(
                Some(&name),
                Some(&rules),
                Some(&done),
            );
        }
    }

    /// A compiled list can take many megabytes, so only the newest one of its kind stays.
    fn remove_older(&self) {
        let own = self.clone();
        let remove = RcBlock::new(move |names: *mut NSArray<NSString>| {
            // SAFETY: WebKit passes null or a valid object that lives during this call.
            let names = unsafe { names.as_ref() }.map(NSArray::to_vec).unwrap_or_default();
            for name in names {
                let text = name.to_string();
                if text.starts_with(own.kind) && text != own.name {
                    let done = RcBlock::new(|_: *mut NSError| {});
                    // SAFETY: On the main thread, and WebKit copies the block.
                    unsafe {
                        own.store.removeContentRuleListForIdentifier_completionHandler(
                            Some(&name),
                            Some(&done),
                        );
                    }
                }
            }
        });
        // SAFETY: On the main thread, and WebKit copies the block.
        unsafe { self.store.getAvailableContentRuleListIdentifiers(Some(&remove)) };
    }
}

/// What WebKit calls once, when it has looked for a list or compiled one.
fn callback(then: Then) -> RcBlock<dyn Fn(*mut WKContentRuleList, *mut NSError)> {
    let then = Cell::new(Some(then));
    RcBlock::new(move |list: *mut WKContentRuleList, error: *mut NSError| {
        // SAFETY: WebKit passes null or a valid object that lives during this call.
        let (list, error) = unsafe { (list.as_ref(), error.as_ref()) };
        if let Some(then) = then.take() {
            then(list.map(Message::retain).ok_or_else(|| format!("{error:?}")));
        }
    })
}

/// Waits for a list.
pub fn wait(start: impl FnOnce(Then)) -> Compiled {
    let result = Rc::new(RefCell::new(None));
    let put = result.clone();
    start(Box::new(move |list| *put.borrow_mut() = Some(list)));
    run_loop_until(Duration::from_secs(30), || result.borrow().is_some());
    result.take().unwrap_or_else(|| Err("no answer".into()))
}

pub fn run_loop_until(limit: Duration, done: impl Fn() -> bool) {
    let start = Instant::now();
    while !done() && start.elapsed() < limit {
        let soon = NSDate::dateWithTimeIntervalSinceNow(0.01);
        // SAFETY: The mode is a constant of the system.
        NSRunLoop::currentRunLoop().runMode_beforeDate(unsafe { NSDefaultRunLoopMode }, &soon);
    }
}

/// The rules for the local network. A page never opens without them.
pub fn local_network(mtm: MainThreadMarker) -> Retained<WKContentRuleList> {
    let rules = rules();
    let list = RuleList::new(trackers::store(mtm), "queen-local-network", &rules);
    wait(|then| list.look_up(then))
        .or_else(|_| wait(|then| list.compile(&rules, then)))
        .expect("WebKit compiles the block list")
}

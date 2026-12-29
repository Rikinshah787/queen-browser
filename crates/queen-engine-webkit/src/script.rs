// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Running our own scripts in the isolated world.

use std::time::Duration;

use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2_foundation::{NSDictionary, NSError, NSString};
use objc2_web_kit::{WKContentWorld, WKFrameInfo, WKWebView};
use queen_engine::{EngineError, Reply};

use crate::reply::Once;

const STALE: &str = "queen-stale-document";
/// `WKErrorJavaScriptInvalidFrameTarget`: the frame no longer exists.
const INVALID_FRAME: isize = 12;
/// `WKErrorWebContentProcessTerminated`.
const PROCESS_ENDED: isize = 2;
/// `WKErrorJavaScriptResultTypeIsUnsupported`. WebKit also gives this if the process
/// ends during a script. Our scripts return only text, which is always supported, so
/// for them it can mean nothing else.
const UNSUPPORTED_RESULT: isize = 5;

pub struct Target<'a> {
    pub view: &'a WKWebView,
    pub world: &'a WKContentWorld,
    pub frame: &'a WKFrameInfo,
    pub document: &'a str,
}

/// Runs the body of an async function and replies with its value as JSON. The
/// body does not start if the frame has loaded another document.
pub fn run(target: Target<'_>, body: &str, limit: Duration, reply: Reply<String>) {
    let source = NSString::from_str(&format!(
        "if (globalThis.__queen?.doc !== queenDocument) throw new Error('{STALE}');\n\
         const queenResult = await (async () => {{\n{body}\n}})();\n\
         return JSON.stringify(queenResult === undefined ? null : queenResult);"
    ));
    let key = NSString::from_str("queenDocument");
    let value: Retained<AnyObject> = NSString::from_str(target.document).into();
    let arguments = NSDictionary::from_retained_objects(&[&*key], &[value]);

    let done = text_reply(limit, reply);
    // SAFETY: On the main thread. The dictionary has string keys and a string value, which
    // are types that WebKit accepts, and WebKit copies the block.
    unsafe {
        target.view.callAsyncJavaScript_arguments_inFrame_inContentWorld_completionHandler(
            &source,
            Some(&arguments),
            Some(target.frame),
            target.world,
            Some(&done),
        );
    }
}

/// The number and the address of the document that is in the main frame now, with a
/// space between them.
pub fn document(view: &WKWebView, world: &WKContentWorld, reply: Reply<String>) {
    let source = NSString::from_str("`${globalThis.__queen?.doc} ${location.href}`");
    let done = text_reply(Duration::from_secs(5), reply);
    // SAFETY: On the main thread. No frame means the main frame, and WebKit copies the block.
    unsafe {
        view.evaluateJavaScript_inFrame_inContentWorld_completionHandler(
            &source,
            None,
            world,
            Some(&done),
        );
    }
}

type ScriptBlock = RcBlock<dyn Fn(*mut AnyObject, *mut NSError)>;

/// Passes on a result that must be text.
fn text_reply(limit: Duration, reply: Reply<String>) -> ScriptBlock {
    let once = Once::with_limit(reply, limit);
    RcBlock::new(move |value: *mut AnyObject, error: *mut NSError| {
        // SAFETY: WebKit passes null or a valid object that lives during this call.
        let (value, error) = unsafe { (value.as_ref(), error.as_ref()) };
        once.send_later(match (value, error) {
            (_, Some(error)) => Err(script_error(error)),
            (Some(value), None) => match value.downcast_ref::<NSString>() {
                Some(text) => Ok(text.to_string()),
                None => Err(EngineError::Script("no result".into())),
            },
            (None, None) => Err(EngineError::Script("no result".into())),
        });
    })
}

fn script_error(error: &NSError) -> EngineError {
    match error.code() {
        INVALID_FRAME => return EngineError::StaleFrame,
        PROCESS_ENDED | UNSUPPORTED_RESULT => return EngineError::PageCrashed,
        _ => {}
    }
    let key = NSString::from_str("WKJavaScriptExceptionMessage");
    let message = error
        .userInfo()
        .objectForKey(&key)
        .and_then(|value| value.downcast_ref::<NSString>().map(ToString::to_string))
        .unwrap_or_else(|| error.localizedDescription().to_string());
    if message.contains(STALE) { EngineError::StaleFrame } else { EngineError::Script(message) }
}

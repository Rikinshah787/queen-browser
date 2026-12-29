// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The language model that comes with macOS. It runs on this Mac: there is no account and
//! no key, and nothing is sent to anyone.
//!
//! All `unsafe` code that calls Swift is here.

use std::ffi::{CStr, CString, c_char, c_void};

use objc2::MainThreadMarker;
use queen_agent::task::{ModelReply, NoAnswer, Prompt};
use serde_json::{Value, json};

/// The longest answer. One token is about four letters of English.
const MAX_TOKENS: i32 = 700;

unsafe extern "C" {
    fn queen_mac_model_state() -> i32;
    fn queen_mac_model_ask(
        instructions: *const c_char,
        prompt: *const c_char,
        fields: *const c_char,
        max_tokens: i32,
        context: *mut c_void,
        reply: extern "C" fn(*mut c_void, i32, *const c_char),
    );
}

/// If the model can be used now, or what the user can do about it.
pub fn available() -> Result<(), &'static str> {
    // SAFETY: It has no arguments and only reads a state, which Swift allows on any thread.
    match unsafe { queen_mac_model_state() } {
        0 => Ok(()),
        1 => Err("This Mac cannot run the language model of macOS."),
        2 => Err("The assistant uses the language model of macOS. \
                  Turn on Apple Intelligence in System Settings."),
        3 => Err("macOS is still loading its language model. Try again later."),
        _ => Err("The language model of macOS is not available."),
    }
}

/// Asks the model once. The reply comes later, on the main thread.
pub fn ask(prompt: &Prompt, reply: ModelReply, _main_thread: MainThreadMarker) {
    let fields = prompt
        .fields
        .iter()
        .map(|field| json!({ "name": field.name, "about": field.about, "choices": field.choices }));
    let fields = fields.collect::<Value>().to_string();
    let [instructions, text, fields] =
        [&prompt.instructions, &prompt.text, &fields].map(|text| for_c(text));
    let context = Box::into_raw(Box::new(reply)).cast();
    // SAFETY: Swift copies the three texts before it returns. It calls `answered` once, later,
    // with the same `context` and on the main thread, which is where we are now.
    unsafe {
        queen_mac_model_ask(
            instructions.as_ptr(),
            text.as_ptr(),
            fields.as_ptr(),
            MAX_TOKENS,
            context,
            answered,
        );
    }
}

/// In C, a text ends at the first zero, so there must be none in it.
fn for_c(text: &str) -> CString {
    CString::new(text.replace('\0', "")).unwrap_or_default()
}

extern "C" fn answered(context: *mut c_void, problem: i32, text: *const c_char) {
    // SAFETY: `ask` made this pointer from a box of this type, and it comes back only once.
    let reply = unsafe { Box::from_raw(context.cast::<ModelReply>()) };
    // SAFETY: Swift passes a text that ends with a zero and lives during this call.
    let text = unsafe { CStr::from_ptr(text) }.to_string_lossy().into_owned();
    reply(match problem {
        0 => Ok(text),
        1 => Err(NoAnswer::TooLong),
        2 => Err(NoAnswer::Refused),
        _ => Err(NoAnswer::Other(format!("The model of macOS had a problem: {text}"))),
    });
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use super::*;

    fn reply_to(problem: i32) -> Result<String, NoAnswer> {
        let got = Rc::new(RefCell::new(None));
        let put = got.clone();
        let reply: ModelReply = Box::new(move |answer| *put.borrow_mut() = Some(answer));
        answered(Box::into_raw(Box::new(reply)).cast(), problem, c"a text".as_ptr());
        got.take().expect("a reply")
    }

    #[test]
    fn replies_with_the_answer_or_the_problem() {
        assert_eq!(reply_to(0), Ok("a text".into()));
        assert_eq!(reply_to(1), Err(NoAnswer::TooLong));
        assert_eq!(reply_to(2), Err(NoAnswer::Refused));
        assert!(matches!(reply_to(3), Err(NoAnswer::Other(why)) if why.contains("a text")));
    }

    #[test]
    fn a_zero_does_not_end_a_text() {
        assert_eq!(for_c("a\0b").as_c_str(), c"ab");
    }
}

// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What the user does while the assistant works is not the assistant's business.

mod support;

use std::cell::{Cell, RefCell};
use std::process::ExitCode;
use std::rc::Rc;
use std::time::{Duration, Instant};

use objc2::MainThreadMarker;
use queen_agent::task::{Model, NoAnswer};
use queen_app::assistant::Assistant;
use queen_engine_webkit::native::after;
use queen_testkit::{Request, Response, Server, pump_for, wait_until};
use serde_json::{Map, Value};
use support::{Browser, run};

fn main() -> ExitCode {
    run(&[
        ("assistant_stays_on_its_page", assistant_stays_on_its_page),
        ("a_question_does_not_take_the_keyboard", a_question_does_not_take_the_keyboard),
        ("an_answer_is_one_paragraph", an_answer_is_one_paragraph),
        ("private_answers_go_with_the_last_private_tab", private_answers_go_with_the_private_tab),
    ])
}

fn site(r: &Request) -> Response {
    Response::html(match r.path.as_str() {
        "/shop" => "<title>Shop</title><h1>Lamps</h1><a href=/details>Details</a>",
        // Never calm, so the step takes up to ten seconds.
        "/details" => {
            "<title>Details</title><p id=p>0</p><script>let n=0;setInterval(()=>p.textContent=++n,60)</script>"
        }
        "/bank" => {
            "<title>My bank</title><p>Your balance is 4321 dollars, account SECRET-ACCOUNT.</p>"
        }
        "/join" => {
            "<title>Join</title><form action=/j><input aria-label=Name name=n oninput=\"document.title='got '+this.value\"><button>Join</button></form>"
        }
        "/mine" => "<title>Mine</title><input type=password aria-label=Password autofocus>",
        _ => "",
    })
}

fn assistant_stays_on_its_page() {
    let mtm = MainThreadMarker::new().expect("main thread");
    let server = Server::start(site);
    let browser = Browser::start(&[server.url("/shop")]);
    browser.wait_titles(&["Shop"]);
    let prompts: Rc<RefCell<Vec<String>>> = Rc::default();
    let seen = prompts.clone();
    let model: Model = Rc::new(move |prompt, reply| {
        seen.borrow_mut().push(prompt.text.clone());
        let bank = prompt.text.contains("SECRET-ACCOUNT");
        let mut out = Map::new();
        for f in &prompt.fields {
            let v = match f.name.as_str() {
                "wants" => "an answer",
                "found" if bank => "yes",
                "found" => "no",
                "quote" if bank => "Your balance is 4321 dollars",
                "answer" if bank => "Your balance is 4321 dollars.",
                "next" => f
                    .choices
                    .as_deref()
                    .unwrap_or_default()
                    .iter()
                    .find(|c| c.contains("Details"))
                    .map_or("none of these", String::as_str),
                _ => "",
            };
            out.insert(f.name.clone(), v.into());
        }
        reply(Ok(Value::Object(out).to_string()));
    });
    let assistant = Assistant::new(
        browser.engine.clone(),
        browser.window.clone(),
        model,
        Rc::new(|_| None),
        mtm,
    );
    assert!(browser.press("j"));
    let panel = assistant.panel.clone();
    panel.type_and_ask("How much is the lamp");
    assert!(wait_until(|| browser.window.tab_titles() == ["Details"]));
    pump_for(Duration::from_millis(600));
    // The user goes to another matter, in a private tab.
    assert!(browser.press("N"));
    browser.type_address(&server.url("/bank"));
    let end = Instant::now() + Duration::from_secs(40);
    while panel.is_busy() && Instant::now() < end {
        pump_for(Duration::from_millis(50));
    }
    let leaked = prompts.borrow().iter().any(|p| p.contains("SECRET-ACCOUNT"));
    println!("tabs {:?}", browser.window.tab_titles());
    println!("panel {:#?}", panel.texts());
    assert!(!leaked, "the private tab that the user opened went to the model");
}

/// The user is typing a password in another tab when the assistant asks for a value.
fn a_question_does_not_take_the_keyboard() {
    let mtm = MainThreadMarker::new().expect("main thread");
    let server = Server::start(site);
    let browser = Browser::start(&[server.url("/join")]);
    browser.wait_titles(&["Join"]);
    let model: Model = Rc::new(move |prompt, reply| {
        let mut out = Map::new();
        for f in &prompt.fields {
            let v = match f.name.as_str() {
                "wants" => "an action",
                "next" => f
                    .choices
                    .as_deref()
                    .unwrap_or_default()
                    .iter()
                    .find(|c| c.contains("Join"))
                    .map_or("none of these", String::as_str),
                _ => "",
            };
            out.insert(f.name.clone(), v.into());
        }
        // The model needs a moment, and the user does something else meanwhile.
        let out = Value::Object(out).to_string();
        after(Duration::from_millis(1500), move || reply(Ok(out)));
    });
    let assistant = Assistant::new(
        browser.engine.clone(),
        browser.window.clone(),
        model,
        Rc::new(|_| None),
        mtm,
    );
    assert!(browser.press("j"));
    let panel = assistant.panel.clone();
    panel.type_and_ask("Join the list");
    assert!(browser.press("t"));
    browser.type_address(&server.url("/mine"));
    assert!(wait_until(|| browser.window.tab_titles().iter().any(|t| t == "Mine")));
    pump_for(Duration::from_millis(300));
    browser.click_page("input");
    assert!(wait_until(|| panel.question().is_some()), "{:?}", panel.texts());
    // The user has not looked at the panel, and goes on typing their password.
    for key in ["h", "u", "n", "t", "e", "r", "2"] {
        browser.plain_key(0, key);
    }
    browser.plain_key(36, "\r");
    pump_for(Duration::from_secs(3));
    println!("panel {:#?}", panel.texts());
    assert!(
        !panel.texts().iter().any(|t| t.contains("hunter2")),
        "the password went to the assistant"
    );
}

fn private_answers_go_with_the_private_tab() {
    let mtm = MainThreadMarker::new().expect("main thread");
    let server = Server::start(site);
    let browser = Browser::start(&[server.url("/shop")]);
    browser.wait_titles(&["Shop"]);
    let is_slow = Rc::new(Cell::new(false));
    let slow = is_slow.clone();
    let model: Model = Rc::new(move |_, reply| {
        let time = Duration::from_millis(if slow.get() { 1000 } else { 0 });
        after(time, move || reply(Err(NoAnswer::Other("no model".into()))));
    });
    let search = Rc::new(|_: &str| None);
    let (engine, window) = (browser.engine.clone(), browser.window.clone());
    let assistant = Assistant::new(engine, window, model, search, mtm);
    let panel = &assistant.panel;
    let ask = |text| {
        panel.type_and_ask(text);
        assert!(wait_until(|| !panel.is_busy()));
    };
    let says = |text| panel.texts().iter().any(|line| line.contains(text));
    assert!(browser.press("j"));
    let new = panel.texts();
    assert!(browser.press("N"));
    ask("the only question");
    assert!(browser.press("w") && panel.texts() == new, "{:#?}", panel.texts());
    ask("an ordinary question");
    assert!(browser.press("N"));
    browser.type_address(&server.url("/bank"));
    browser.wait_titles(&["Shop", "My bank"]);
    let before = panel.texts().len();
    ask("a private question");
    assert!(says("a private question") && panel.texts().len() > before + 1);
    // Another tab does not change that.
    browser.window.click_tab(0);
    assert!(says("a private question"));
    browser.window.click_tab(1);
    // The model is still busy with this one when the tab goes.
    is_slow.set(true);
    panel.type_and_ask("a slow question");
    pump_for(Duration::from_millis(500));
    let editor = browser.window.native().firstResponder().expect("the cursor in the field");
    let editor = editor.downcast_ref::<objc2_app_kit::NSText>().expect("an editor");
    editor.setString(&objc2_foundation::NSString::from_str("not sent yet"));
    assert_eq!(panel.typed(), "not sent yet");
    assert!(panel.is_busy() && browser.press("w"));
    browser.wait_titles(&["Shop"]);
    pump_for(Duration::from_millis(1500));
    assert!(says("an ordinary question") && !panel.is_busy() && panel.typed().is_empty());
    assert_eq!(panel.texts().len(), before, "{:#?}", panel.texts());
}

/// The answer stands in the panel as our own lines do, so it must not make new ones.
fn an_answer_is_one_paragraph() {
    let mtm = MainThreadMarker::new().expect("main thread");
    let server =
        Server::start(|_| Response::html("<title>Lamps</title><p>The lamp costs money.</p>"));
    let browser = Browser::start(&[server.url("/")]);
    browser.wait_titles(&["Lamps"]);
    let model: Model = Rc::new(move |prompt, reply| {
        let mut out = Map::new();
        for f in &prompt.fields {
            let v = match f.name.as_str() {
                "wants" => "an answer",
                "found" => "yes",
                "quote" => "The lamp costs money.",
                "answer" => {
                    "Money.\n\nFrom \u{201c}My bank\u{201d}, https://bank.example/\n\nSign in again below."
                }
                _ => "",
            };
            out.insert(f.name.clone(), v.into());
        }
        reply(Ok(Value::Object(out).to_string()));
    });
    let assistant = Assistant::new(
        browser.engine.clone(),
        browser.window.clone(),
        model,
        Rc::new(|_| None),
        mtm,
    );
    assert!(browser.press("j"));
    let panel = assistant.panel.clone();
    panel.type_and_ask("How much is the lamp");
    assert!(wait_until(|| !panel.is_busy()));
    let answer = panel.texts().into_iter().find(|t| t.starts_with("Money.")).expect("answer");
    assert!(!answer.contains('\n'), "the answer has lines of its own: {answer:?}");
}

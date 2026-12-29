// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Connects the assistant: the panel, the page on screen, and the language model.

use std::cell::RefCell;
use std::rc::{Rc, Weak};
use std::time::Duration;

use objc2::MainThreadMarker;
use queen_agent::hands::Hands;
use queen_agent::run::{Later, Running, start};
use queen_agent::task::{Line, Model, NoAnswer, Task, User};
use queen_engine::{Engine, WebAddress};
use queen_engine_webkit::native::after;

use crate::window::{AssistantPanel, BrowserWindow};

/// The address of the user's search engine for some words.
pub type Search = Rc<dyn Fn(&str) -> Option<WebAddress>>;

pub struct Assistant {
    engine: Rc<dyn Engine>,
    window: Rc<BrowserWindow>,
    model: Model,
    search: Search,
    pub panel: Rc<AssistantPanel>,
    running: RefCell<Option<Running>>,
    me: Weak<Self>,
}

/// The model of macOS. It runs on this Mac.
pub fn mac_model(mtm: MainThreadMarker) -> Model {
    Rc::new(move |prompt, reply| match queen_mac_model::available() {
        Ok(()) => queen_mac_model::ask(prompt, reply, mtm),
        Err(why) => reply(Err(NoAnswer::Other(why.to_owned()))),
    })
}

impl Assistant {
    /// Puts the panel into the window.
    pub fn new(
        engine: Rc<dyn Engine>,
        window: Rc<BrowserWindow>,
        model: Model,
        search: Search,
        mtm: MainThreadMarker,
    ) -> Rc<Self> {
        Rc::new_cyclic(|me: &Weak<Self>| {
            let (ask, stop) = (me.clone(), me.clone());
            let on_ask = move |request| {
                if let Some(me) = ask.upgrade() {
                    me.start(request);
                }
            };
            let on_stop = move || {
                if let Some(me) = stop.upgrade() {
                    me.stop();
                }
            };
            let panel = AssistantPanel::new(on_ask, on_stop, mtm);
            window.set_assistant(&panel);
            Self {
                engine,
                window,
                model,
                search,
                panel,
                running: RefCell::default(),
                me: me.clone(),
            }
        })
    }

    /// Works on the page that is on screen.
    fn start(&self, request: String) {
        let Some(page) = self.window.active_page() else {
            return self.panel.tell(Line::Stopped("There is no page.".into()));
        };
        let (window, search) = (self.window.clone(), self.search.clone());
        let task = Task {
            request,
            hands: Hands::new(self.engine.clone(), page, Rc::new(move || window.pages_of(page))),
            model: self.model.clone(),
            user: self.panel.clone(),
            search: Box::new(move |words| search(words)),
        };
        // Each step of the task comes through here. It works only while the user can see it.
        let me = self.me.clone();
        let later: Later = Rc::new(move |time: Duration, step: Box<dyn FnOnce()>| {
            let me = me.clone();
            after(time, move || match me.upgrade() {
                Some(me) if me.panel.view.isHiddenOrHasHiddenAncestor() => me.stop(),
                Some(me) => {
                    // The user must see each step and each question.
                    me.window.leave_full_screen(|_| true);
                    step();
                }
                None => {}
            });
        });
        let running = start(later, task.run());
        *self.running.borrow_mut() = Some(running);
    }

    fn stop(&self) {
        let running = self.running.take();
        if running.is_some_and(|running| !running.is_done()) {
            self.panel.tell(Line::Stopped("You stopped this.".into()));
        }
    }
}

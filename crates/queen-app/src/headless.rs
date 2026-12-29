// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Reads pages without a window, for scripts and AI agents.
//!
//! It uses the same engine and the same protections as the window, always in a
//! temporary session. It opens no port: addresses come from the command line, and each
//! answer is one line of JSON on standard output.

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, VecDeque};
use std::io::Write;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::{Duration, Instant};

use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2_foundation::NSSize;
use queen_engine::{
    DialogAnswer, Engine, EngineError, Event, FrameId, PageId, SessionId, SessionKind, WebAddress,
};
use queen_engine_webkit::WebKitEngine;
use queen_engine_webkit::native::{ShellWindow, after};
use serde_json::{Value, json};

use crate::cli::Options;

const LIMIT: Duration = Duration::from_secs(30);
/// A page that sends the user on with a script does it a moment after it has loaded. The
/// engine knows of it before this script ends.
const SETTLE: &str =
    "for (const ms of [5, 0, 0]) await new Promise((done) => setTimeout(done, ms))";
const TEXT: &str = "return document.body?.innerText ?? ''";

struct Job {
    number: usize,
    address: WebAddress,
    start: Instant,
    /// The page was opened for this address and has shown nothing else.
    fresh: bool,
    /// The page wanted to go on, but could not. So it is the one to read.
    last: bool,
    step: Step,
}

#[derive(PartialEq)]
enum Step {
    /// The last site is still there.
    Clearing,
    Loading,
    Reading,
}

struct Headless {
    engine: Rc<WebKitEngine>,
    session: SessionId,
    script: String,
    pictures: Option<PathBuf>,
    size: NSSize,
    /// WebKit slows down pages that are in no window. Nobody can see or click this one.
    window: Retained<ShellWindow>,
    waiting: RefCell<VecDeque<(usize, WebAddress)>>,
    open: RefCell<HashMap<PageId, Job>>,
    failed: Cell<bool>,
}

/// Ends the program when all pages are done: 0 if every page worked, otherwise 1.
pub fn start(options: Options, mtm: MainThreadMarker) -> Result<(), String> {
    if let Some(folder) = &options.pictures {
        std::fs::create_dir_all(folder).map_err(|e| format!("{}: {e}", folder.display()))?;
    }
    let engine = options.engine(mtm)?;
    // Only the first run on a Mac waits here. Without this, no run would finish the list.
    engine.wait_for_trackers();
    let session = engine.open_session(SessionKind::Temporary).map_err(|e| e.to_string())?;
    let (width, height) = options.window_size.unwrap_or((1280.0, 800.0));
    let size = NSSize::new(width, height);
    let this = Rc::new(Headless {
        engine: engine.clone(),
        session,
        script: options.script.unwrap_or_else(|| TEXT.into()),
        pictures: options.pictures,
        size,
        window: invisible_window(size, mtm),
        waiting: RefCell::new((1..).zip(options.addresses).collect()),
        open: RefCell::default(),
        failed: Cell::new(false),
    });
    let handler = this.clone();
    engine.set_event_handler(Box::new(move |event| handler.on_event(event)));
    (0..options.at_once.unwrap_or(4)).for_each(|_| this.next(None));
    Ok(())
}

/// Holds pages that nobody can see or click.
pub(crate) fn invisible_window(size: NSSize, mtm: MainThreadMarker) -> Retained<ShellWindow> {
    let window = ShellWindow::new(size, |_| false, || {}, mtm);
    window.setAlphaValue(0.0);
    window.setIgnoresMouseEvents(true);
    window.orderFrontRegardless();
    window
}

impl Headless {
    /// Using a page again is much faster than opening one. It goes to `about:blank` first,
    /// and once that is there, nothing of the last site can disturb the next one.
    fn next(self: &Rc<Self>, old: Option<PageId>) {
        let next = self.waiting.borrow_mut().pop_front();
        let Some((number, address)) = next else {
            if let Some(old) = old {
                let _ = self.engine.close_page(old);
            }
            if self.open.borrow().is_empty() {
                std::process::exit(self.failed.get().into());
            }
            return;
        };
        let (page, first, step) = match old {
            Some(old) => (old, WebAddress::blank(), Step::Clearing),
            None => (self.new_page(), address.clone(), Step::Loading),
        };
        let (start, fresh) = (Instant::now(), old.is_none());
        let job = Job { number, address, start, fresh, last: false, step };
        self.open.borrow_mut().insert(page, job);
        if let Err(error) = self.engine.navigate(page, &first) {
            return self.done(page, Err(error.to_string()));
        }
        let this = self.clone();
        after(LIMIT, move || {
            if this.number(page) == Some(number) {
                this.done(page, Err("not ready after 30 seconds".into()));
            }
        });
    }

    fn new_page(&self) -> PageId {
        let page = self.engine.open_page(self.session).expect("the session is open");
        if let Ok(view) = self.engine.view(page) {
            view.setFrameSize(self.size);
            self.window.contentView().expect("a window has a view").addSubview(&view);
        }
        page
    }

    fn loaded(self: &Rc<Self>, page: PageId) {
        let blank = self.engine.page_state(page).ok().and_then(|state| state.address);
        let blank = blank.is_some_and(|address| address.is_blank());
        let next = {
            let mut open = self.open.borrow_mut();
            let Some(job) = open.get_mut(&page) else { return };
            match job.step {
                Step::Clearing if !blank => return,
                Step::Clearing => job.step = Step::Loading,
                Step::Loading | Step::Reading => job.step = Step::Reading,
            }
            (job.step == Step::Loading).then(|| job.address.clone())
        };
        match next.map(|address| self.engine.navigate(page, &address)) {
            None => self.settle(page),
            Some(Ok(())) => {}
            Some(Err(error)) => self.done(page, Err(error.to_string())),
        }
    }

    fn on_event(self: &Rc<Self>, event: Event) {
        let page = event.page();
        match event {
            Event::LoadFinished { .. } => self.loaded(page),
            Event::LoadFailed { requested: true, error, .. } => {
                self.done(page, Err(format!("{:?}: {}", error.kind, error.message)));
            }
            Event::LoadFailed { committed, .. } => {
                if let Some(job) = self.open.borrow_mut().get_mut(&page)
                    && job.step != Step::Clearing
                {
                    (job.step, job.last) = (Step::Reading, !committed);
                }
                self.read(page);
            }
            Event::PageCrashed { .. } => self.done(page, Err("the page stopped working".into())),
            // Nobody is there to answer.
            Event::DialogOpened { dialog, .. } => {
                let _ = self.engine.answer_dialog(dialog, DialogAnswer::Cancel);
            }
            Event::FileChooserOpened { chooser, .. } => {
                let _ = self.engine.answer_file_chooser(chooser, &[]);
            }
            Event::WindowOpened { opened, .. } => {
                let _ = self.engine.close_page(opened);
            }
            _ => {}
        }
    }

    /// The main document, unless the page goes on to another one. Then that one is read.
    fn document(&self, page: PageId) -> Option<FrameId> {
        let state = self.engine.page_state(page).ok()?;
        let open = self.open.borrow();
        let job = open.get(&page).filter(|job| job.step == Step::Reading)?;
        state.main_frame.filter(|_| job.last || !state.loading)
    }

    fn number(&self, page: PageId) -> Option<usize> {
        self.open.borrow().get(&page).map(|job| job.number)
    }

    fn settle(self: &Rc<Self>, page: PageId) {
        let Some(frame) = self.document(page) else { return };
        let this = self.clone();
        let reply = Box::new(move |_| this.read(page));
        self.engine.run_script(page, frame, SETTLE, LIMIT, reply);
    }

    fn read(self: &Rc<Self>, page: PageId) {
        let Some(frame) = self.document(page) else { return };
        let (this, number) = (self.clone(), self.number(page));
        let reply = Box::new(move |result: Result<_, EngineError>| match result {
            // A late answer of the last site must not count for the next one.
            _ if this.number(page) != number => {}
            // The page went on to another one, which will finish as well.
            _ if this.document(page).is_none() => {}
            Err(EngineError::StaleFrame) => {}
            Err(error) => this.done(page, Err(error.to_string())),
            Ok(json) => {
                let json: queen_engine::Untrusted<String> = json;
                this.picture(page, serde_json::from_str(json.raw()).unwrap_or_default());
            }
        });
        self.engine.run_script(page, frame, &self.script, LIMIT, reply);
    }

    fn picture(self: &Rc<Self>, page: PageId, value: Value) {
        let number = self.number(page);
        let (Some(folder), Some(number)) = (&self.pictures, number) else {
            return self.done(page, Ok(value));
        };
        let (this, file) = (self.clone(), folder.join(format!("{number}.png")));
        let reply = Box::new(move |image: Result<queen_engine::Image, _>| {
            let saved = image
                .map_err(|e: EngineError| e.to_string())
                .and_then(|image| std::fs::write(&file, image.png).map_err(|e| e.to_string()));
            if this.number(page) == Some(number) {
                this.done(page, saved.map(|()| value));
            }
        });
        self.engine.screenshot(page, None, LIMIT, reply);
    }

    /// Only the first answer for a page counts. If a used page could not load the address,
    /// a new page tries it once more.
    fn done(self: &Rc<Self>, page: PageId, result: Result<Value, String>) {
        let Some(job) = self.open.borrow_mut().remove(&page) else { return };
        if result.is_err() && !job.fresh && job.step != Step::Reading {
            let _ = self.engine.close_page(page);
            self.waiting.borrow_mut().push_front((job.number, job.address));
            return self.next(None);
        }
        let state = self.engine.page_state(page).ok();
        let mut line = json!({
            "address": job.address.as_str(),
            "final": state.as_ref().and_then(|s| Some(s.address.as_ref()?.as_str())),
            "title": state.as_ref().map(|s| s.title.raw()),
            "ms": job.start.elapsed().as_millis() as u64,
        });
        let reuse = result.is_ok();
        self.failed.set(self.failed.get() || !reuse);
        match result {
            Ok(value) => line["result"] = value,
            Err(error) => line["error"] = error.into(),
        }
        if writeln!(std::io::stdout(), "{line}").is_err() {
            // Nobody reads any more.
            std::process::exit(1);
        }
        if !reuse {
            let _ = self.engine.close_page(page);
        }
        self.next(reuse.then_some(page));
    }
}

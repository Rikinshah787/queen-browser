// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Tests of the engine interface against a local server, one or more for each
//! "must have" in section 9.3 of `docs/research/03-agent.md`.

use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::process::ExitCode;
use std::rc::Rc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

use objc2::rc::{Retained, autoreleasepool};
use objc2_app_kit::{NSApplication, NSApplicationActivationPolicy, NSModalResponseCancel};
use objc2_foundation::{MainThreadMarker, NSSize};
use queen_engine::*;
use queen_engine_webkit::WebKitEngine;
use queen_engine_webkit::native::ShellWindow;
use queen_testkit::{Request, Response, Server, pump_for, run_all, wait_for, wait_until};

mod downloads;
mod protection;
mod support;

use support::{BadCertificateServer, kill_page, send_everything_to, show_as};

const LIMIT: Duration = Duration::from_secs(5);

fn main() -> ExitCode {
    let mtm = MainThreadMarker::new().expect("main thread");
    // No Dock icon, and the tests never take the keyboard focus from the user.
    NSApplication::sharedApplication(mtm)
        .setActivationPolicy(NSApplicationActivationPolicy::Accessory);
    run_all(&[
        ("01_open_reload_back_forward", open_reload_back_forward),
        ("01_redirect_reports_final_address", redirect_reports_final_address),
        ("01_stop", stop),
        ("01_failed_load_keeps_old_address", failed_load_keeps_old_address),
        ("01_address_never_ahead_of_page", address_never_ahead_of_page),
        ("01_newer_load_does_not_rename_page", newer_load_does_not_rename_page),
        ("01_address_when_page_replaces_itself", address_when_page_replaces_itself),
        ("01_address_when_server_redirects", address_when_server_redirects),
        ("01_address_when_going_back_and_forward", address_when_going_back_and_forward),
        ("01_address_when_reloading", address_when_reloading),
        ("01_address_of_images_and_text", address_of_images_and_text),
        ("01_address_when_page_starts_another_load", address_when_page_starts_another_load),
        ("01_address_when_window_opens_during_load", address_when_window_opens_during_load),
        ("01_push_state_changes_address", push_state_changes_address),
        ("01_encrypted_means_everything_is", encrypted_means_everything_is),
        ("01_bad_certificate_is_refused", bad_certificate_is_refused),
        ("01_busy_page_is_not_confirmed", busy_page_is_not_confirmed),
        ("02_script_is_isolated", script_is_isolated),
        ("02_script_in_cross_site_frame", script_in_cross_site_frame),
        ("02_script_time_limit_and_errors", script_time_limit_and_errors),
        ("03_elements", elements),
        ("04_click_text_key_scroll", click_text_key_scroll),
        ("04_background_input_is_refused", background_input_is_refused),
        ("04_zoomed_page", zoomed_page),
        ("05_screenshot", screenshot),
        ("06_crash_is_reported", crash_is_reported),
        ("06_dialogs", dialogs),
        ("06_unanswered_dialog_is_cancelled", unanswered_dialog_is_cancelled),
        ("06_new_window", new_window),
        ("06_popup_without_click_is_blocked", popup_without_click_is_blocked),
        ("06_file_chooser", file_chooser),
        ("06_bad_file_path_is_an_error", bad_file_path_is_an_error),
        ("06_downloads_are_refused", downloads_are_refused),
        ("06_download_one_file_for_each_click", downloads::one_file_for_each_click),
        ("06_download_needs_the_user", downloads::only_after_the_user_did_something),
        ("06_download_not_with_the_users_load", downloads::a_page_cannot_use_the_users_load),
        ("06_download_other_ways", downloads::other_ways_to_offer_a_file),
        ("06_download_names", downloads::names_stay_in_the_folder),
        ("06_download_ends_without_its_page", downloads::a_download_ends_without_its_page),
        ("06_download_failed", downloads::a_failed_download_leaves_nothing),
        ("06_download_never_over_another_file", downloads::never_over_another_file),
        ("06_download_local_network", downloads::a_download_cannot_reach_the_local_network),
        ("07_policy_stops_form_before_sending", policy_stops_form_before_sending),
        ("07_only_web_addresses_load", only_web_addresses_load),
        ("07_public_site_cannot_reach_local_network", public_site_cannot_reach_local_network),
        ("07_scripts_cannot_reach_any_local_address", scripts_cannot_reach_any_local_address),
        ("07_user_can_reach_local_network", user_can_reach_local_network),
        ("07_page_cannot_use_the_users_load", page_cannot_use_the_users_load),
        ("07_allowed_navigations_arrive", allowed_navigations_arrive),
        ("07_only_this_mac_goes_around_the_proxy", only_this_mac_goes_around_the_proxy),
        ("07_calls_are_off", protection::calls_are_off),
        ("07_calls_where_the_user_wants_them", protection::calls_work_where_the_user_wants_them),
        ("07_trackers_are_blocked", protection::trackers_are_blocked),
        ("08_temporary_sessions_share_nothing", temporary_sessions_share_nothing),
        ("08_named_session_returns", named_session_returns),
        ("09_old_labels_fail", old_labels_fail),
        ("09_history_gives_new_id", history_gives_new_id),
        ("09_main_frame_is_the_page_on_screen", main_frame_is_the_page_on_screen),
        ("09_find_text", find_text),
        ("09_print_opens_the_panel", print_opens_the_panel),
        ("10_unknown_ids_are_errors", unknown_ids_are_errors),
        ("10_gaps_are_visible", gaps_are_visible),
        ("10_developer_tools_only_in_debug", developer_tools_only_in_debug),
        ("10_full_screen_is_off", full_screen_is_off),
    ])
}

/// An engine, a window with one page in it, and everything that happened.
struct Bench {
    engine: Rc<WebKitEngine>,
    window: Retained<ShellWindow>,
    events: Rc<RefCell<Vec<Event>>>,
    session: SessionId,
    page: PageId,
}

impl Bench {
    fn new() -> Self {
        let mtm = MainThreadMarker::new().expect("main thread");
        let engine = Rc::new(WebKitEngine::new(mtm));
        let events: Rc<RefCell<Vec<Event>>> = Rc::default();
        let log = events.clone();
        engine.set_event_handler(Box::new(move |event| log.borrow_mut().push(event)));
        let session = engine.open_session(SessionKind::Temporary).expect("session");
        let page = engine.open_page(session).expect("page");
        let window = ShellWindow::new(NSSize::new(800.0, 600.0), |_| false, || {}, mtm);
        let bench = Self { engine, window, events, session, page };
        let view = bench.engine.view(page).expect("view");
        let content = bench.window.contentView().expect("content view");
        view.setFrame(content.bounds());
        content.addSubview(&view);
        bench.window.orderFrontRegardless();
        bench
    }

    fn open(&self, address: &str) {
        self.open_in(self.page, address);
    }

    fn open_in(&self, page: PageId, address: &str) {
        self.start(page, address);
        self.wait_loaded(page);
    }

    fn start(&self, page: PageId, address: &str) {
        self.events.borrow_mut().clear();
        let address = WebAddress::parse(address).expect("address");
        self.engine.navigate(page, &address).expect("navigate");
    }

    #[track_caller]
    fn wait_loaded(&self, page: PageId) {
        self.wait_event("load", |e| matches!(e, Event::LoadFinished { page: p } if *p == page));
        assert!(wait_until(|| self.state(page).main_frame.is_some()), "main frame");
    }

    #[track_caller]
    fn wait_event(&self, what: &str, test: impl Fn(&Event) -> bool) -> Event {
        wait_for(what, || self.events.borrow().iter().find(|e| test(e)).cloned())
    }

    fn saw(&self, test: impl Fn(&Event) -> bool) -> bool {
        self.events.borrow().iter().any(test)
    }

    fn state(&self, page: PageId) -> PageState {
        self.engine.page_state(page).expect("state")
    }

    fn title_becomes(&self, title: &str) -> bool {
        wait_until(|| self.state(self.page).title.raw() == title)
    }

    fn address(&self) -> String {
        self.state(self.page).address.map(|a| a.as_str().to_owned()).unwrap_or_default()
    }

    fn main_frame(&self, page: PageId) -> FrameId {
        self.state(page).main_frame.expect("main frame")
    }

    fn script_in(&self, page: PageId, frame: FrameId, body: &str) -> Result<String> {
        self.ask(|reply| self.engine.run_script(page, frame, body, LIMIT, reply))
            .map(Untrusted::into_raw)
    }

    fn script(&self, body: &str) -> String {
        self.script_in(self.page, self.main_frame(self.page), body).expect(body)
    }

    fn ask<T: 'static>(&self, call: impl FnOnce(Reply<T>)) -> Result<T> {
        let slot: Rc<RefCell<Option<Result<T>>>> = Rc::default();
        let put = slot.clone();
        call(Box::new(move |result| *put.borrow_mut() = Some(result)));
        assert!(slot.borrow().is_none(), "a reply must not come during the call");
        wait_for("reply", || slot.borrow_mut().take())
    }

    #[track_caller]
    fn find(&self, selector: &str) -> ElementInfo {
        let frame = self.main_frame(self.page);
        let found = self
            .ask(|r| self.engine.find_elements(self.page, frame, selector, 1, r))
            .expect(selector);
        found.into_iter().next().expect(selector)
    }

    #[track_caller]
    fn click(&self, selector: &str) {
        let at = self.find(selector).rect.center();
        self.engine.send_input(self.page, InputEvent::Click(at)).expect("click");
    }
}

impl Drop for Bench {
    fn drop(&mut self) {
        self.window.close();
    }
}

/// A picture of one dot. All its bytes are also valid text.
const GIF: &str = "GIF89a\x01\0\x01\0\0\0\0,\0\0\0\0\x01\0\x01\0\0\x02\x02D\x01\0;";

fn site(request: &Request) -> Response {
    match request.path.split('?').next().unwrap_or_default() {
        "/a" => Response::html("<title>A</title><h1>page a</h1>"),
        "/b" => Response::html("<title>B</title><h1>page b</h1>"),
        "/slow" => Response::html("<title>slow</title>").after(Duration::from_secs(3)),
        // Its title is its own address, so a wrong pair is easy to see.
        "/named" | "/named-slow" => {
            let own = format!("http://{}{}", request.header("Host").unwrap_or("?"), request.path);
            let slow = request.path.starts_with("/named-slow");
            Response::html(format!(
                "<title>{own}</title><a target=_blank href=/b>open</a><script>
                   const next = new URLSearchParams(location.search).get('go');
                   if (next) location = next;
                 </script>"
            ))
            .with_header("Cache-Control", "no-store")
            .after(Duration::from_millis(if slow { 700 } else { 0 }))
        }
        "/to" => Response::redirect(request.path.split_once('?').map_or("/b", |(_, to)| to)),
        "/image" => Response::html(GIF).with_header("Content-Type", "image/gif"),
        "/text" => Response::html("plain").with_header("Content-Type", "text/plain"),
        "/redirect" => Response::redirect("/b"),
        "/redirect-file" => Response::redirect("file:///etc/hosts"),
        "/frames" => {
            let port = request.header("Host").and_then(|h| h.split(':').nth(1)).unwrap_or("0");
            Response::html(format!(
                "<title>frames</title><iframe src='http://localhost:{port}/b'></iframe>"
            ))
        }
        "/cookie" => {
            let cookie = request.header("Cookie").unwrap_or("none");
            Response::html(format!("<p>{cookie}</p>"))
                .with_header("Set-Cookie", "id=secret; Max-Age=9999")
        }
        "/file.zip" => Response::html("x").with_header("Content-Type", "application/zip"),
        "/attachment" => Response::html("x")
            .with_header("Content-Disposition", "attachment; filename=\"a.html\""),
        "/form" => Response::html(
            "<form method=post action=/send><input name=card value=4111><button>go</button></form>",
        ),
        "/send" => Response::html("<title>sent</title>"),
        _ => Response::not_found(),
    }
}

fn page(html: &'static str) -> Server {
    Server::start(move |r| if r.path == "/" { Response::html(html) } else { site(r) })
}

fn open_reload_back_forward() {
    let (server, b) = (Server::start(site), Bench::new());
    b.open(&server.url("/a"));
    assert_eq!(b.state(b.page).title.raw(), "A");
    assert_eq!(b.engine.back(b.page), Err(EngineError::NoHistory));
    b.open(&server.url("/b"));
    assert!(b.state(b.page).can_go_back);

    b.events.borrow_mut().clear();
    b.engine.back(b.page).expect("back");
    b.wait_loaded(b.page);
    assert_eq!(b.address(), server.url("/a"));

    b.events.borrow_mut().clear();
    b.engine.forward(b.page).expect("forward");
    b.wait_loaded(b.page);
    assert_eq!(b.address(), server.url("/b"));

    let before = server.requests("/b").len();
    b.events.borrow_mut().clear();
    b.engine.reload(b.page).expect("reload");
    b.wait_loaded(b.page);
    assert_eq!(server.requests("/b").len(), before + 1);
}

fn redirect_reports_final_address() {
    let (server, b) = (Server::start(site), Bench::new());
    b.open(&server.url("/redirect"));
    assert_eq!(b.address(), server.url("/b"));
    let target = server.url("/b");
    assert!(b.saw(|e| matches!(e, Event::Redirected { to, .. } if *to.raw() == target)));
}

fn stop() {
    let (server, b) = (Server::start(site), Bench::new());
    b.open(&server.url("/a"));
    b.start(b.page, &server.url("/slow"));
    b.wait_event("start", |e| matches!(e, Event::LoadStarted { .. }));
    let start = Instant::now();
    b.engine.stop(b.page).expect("stop");
    let event = b.wait_event("cancel", |e| matches!(e, Event::LoadFailed { .. }));
    assert!(start.elapsed() < Duration::from_secs(2), "stopping must not wait for the server");
    let Event::LoadFailed { committed, error, .. } = event else { unreachable!() };
    assert_eq!((committed, error.kind), (false, LoadErrorKind::Cancelled));
    assert_eq!(b.address(), server.url("/a"));
}

fn failed_load_keeps_old_address() {
    let (server, b) = (Server::start(site), Bench::new());
    b.open(&server.url("/a"));
    // Nothing on this Mac listens on port 1111.
    b.start(b.page, "http://127.0.0.1:1111/");
    let event = b.wait_event("failure", |e| matches!(e, Event::LoadFailed { .. }));
    let Event::LoadFailed { error, .. } = event else { unreachable!() };
    assert_eq!(error.kind, LoadErrorKind::CannotConnect, "{error:?}");
    assert_eq!(b.address(), server.url("/a"));
}

/// While a page of another site loads, the old page is still on screen, so its
/// address must stay too. Otherwise a page could show itself under a false name.
fn address_never_ahead_of_page() {
    let (server, b) = (Server::start(site), Bench::new());
    b.open(&server.url("/a"));
    let slow = server.other_site_url("/slow");
    let watch = Watch::start(&b);
    b.start(b.page, &slow);
    let mut before_commit = Vec::new();
    wait_for("commit", || {
        let committed = b.saw(|e| matches!(e, Event::Committed { .. }));
        if !committed {
            before_commit.push(b.address());
        }
        committed.then_some(())
    });
    assert!(before_commit.len() > 10);
    assert!(before_commit.iter().all(|a| *a == server.url("/a")), "{before_commit:?}");

    // From the commit on, the address is that of the new page, or unknown for a moment.
    b.settles_at(&slow);
    watch.check(&[&server.url("/a"), &slow]);
}

/// A page can appear just after the user has asked for another one. It must get
/// its own address, not that of the next page. The moment matters, so this tries
/// many. The next page takes three seconds, so its address is wrong before that.
fn newer_load_does_not_rename_page() {
    let (server, b) = (Server::start(site), Bench::new());
    let next = server.other_site_url("/slow");
    let wrong: Rc<RefCell<Vec<u64>>> = Rc::default();
    let (delay, commits) = (Rc::new(Cell::new(0)), Rc::new(Cell::new(0)));
    let (weak, log, now) = (Rc::downgrade(&b.engine), wrong.clone(), delay.clone());
    let (page, bad, count) = (b.page, next.clone(), commits.clone());
    b.engine.set_event_handler(Box::new(move |event| {
        count.set(count.get() + usize::from(matches!(event, Event::Committed { .. })));
        let state = weak.upgrade().and_then(|engine| engine.page_state(page).ok());
        if state.and_then(|s| s.address).is_some_and(|a| a.as_str() == bad) {
            log.borrow_mut().push(now.get());
        }
    }));
    let next = WebAddress::parse(&next).expect("address");
    // The bad moment is about a millisecond long and comes early, so the short
    // delays get many more tries. With fewer, the old bug sometimes got through.
    for millis in (0..60).chain((0..15).cycle().take(120)) {
        delay.set(millis);
        let first = WebAddress::parse(&server.url(&format!("/a?{millis}"))).expect("address");
        b.engine.navigate(b.page, &first).expect("navigate");
        pump_for(Duration::from_millis(millis));
        b.engine.navigate(b.page, &next).expect("navigate");
        pump_for(Duration::from_millis(60));
        b.engine.stop(b.page).expect("stop");
        pump_for(Duration::from_millis(5));
    }
    assert_eq!(*wrong.borrow(), Vec::<u64>::new(), "the address was wrong after these delays");
    // Pages did load meanwhile, and this test does notice the other address.
    assert!(commits.get() > 30, "only {} pages came on screen", commits.get());
    b.engine.navigate(b.page, &next).expect("navigate");
    assert!(wait_until(|| !wrong.borrow().is_empty()));
}

/// What the engine said about the page at the moment of each event.
struct Watch(Seen);

/// The kind of event, the address and the title.
type Seen = Rc<RefCell<Vec<(&'static str, String, String)>>>;

impl Watch {
    fn start(b: &Bench) -> Self {
        let seen = Seen::default();
        let (weak, log, events, page) =
            (Rc::downgrade(&b.engine), seen.clone(), b.events.clone(), b.page);
        events.borrow_mut().clear();
        b.engine.set_event_handler(Box::new(move |event| {
            let state = weak.upgrade().and_then(|engine| engine.page_state(page).ok());
            if let Some(state) = state.filter(|_| event.page() == page) {
                let address = state.address.map(|a| a.as_str().to_owned()).unwrap_or_default();
                let what = match event {
                    Event::Committed { .. } => "commit",
                    Event::LoadFinished { .. } => "finish",
                    _ => "",
                };
                log.borrow_mut().push((what, address, state.title.raw().to_owned()));
            }
            events.borrow_mut().push(event);
        }));
        Self(seen)
    }

    /// `pages` are the pages that came on screen, in order. The first was there
    /// already. At every event the address must be that of the page on screen, or
    /// empty. If the page has a title, both must belong together.
    #[track_caller]
    fn check(&self, pages: &[&str]) {
        let seen = self.0.borrow();
        let mut on_screen = 0;
        for (what, address, title) in seen.iter() {
            on_screen += usize::from(*what == "commit");
            let page = pages.get(on_screen).expect("more pages than expected");
            assert!(address.is_empty() || address == page, "{address} on {page}: {seen:#?}");
            assert!(*what != "finish" || address == page, "finished without address: {seen:#?}");
            let named = title.starts_with("http") && !address.is_empty();
            assert!(!named || title == address, "{title} at {address}: {seen:#?}");
        }
        assert_eq!(on_screen + 1, pages.len(), "pages on screen: {seen:#?}");
        let last = seen.last().map(|(_, address, _)| address.as_str());
        assert_eq!(last, pages.last().copied(), "the last address: {seen:#?}");
    }
}

impl Bench {
    /// Waits for the address, and then a little longer for a late change.
    #[track_caller]
    fn settles_at(&self, address: &str) {
        assert!(wait_until(|| self.address() == address), "{} not {address}", self.address());
        pump_for(Duration::from_millis(150));
    }
}

fn address_when_page_replaces_itself() {
    let (server, b) = (Server::start(site), Bench::new());
    for next in [server.other_site_url("/named"), server.other_site_url("/named-slow")] {
        let first = server.url("/named");
        b.open(&first);
        let watch = Watch::start(&b);
        b.script(&format!("location.replace('{next}')"));
        b.settles_at(&next);
        watch.check(&[&first, &next]);
    }
}

fn address_when_server_redirects() {
    let (server, b) = (Server::start(site), Bench::new());
    let (first, last) = (server.url("/named"), server.other_site_url("/named-slow"));
    b.open(&first);
    let watch = Watch::start(&b);
    // Two redirects: to the other site and back, and then to the other site.
    let middle = server.url(&format!("/to?{last}"));
    b.start(b.page, &server.other_site_url(&format!("/to?{middle}")));
    b.settles_at(&last);
    watch.check(&[&first, &last]);
    assert!(b.saw(|e| matches!(e, Event::Redirected { .. })));
}

fn address_when_going_back_and_forward() {
    let (server, b) = (Server::start(site), Bench::new());
    let (one, two) = (server.url("/named-slow"), server.other_site_url("/named-slow"));
    b.open(&one);
    b.open(&two);
    let watch = Watch::start(&b);
    b.engine.back(b.page).expect("back");
    b.settles_at(&one);
    b.engine.forward(b.page).expect("forward");
    b.settles_at(&two);
    watch.check(&[&two, &one, &two]);
}

fn address_when_reloading() {
    let (server, b) = (Server::start(site), Bench::new());
    let first = server.url("/named-slow");
    b.open(&first);
    let watch = Watch::start(&b);
    b.engine.reload(b.page).expect("reload");
    b.wait_event("commit", |e| matches!(e, Event::Committed { .. }));
    b.settles_at(&first);
    watch.check(&[&first, &first]);
}

/// These documents are made by WebKit itself and have no scripts of their own.
fn address_of_images_and_text() {
    let (server, b) = (Server::start(site), Bench::new());
    let first = server.url("/named");
    b.open(&first);
    let (image, text) = (server.other_site_url("/image"), server.url("/text"));
    let watch = Watch::start(&b);
    b.start(b.page, &image);
    b.settles_at(&image);
    b.start(b.page, &text);
    b.settles_at(&text);
    watch.check(&[&first, &image, &text]);
}

/// The page starts a slow load of another site at once, or while the user already
/// waits for a third one. Stopping that load must not change anything either.
fn address_when_page_starts_another_load() {
    let (server, b) = (Server::start(site), Bench::new());
    let first = server.url("/named");
    b.open(&first);
    let slow = server.other_site_url("/slow");
    let jumps = server.url(&format!("/named?go={slow}"));
    let watch = Watch::start(&b);
    b.start(b.page, &jumps);
    wait_for("the slow request", || server.requests("/slow").pop());
    pump_for(Duration::from_millis(300));
    assert_eq!(b.address(), jumps);
    b.start(b.page, &server.other_site_url("/slow?user"));
    pump_for(Duration::from_millis(100));
    b.script(&format!("location = '{slow}?page'"));
    pump_for(Duration::from_millis(300));
    assert_eq!(b.address(), jumps);
    b.engine.stop(b.page).expect("stop");
    b.settles_at(&jumps);
    watch.check(&[&first, &jumps]);
}

fn address_when_window_opens_during_load() {
    let (server, b) = (Server::start(site), Bench::new());
    let first = server.url("/named");
    b.open(&first);
    let at = b.find("a").rect.center();
    let watch = Watch::start(&b);
    b.start(b.page, &server.other_site_url("/slow"));
    pump_for(Duration::from_millis(200));
    b.engine.send_input(b.page, InputEvent::Click(at)).expect("click");
    b.wait_event("window", |e| matches!(e, Event::WindowOpened { .. }));
    pump_for(Duration::from_millis(200));
    watch.check(&[&first]);
}

fn push_state_changes_address() {
    let (server, b) = (Server::start(site), Bench::new());
    b.open(&server.url("/a"));
    b.script("history.pushState(null, '', '/pushed')");
    assert!(wait_until(|| b.address() == server.url("/pushed")), "{}", b.address());
}

/// WebKit refuses the parts of an encrypted page that are not encrypted, or asks for them
/// with encryption. If that ever changes, `PageState::encrypted` must become false.
fn encrypted_means_everything_is() {
    let (server, b) = (Server::start(site), Bench::new());
    let view = b.engine.view(b.page).expect("view");
    send_everything_to(&server, &b.engine);
    let named = server.url("/image").replace("127.0.0.1", "images.example");
    let number = server.url("/image").replace("127.0.0.1", "8.8.8.8");
    let parts = format!(
        "<img src='{named}'><img src='{number}'><iframe src='{named}'></iframe>
         <script src='{number}'></script><link rel=stylesheet href='{number}'>
         <video src='{named}'></video>"
    );
    show_as(&view, "https://shop.example/", &parts);
    assert!(wait_until(|| b.state(b.page).encrypted));
    b.wait_event("load", |e| matches!(e, Event::LoadFinished { .. }));
    assert_eq!(b.address(), "https://shop.example/");
    assert!(b.state(b.page).encrypted && server.requests("/image").is_empty());
    // The same parts do load in a page without encryption, which is never called encrypted.
    b.events.borrow_mut().clear();
    show_as(&view, "http://shop.example/", &parts);
    assert!(wait_until(|| server.requests("/image").len() >= 4));
    b.wait_event("load", |e| matches!(e, Event::LoadFinished { .. }));
    assert!(!b.state(b.page).encrypted);
}

fn bad_certificate_is_refused() {
    let (server, b) = (BadCertificateServer::start(), Bench::new());
    assert!(wait_until(|| server.answers()), "the test server does not work");
    b.start(b.page, &format!("https://localhost:{}/", server.port));
    let failed = b.wait_event("error", |e| matches!(e, Event::LoadFailed { .. }));
    let Event::LoadFailed { error, committed: false, .. } = failed else { panic!("{failed:?}") };
    assert_eq!(error.kind, LoadErrorKind::Insecure, "{error:?}");
    assert!(!b.saw(|e| matches!(e, Event::Committed { .. })));
    assert!(b.state(b.page).address.is_none() && !b.state(b.page).encrypted);
}

/// Such a page cannot tell its address. That must be visible, and end by itself.
fn busy_page_is_not_confirmed() {
    let server = page(
        "<title>busy</title><h1>Busy</h1><script>
           const end = Date.now() + 6500; while (Date.now() < end) {}</script>",
    );
    let b = Bench::new();
    b.open(&server.url("/a"));
    assert!(!b.state(b.page).unconfirmed);
    b.start(b.page, &server.url("/"));
    b.wait_event("commit", |e| matches!(e, Event::Committed { .. }));
    assert_eq!(b.address(), "");
    assert!(wait_until(|| b.state(b.page).unconfirmed));
    assert_eq!(b.address(), "", "nobody has confirmed an address");
    // The answer counts although it comes late.
    assert!(wait_until(|| b.address() == server.url("/")), "the late answer was lost");
    assert!(!b.state(b.page).unconfirmed && b.title_becomes("busy"));
    assert!(wait_until(|| b.state(b.page).main_frame.is_some()));
}

fn script_is_isolated() {
    let server = page(
        "<script>
           window.secret = 'page';
           document.title = [typeof __queen, typeof webkit].join();
           JSON.stringify = () => 'hacked';
           Document.prototype.querySelectorAll = () => { throw 1 };
         </script><img id=__queen name=__queen><p>hi</p>",
    );
    let b = Bench::new();
    b.open(&server.url("/"));
    // The page saw neither our object nor a way to send us messages.
    assert_eq!(b.state(b.page).title.raw(), "undefined,undefined");
    // We do not see the page's variables, and its changes do not affect us.
    assert_eq!(b.script("return typeof window.secret"), "\"undefined\"");
    assert_eq!(b.script("return {a: [1, 'x']}"), "{\"a\":[1,\"x\"]}");
    assert_eq!(b.find("p").text.raw(), "hi");
}

fn script_in_cross_site_frame() {
    let (server, b) = (Server::start(site), Bench::new());
    b.open(&server.url("/frames"));
    assert!(wait_until(|| b.engine.frames(b.page).expect("frames").len() == 2));
    let frames = b.engine.frames(b.page).expect("frames");
    assert_eq!(frames[0], b.main_frame(b.page));
    let title = b.script_in(b.page, frames[1], "return [document.title, location.hostname]");
    assert_eq!(title.expect("script"), "[\"B\",\"localhost\"]");
    let origin = server.other_site_url("");
    assert!(b.saw(|e| matches!(e, Event::FrameAdded { frame, origin: o, main: false, .. }
        if *frame == frames[1] && *o.raw() == origin)));
}

fn script_time_limit_and_errors() {
    let (server, b) = (Server::start(site), Bench::new());
    b.open(&server.url("/a"));
    let frame = b.main_frame(b.page);
    let short = Duration::from_millis(200);
    let endless = "await new Promise(() => {})";
    let slow = b.ask(|r| b.engine.run_script(b.page, frame, endless, short, r));
    assert_eq!(slow, Err(EngineError::TimedOut));
    let error = b.script_in(b.page, frame, "throw new Error('oops')");
    assert!(matches!(&error, Err(EngineError::Script(text)) if text.contains("oops")), "{error:?}");
}

fn elements() {
    let server = page(
        "<style>body{margin:0} div{position:absolute;width:100px;height:50px}</style>
         <div id=a style='left:10px;top:20px'>first</div>
         <div id=hidden style='visibility:hidden'>x</div>
         <div id=far style='top:5000px'>y</div>
         <div id=under style='left:300px;top:20px'>u</div>
         <div id=over style='left:300px;top:20px' aria-label=cover></div>",
    );
    let b = Bench::new();
    b.open(&server.url("/"));
    let a = b.find("#a");
    assert_eq!(a.rect, Rect { x: 10.0, y: 20.0, width: 100.0, height: 50.0 });
    assert_eq!((a.tag.raw().as_str(), a.text.raw().as_str(), a.visible), ("div", "first", true));
    assert!(!b.find("#hidden").visible);
    assert!(!b.find("#far").visible);

    let at = |x, y| b.ask(|r| b.engine.element_at(b.page, Point { x, y }, r)).expect("point");
    assert_eq!(at(20.0, 30.0).map(|e| e.element), Some(a.element));
    assert_eq!(at(320.0, 30.0).map(|e| e.text.into_raw()), Some("cover".into()));
    assert!(at(-5.0, 5.0).is_none());

    let bad = b.ask(|r| b.engine.find_elements(b.page, a.element.frame, "[[", 5, r));
    assert!(matches!(bad, Err(EngineError::InvalidArgument(_))));
}

fn click_text_key_scroll() {
    let server = page(
        "<body style='margin:0;height:5000px'><input id=i><button id=go>go</button><script>
           const log = (e) => { document.title += ' ' + e.type + (e.key || '') + e.isTrusted; };
           go.onclick = log; i.onkeydown = (e) => { if (e.key == 'Enter') log(e) };
         </script>",
    );
    let b = Bench::new();
    b.open(&server.url("/"));
    let title_has = |text: &str| wait_until(|| b.state(b.page).title.raw().contains(text));
    let value = "return document.querySelector('#i').value";
    b.click("#go");
    assert!(title_has("clicktrue"));

    b.click("#i");
    assert!(wait_until(|| b.script("return document.activeElement.id") == "\"i\""));
    let send = |input| b.engine.send_input(b.page, input).expect("input");
    send(InputEvent::Text("héllo".into()));
    assert!(wait_until(|| b.script(value) == "\"héllo\""));
    send(InputEvent::Key(Key::Backspace));
    assert!(wait_until(|| b.script(value) == "\"héll\""));
    send(InputEvent::Key(Key::Enter));
    assert!(title_has("keydownEntertrue"));

    send(InputEvent::Scroll { at: Point { x: 300.0, y: 300.0 }, dy: 200.0 });
    assert!(wait_until(|| b.script("return scrollY > 100") == "true"));
    let outside = b.engine.send_input(b.page, InputEvent::Click(Point { x: 9999.0, y: 1.0 }));
    assert!(matches!(outside, Err(EngineError::InvalidArgument(_))));
}

fn background_input_is_refused() {
    let (server, b) = (Server::start(site), Bench::new());
    let hidden = b.engine.open_page(b.session).expect("page");
    b.open_in(hidden, &server.url("/a"));
    assert!(!b.engine.capabilities().background_input);
    let result = b.engine.send_input(hidden, InputEvent::Text("x".into()));
    assert_eq!(result, Err(EngineError::Unsupported(Feature::BackgroundInput)));
}

fn screenshot() {
    let server = page("<body style='margin:0;background:rgb(255,0,0)'>");
    let b = Bench::new();
    b.open(&server.url("/"));
    let whole = b.ask(|r| b.engine.screenshot(b.page, None, LIMIT, r)).expect("screenshot");
    assert_eq!(&whole.png[1..4], b"PNG");
    let area = Rect { x: 0.0, y: 0.0, width: 80.0, height: 60.0 };
    let part = b.ask(|r| b.engine.screenshot(b.page, Some(area), LIMIT, r)).expect("screenshot");
    assert_eq!(whole.width / part.width, 10);
    assert_eq!(part.width / 80, part.height / 60);
}

/// All positions stay in CSS pixels, also if the page is larger on screen.
fn zoomed_page() {
    let server = page(
        "<body style='margin:0;height:5000px;background:red' onclick='document.title = event.target.id'>
         <button id=go style='position:absolute;left:300px;top:200px;width:100px;height:40px'>go
         </button>",
    );
    let b = Bench::new();
    b.open(&server.url("/"));
    for bad in [0.0, 0.1, 6.0, f64::NAN, f64::INFINITY] {
        assert!(matches!(b.engine.set_zoom(b.page, bad), Err(EngineError::InvalidArgument(_))));
    }
    b.engine.set_zoom(b.page, 1.5).expect("zoom");
    assert!(
        wait_until(|| b.script("return innerWidth") == "533"),
        "{}",
        b.script("return innerWidth")
    );
    let rect = b.find("#go").rect;
    assert_eq!(rect, Rect { x: 300.0, y: 200.0, width: 100.0, height: 40.0 });
    let at = Point { x: 305.0, y: 205.0 };
    let found = b.ask(|r| b.engine.element_at(b.page, at, r)).expect("point");
    assert_eq!(found.map(|e| e.element), Some(b.find("#go").element));
    // Without the zoom, this point would be to the left of the button.
    b.engine.send_input(b.page, InputEvent::Click(at)).expect("click");
    assert!(b.title_becomes("go"), "{:?}", b.state(b.page).title);
    // This one would be in the view without the zoom.
    let outside = b.engine.send_input(b.page, InputEvent::Click(Point { x: 600.0, y: 1.0 }));
    assert!(matches!(outside, Err(EngineError::InvalidArgument(_))));

    let area = Rect { x: 0.0, y: 0.0, width: 53.3, height: 40.0 };
    let whole = b.ask(|r| b.engine.screenshot(b.page, None, LIMIT, r)).expect("screenshot");
    let part = b.ask(|r| b.engine.screenshot(b.page, Some(area), LIMIT, r)).expect("screenshot");
    assert_eq!(whole.width / part.width, 10);

    let at = Point { x: 100.0, y: 300.0 };
    b.engine.send_input(b.page, InputEvent::Scroll { at, dy: 200.0 }).expect("scroll");
    let scrolled = || b.script("return Math.round(scrollY)");
    assert!(wait_until(|| scrolled() == "200"), "{}", scrolled());
    // It stays for the next page.
    b.open(&server.url("/a"));
    assert_eq!(b.script("return innerWidth"), "533");
}

fn find_text() {
    let server = page(
        "<p id=a>One apple.</p><p style='margin-top:3000px' id=b>Two Apples.</p><script>
           document.onselectionchange = () =>
             document.title = getSelection().anchorNode?.parentNode.id + ':' + getSelection();
         </script>",
    );
    let b = Bench::new();
    b.open(&server.url("/"));
    let find = |text: &str, forward| b.ask(|r| b.engine.find_text(b.page, text, forward, r));
    for (forward, title) in [
        (true, "a:apple"),
        (true, "b:Apple"),
        (true, "a:apple"),
        (false, "b:Apple"),
        (false, "a:apple"),
    ] {
        assert_eq!(find("APPLE", forward), Ok(true));
        assert!(b.title_becomes(title), "{:?} is not {title}", b.state(b.page).title);
        let scrolled = if title.starts_with('b') { "true" } else { "false" };
        assert!(wait_until(|| b.script("return scrollY > 1000") == scrolled));
    }
    assert_eq!(find("pear", true), Ok(false));
}

fn print_opens_the_panel() {
    let (server, b) = (Server::start(site), Bench::new());
    b.open(&server.url("/a"));
    assert!(b.window.attachedSheet().is_none());
    b.engine.print(b.page).expect("print");
    let sheet = wait_for("the panel", || b.window.attachedSheet());
    // A second one does not wait behind it.
    b.engine.print(b.page).expect("print");
    // Nothing goes to a printer.
    b.window.endSheet_returnCode(&sheet, NSModalResponseCancel);
    pump_for(Duration::from_millis(500));
    assert!(b.window.attachedSheet().is_none());

    let hidden = b.engine.open_page(b.session).expect("page");
    assert!(matches!(b.engine.print(hidden), Err(EngineError::Engine(_))));
}

/// Everything that waits for the page gets an answer that says what happened.
fn crash_is_reported() {
    let (server, b) = (Server::start(site), Bench::new());
    b.open(&server.url("/a"));
    let frame = b.main_frame(b.page);
    let long = Duration::from_secs(30);
    let script = Rc::new(RefCell::new(None));
    let put = script.clone();
    let forever = "await new Promise(() => {})";
    let reply = Box::new(move |result| *put.borrow_mut() = Some(result));
    b.engine.run_script(b.page, frame, forever, long, reply);
    // This one is answered, so the first is waiting in the page now.
    assert_eq!(b.script("return 1"), "1");
    assert!(script.borrow().is_none());

    b.events.borrow_mut().clear();
    kill_page(&b.engine.view(b.page).expect("view"));
    b.wait_event("crash", |e| matches!(e, Event::PageCrashed { .. }));
    let result = wait_for("reply", || script.borrow_mut().take());
    assert_eq!(result.map(Untrusted::into_raw), Err(EngineError::PageCrashed));
    assert_eq!(b.engine.frames(b.page), Ok(vec![]));
    assert_eq!(b.script_in(b.page, frame, "return 1"), Err(EngineError::StaleFrame));

    // It can be used again.
    b.events.borrow_mut().clear();
    b.engine.reload(b.page).expect("reload");
    b.wait_loaded(b.page);
    assert_eq!((b.script("return 1").as_str(), b.address()), ("1", server.url("/a")));
}

fn next_dialog(b: &Bench) -> (DialogId, String) {
    let event = b.wait_event("dialog", |e| matches!(e, Event::DialogOpened { .. }));
    b.events.borrow_mut().clear();
    let Event::DialogOpened { dialog, message, .. } = event else { unreachable!() };
    (dialog, message.into_raw())
}

fn dialogs() {
    let server = page(
        "<button onclick=\"alert('one'); document.title =
           [confirm('two'), confirm('three'), prompt('four', 'x')].join()\">go</button>",
    );
    let b = Bench::new();
    b.open(&server.url("/"));
    b.click("button");
    for (text, answer) in [
        ("one", DialogAnswer::Accept),
        ("two", DialogAnswer::Accept),
        ("three", DialogAnswer::Cancel),
        ("four", DialogAnswer::AcceptText("typed".into())),
    ] {
        let (dialog, message) = next_dialog(&b);
        assert_eq!(message, text);
        b.engine.answer_dialog(dialog, answer).expect("answer");
        let again = b.engine.answer_dialog(dialog, DialogAnswer::Accept);
        assert_eq!(again, Err(EngineError::AlreadyAnswered));
    }
    assert!(b.title_becomes("true,false,typed"));
}

/// WebKit ends the program if a dialog is never answered.
fn unanswered_dialog_is_cancelled() {
    let server = page("<button onclick=\"confirm('x')\">go</button>");
    let b = Bench::new();
    b.open(&server.url("/"));
    b.click("button");
    let (dialog, _) = next_dialog(&b);
    b.engine.close_page(b.page).expect("close");
    let late = b.engine.answer_dialog(dialog, DialogAnswer::Accept);
    assert_eq!(late, Err(EngineError::AlreadyAnswered));
    pump_for(Duration::from_millis(200));
}

/// The new page is a full page of the same session, with its own identity, its own
/// isolated script and its own events.
fn new_window() {
    let server = page("<a href=/cookie target=_blank>open</a>");
    let b = Bench::new();
    b.open(&server.url("/cookie"));
    b.open(&server.url("/"));
    b.click("a");
    let event = b.wait_event("new window", |e| matches!(e, Event::WindowOpened { .. }));
    let Event::WindowOpened { page, opened, address } = event else { unreachable!() };
    assert_eq!((page, address.raw()), (b.page, &server.url("/cookie")));
    b.wait_loaded(opened);
    let state = b.state(opened);
    assert_eq!(state.session, b.session);
    assert_eq!(state.address.map(|a| a.as_str().to_owned()), Some(server.url("/cookie")));
    assert_eq!(cookies_sent(&server), [None, Some("id=secret".into())]);
    let own = b.script_in(opened, b.main_frame(opened), "return location.pathname");
    assert_eq!(own.expect("script"), "\"/cookie\"");
    // Neither page got the other one's messages.
    assert_eq!(b.engine.frames(b.page).expect("frames"), [b.main_frame(b.page)]);
    assert_eq!(b.address(), server.url("/"));
    assert!(b.engine.close_session(b.session) == Err(EngineError::SessionInUse));
    b.engine.close_page(opened).expect("close");
    assert_eq!(b.script("return 1"), "1");
}

fn popup_without_click_is_blocked() {
    let server = page(
        "<a href=/b target=_blank id=a>x</a><script>window.open('/b'); a.click();
         document.title = 'done'</script>",
    );
    let b = Bench::new();
    b.open(&server.url("/"));
    pump_for(Duration::from_millis(500));
    assert_eq!(b.state(b.page).title.raw(), "done");
    assert!(!b.saw(|e| matches!(e, Event::WindowOpened { .. })));
    assert!(server.requests("/b").is_empty());
}

fn file_chooser() {
    let server = page(
        "<input type=file multiple onchange=\"document.title =
           Array.from(this.files, (f) => f.name + f.size).join()\">",
    );
    let b = Bench::new();
    b.open(&server.url("/"));
    b.click("input");
    let event = b.wait_event("chooser", |e| matches!(e, Event::FileChooserOpened { .. }));
    let Event::FileChooserOpened { chooser, multiple, .. } = event else { unreachable!() };
    assert!(multiple);
    let name = format!("queen-{}.txt", std::process::id());
    let file = std::env::temp_dir().join(&name);
    std::fs::write(&file, "12345").expect("temporary file");
    b.engine.answer_file_chooser(chooser, std::slice::from_ref(&file)).expect("answer");
    let chosen = b.title_becomes(&format!("{name}5"));
    std::fs::remove_file(&file).expect("remove temporary file");
    assert!(chosen);
}

fn bad_file_path_is_an_error() {
    let server = page(
        "<input type=file onchange=\"document.title = this.files.length + this.files[0].name\"
           oncancel=\"document.title = 'cancelled'\">",
    );
    let b = Bench::new();
    b.open(&server.url("/"));
    b.click("input");
    let event = b.wait_event("chooser", |e| matches!(e, Event::FileChooserOpened { .. }));
    let Event::FileChooserOpened { chooser, .. } = event else { unreachable!() };
    let good = std::env::temp_dir().join(format!("queen-bad-{}.txt", std::process::id()));
    std::fs::write(&good, "1").expect("temporary file");
    for bad in [vec!["a.txt".into()], vec![good.clone(), "../a.txt".into()]] {
        let result = b.engine.answer_file_chooser(chooser, &bad);
        assert!(matches!(result, Err(EngineError::InvalidArgument(_))), "{result:?}");
    }
    // The page still waits, so the caller can do it right.
    b.engine.answer_file_chooser(chooser, std::slice::from_ref(&good)).expect("answer");
    let name = good.file_name().expect("name").to_string_lossy().into_owned();
    let chosen = b.title_becomes(&format!("1{name}"));
    std::fs::remove_file(&good).expect("remove temporary file");
    assert!(chosen, "{}", b.state(b.page).title.raw());
}

fn downloads_are_refused() {
    let server = page("<a href=/a download=x.html>save</a>");
    let b = Bench::new();
    b.open(&server.url("/"));
    for path in ["/file.zip", "/attachment"] {
        b.start(b.page, &server.url(path));
        b.wait_event(path, |e| matches!(e, Event::DownloadBlocked { .. }));
        assert_eq!(b.address(), server.url("/"));
    }
    b.events.borrow_mut().clear();
    b.click("a");
    b.wait_event("download link", |e| matches!(e, Event::DownloadBlocked { .. }));
    assert!(server.requests("/a").is_empty());

    assert!(!b.engine.capabilities().downloads);
    let address = WebAddress::parse(&server.url("/a")).expect("address");
    let result = b.ask(|r| b.engine.download(b.page, &address, PathBuf::from("/x"), r));
    assert_eq!(result, Err(EngineError::Unsupported(Feature::Downloads)));
}

fn policy_stops_form_before_sending() {
    let (server, b) = (Server::start(site), Bench::new());
    let asked: Rc<RefCell<Vec<NavigationRequest>>> = Rc::default();
    let log = asked.clone();
    b.engine.set_navigation_policy(Box::new(move |request| {
        log.borrow_mut().push(request.clone());
        if request.cause == NavigationCause::FormSubmit {
            NavigationDecision::Block(BlockReason::Policy("test".into()))
        } else {
            NavigationDecision::Allow
        }
    }));
    b.open(&server.url("/form"));
    b.click("button");
    b.wait_event("block", |e| matches!(e, Event::NavigationBlocked { .. }));
    pump_for(Duration::from_millis(300));
    assert!(server.requests("/send").is_empty(), "form data left the browser");
    let asked = asked.borrow();
    let form = asked.last().expect("a request");
    assert_eq!((form.method.as_str(), form.main_frame), ("POST", true));
}

fn only_web_addresses_load() {
    // Each click also changes the title, so we know that it reached the link.
    let server = page(
        "<body onclick='document.title = event.target.id'>
         <a id=file href='file:///etc/hosts'>x</a><a id=data href='data:text/html,hi'>x</a>
         <a id=mail href='mailto:a@a.test'>x</a><a id=app href='x-queen-test:1'>x</a>
         <a id=redirect href='/redirect-file'>x</a><a id=good href='/to?/b'>x</a>
         <a id=mark href='#mark'>x</a>
         <iframe src='/a'></iframe>
         <iframe src='data:text/html,frame'></iframe><iframe srcdoc='inline'></iframe>",
    );
    let b = Bench::new();
    for id in ["file", "data", "mail", "app", "redirect"] {
        b.open(&server.url("/"));
        b.events.borrow_mut().clear();
        b.click(&format!("#{id}"));
        assert!(b.title_becomes(id), "the click did not reach {id}");
        if id == "redirect" {
            // This one goes to the server first.
            b.wait_event(id, |e| matches!(e, Event::LoadFailed { .. }));
        }
        // A link after it still works, so the first one is over by now.
        b.click("#mark");
        assert!(wait_until(|| b.address() == server.url("/#mark")), "{id}: {}", b.address());
        assert!(!b.saw(|e| matches!(e, Event::Committed { .. })), "{id}");
    }
    // Only the frame with a web address has loaded.
    b.open(&server.url("/"));
    let frames = || b.engine.frames(b.page).expect("frames").len();
    assert!(wait_until(|| frames() >= 2));
    b.script("await new Promise((done) => setTimeout(done, 100))");
    assert_eq!(frames(), 2);
    // The same kind of click on a web address does load.
    b.events.borrow_mut().clear();
    b.click("#good");
    b.wait_loaded(b.page);
    assert_eq!(b.address(), server.url("/b"));
}

/// How often `/again` was asked for.
static AGAIN: AtomicU32 = AtomicU32::new(0);

/// A public site that tries to reach a program on this Mac, or a device next to it.
fn local_network_site(r: &Request) -> Response {
    let port = r.header("Host").and_then(|h| h.split(':').nth(1)).unwrap_or("80").to_owned();
    let local = format!("http://127.0.0.1:{port}/local");
    let (path, query) = r.path.split_once('?').unwrap_or((&r.path, ""));
    match path {
        "/start" => Response::html(format!(
            "<title>start</title><body onclick='document.title = event.target.id'>
             <a id=link href='{local}?link'>x</a>
             <a id=name href='http://localhost:{port}/local?name'>x</a>
             <a id=lan href='http://192.168.1.1:{port}/local?lan'>x</a>
             <a id=window target=_blank href='{local}?window'>x</a>
             <a id=early target=_blank rel=opener href='/early'>x</a>
             <a id=redirect href='/away?{local}?redirect'>x</a>
             <a id=good href='http://other.example:{port}/fine'>x</a>
             <form method=post action='{local}?form'><button id=form>x</button></form>"
        )),
        "/frames" => Response::html(format!(
            "<title>frames</title><iframe src='{local}?frame'></iframe>
             <iframe src='/away?{local}?frame-redirect'></iframe>
             <iframe src='http://other.example:{port}/fine?frame'></iframe>"
        )),
        "/fetch" => Response::html(format!(
            "<title>fetch</title><script>
               const get = (url) => fetch(url, {{ mode: 'no-cors' }});
               const load = (tag, url) => new Promise((yes, no) => {{
                 const e = document.body.appendChild(document.createElement(tag));
                 [e.onload, e.onerror, e.src] = [yes, no, url];
               }});
               onload = () => Promise.allSettled([
                 get('{local}?fetch'), get('/away?{local}?redirect'), load('script', '{local}?script'),
                 load('img', '{local}?picture'), get('http://192.168.255.254:9/'),
               ]).then((all) => document.title =
                 all.filter((one) => one.status == 'fulfilled').length + ' of 5');
             </script><body>"
        )),
        // Whenever the user leaves, it wants to open a local address of its own.
        "/grab" => Response::html(format!(
            "<title>grab</title><script>setInterval(() => {{ location = '{local}?grab' }}, 20)
             </script>"
        )),
        // The first answer is a page that loads itself again. The second leads away.
        "/again" if query.is_empty() => {
            let first = AGAIN.fetch_add(1, Ordering::Relaxed).is_multiple_of(2);
            let page = "<title>again</title><script>location.reload()</script>";
            if first { Response::html(page) } else { Response::redirect(&format!("{local}?again")) }
                .with_header("Cache-Control", "no-store")
        }
        // It still loads when it goes to a public site, and that one leads back to this Mac.
        "/early" => Response::html(format!(
            "<script>location = 'http://other.example:{port}/away?{local}?early'</script>"
        ))
        .with_rest(Duration::from_millis(600), "more"),
        "/slow-local" => {
            Response::html("<title>slow local</title>").after(Duration::from_millis(600))
        }
        "/slow-away" => Response::redirect(query).after(Duration::from_millis(600)),
        "/away" => Response::redirect(query),
        "/local" => Response::html("<title>local</title>"),
        "/fine" => Response::html("<title>fine</title>"),
        _ => Response::not_found(),
    }
}

fn public_site_cannot_reach_local_network() {
    let (server, b) = (Server::start(local_network_site), Bench::new());
    send_everything_to(&server, &b.engine);
    let public = |path: &str| server.url(path).replace("127.0.0.1", "shop.example");
    let blocked = |main: bool| {
        move |e: &Event| {
            let reason = BlockReason::LocalNetwork;
            matches!(e, Event::NavigationBlocked { main_frame, reason: r, .. }
                if *main_frame == main && *r == reason)
        }
    };
    for id in ["link", "name", "lan", "window", "redirect", "form"] {
        b.open(&public("/start"));
        assert_eq!(b.address(), public("/start"));
        b.events.borrow_mut().clear();
        b.click(&format!("#{id}"));
        let ok = wait_until(|| b.saw(blocked(true)) || !server.requests("/local").is_empty());
        assert!(ok, "nothing happened after {id}");
        assert!(b.saw(blocked(true)), "{id} was not refused");
    }
    b.events.borrow_mut().clear();
    b.start(b.page, &public("/again"));
    assert!(wait_until(|| b.saw(blocked(true)) || !server.requests("/local").is_empty()));
    assert_eq!(server.requests("/again").len(), 2);
    assert!(b.saw(blocked(true)), "a reload was not refused");
    b.open(&public("/start"));
    // Links to other public sites work, so it is not the click.
    b.click("#good");
    assert!(b.title_becomes("fine"));

    b.start(b.page, &public("/frames"));
    wait_for("the good frame", || {
        server.requests("/fine").into_iter().find(|r| r.path.contains("frame"))
    });
    let refused = || b.events.borrow().iter().filter(|e| blocked(false)(e)).count();
    assert!(wait_until(|| refused() == 2), "{} frames were refused", refused());
    assert!(server.requests("/local").is_empty(), "{:?}", server.requests("/local"));

    // A known gap: WebKit does not show us the requests of scripts.
    // Scripts, pictures and the like, also after a redirect.
    b.open(&public("/fetch"));
    assert!(wait_until(|| b.state(b.page).title.raw() == "0 of 5"), "{:?}", b.state(b.page).title);
    assert!(server.requests("/local").is_empty(), "{:?}", server.requests("/local"));
    // A page on this Mac may do the same.
    b.open(&server.url("/fetch"));
    assert!(wait_until(|| b.state(b.page).title.raw() == "3 of 5"), "{:?}", b.state(b.page).title);
}

/// The user opens a local address. Until it is there, the public page on screen has no
/// more rights than before.
fn page_cannot_use_the_users_load() {
    let (server, b) = (Server::start(local_network_site), Bench::new());
    send_everything_to(&server, &b.engine);
    let grab = server.url("/grab").replace("127.0.0.1", "shop.example");
    for address in
        [server.url("/slow-local"), server.url(&format!("/slow-away?{}", server.url("/fine")))]
    {
        b.start(b.page, &grab);
        assert!(b.title_becomes("grab"));
        let blocked = || {
            let events = b.events.borrow();
            events.iter().filter(|e| matches!(e, Event::NavigationBlocked { .. })).count()
        };
        assert!(wait_until(|| blocked() > 1), "the page does not try");
        let before = blocked();
        b.engine.navigate(b.page, &WebAddress::parse(&address).expect("address")).expect("open");
        assert!(wait_until(|| blocked() > before + 2), "{} attempts", blocked() - before);
        // The user arrives, or is refused, and the page never gets its way.
        let ended = |e: &Event| matches!(e, Event::LoadFailed { requested: true, .. });
        assert!(wait_until(|| b.address() == address || b.saw(ended)), "{address}");
        assert!(server.requests("/local").is_empty(), "{:?}", server.requests("/local"));
    }
}

/// The block list has its own patterns, so they must agree with `WebAddress::reach`.
fn scripts_cannot_reach_any_local_address() {
    let (server, b) = (Server::start(local_network_site), Bench::new());
    send_everything_to(&server, &b.engine);
    b.open("http://shop.example/fine");
    let hosts = [
        "10.1.2.3",
        "172.16.0.1",
        "172.25.0.1",
        "172.31.255.1",
        "192.168.0.1",
        "169.254.169.254",
        "100.64.0.1",
        "100.99.0.1",
        "100.115.0.1",
        "100.127.0.1",
        "router",
        "router.",
        "nas:8080",
        "printer.local",
        "a.b.internal",
        "x.home.arpa",
        "LOCALHOST",
        "a.localhost",
        "2130706433",
        "0.0.0.0",
        "0x7f.1",
        "127.9.9.9:81",
        "u:p@10.0.0.1",
        "[::1]",
        "[::]",
        "[fd00::1]",
        "[fe80::1]",
        "[::ffff:10.0.0.1]",
        "[::ffff:7f00:1]",
        // These are public.
        "10.example",
        "172.15.0.1",
        "172.32.0.1",
        "192.169.0.1",
        "100.63.0.1",
        "100.128.0.1",
        "11.0.0.1",
        "local.example",
        "localhost.example",
        "mylocal.example",
        "[2606:4700::1]",
    ];
    for host in hosts {
        let address = format!("http://{host}/local");
        let public = WebAddress::parse(&address).expect("address").reach() == Reach::Public;
        let before = server.requests("/local").len();
        // A picture, because `fetch` refuses addresses with a password by itself.
        let load = format!(
            "return await new Promise((done) => {{ const i = new Image();
             i.onerror = i.onload = () => done(1); i.src = {address:?}; }})"
        );
        b.script(&load);
        assert_eq!(server.requests("/local").len() > before, public, "{host}");
    }
}

fn user_can_reach_local_network() {
    let (server, b) = (Server::start(local_network_site), Bench::new());
    send_everything_to(&server, &b.engine);
    let public = |path: &str| server.url(path).replace("127.0.0.1", "shop.example");
    // If the local server redirects, that works in a new page. While a public page is on
    // screen it is refused, because it could just as well be that page. The window then
    // opens a new page: see `s07` in the tests of the app.
    let redirect = server.url(&format!("/away?{}", server.url("/local")));
    b.open(&redirect);
    assert_eq!(b.address(), server.url("/local"));
    b.open(&public("/start"));
    b.start(b.page, &redirect);
    b.wait_event("refusal", |e| matches!(e, Event::LoadFailed { requested: true, .. }));
    assert_eq!(b.address(), public("/start"));
    // Without a redirect it always works.
    b.open(&server.url("/local"));
    assert_eq!(b.address(), server.url("/local"));
    // Back is a choice of the user as well.
    b.open(&public("/start"));
    b.events.borrow_mut().clear();
    b.engine.back(b.page).expect("back");
    b.wait_loaded(b.page);
    assert_eq!(b.address(), server.url("/local"));
    // Local pages can open local pages.
    b.open(&server.url("/start"));
    b.click("#name");
    assert!(b.title_becomes("local"));
    // An address that the user chose may not lead there.
    let before = server.requests("/local").len();
    b.start(b.page, &(public("/away?") + &server.url("/local")));
    b.wait_event("refusal", |e| matches!(e, Event::LoadFailed { requested: true, .. }));
    assert_eq!(server.requests("/local").len(), before);
    // Nor may one that a local page opens. A window with an opener stays in the same process.
    b.open(&server.url("/start"));
    b.events.borrow_mut().clear();
    b.click("#early");
    b.wait_event("refusal", |e| matches!(e, Event::NavigationBlocked { main_frame: true, .. }));
    assert_eq!(server.requests("/local").len(), before);
}

/// macOS sends only `localhost` and `127.0.0.1` around a proxy, like other browsers do.
fn only_this_mac_goes_around_the_proxy() {
    let (server, b) = (Server::start(site), Bench::new());
    let ended = |page| {
        let end = |e: &Event| match e {
            Event::LoadFinished { page: p } | Event::LoadFailed { page: p, .. } => *p == page,
            _ => false,
        };
        matches!(b.wait_event("end", end), Event::LoadFinished { .. })
    };
    // Another name of this Mac. The server answers to it also without a proxy.
    let named = server.url("/b").replace("127.0.0.1", "one.localhost");
    b.open(&named);
    // One session was open before, and one opens later.
    send_everything_to(&server, &b.engine);
    let session = b.engine.open_session(SessionKind::Temporary).expect("session");
    let later = b.engine.open_page(session).expect("page");
    for (page, host) in [(b.page, "one.example"), (later, "two.example"), (later, "nas")] {
        b.start(page, &format!("http://{host}/a"));
        assert!(ended(page) && server.proxied_hosts().contains(&format!("{host}:80")), "{host}");
    }
    // Nobody answers on this port, and then nothing loads.
    assert!(b.engine.use_proxy("127.0.0.1", 1111));
    let before = server.requests("/b").len();
    for page in [b.page, later] {
        b.start(page, &named);
        assert!(!ended(page));
    }
    assert_eq!(server.requests("/b").len(), before);
}

/// We answer WebKit with a private value, so that links do not open other apps. This
/// shows that the pages still load. Nothing here shows that no app opens.
fn allowed_navigations_arrive() {
    let server = page(
        "<a id=link href=/b>x</a><a id=redirect href=/redirect>x</a>
         <a id=window target=_blank href=/a>x</a>
         <a id=other onclick=\"this.host = this.host.replace('127.0.0.1', 'localhost')\"
            href=/b>x</a>
         <form method=post action=/send><input name=a value=1><button>x</button></form>",
    );
    let b = Bench::new();
    let other = server.other_site_url("/b");
    for (id, address) in [
        ("#link", server.url("/b")),
        ("#redirect", server.url("/b")),
        ("#other", other),
        ("button", server.url("/send")),
    ] {
        b.open(&server.url("/"));
        b.click(id);
        assert!(wait_until(|| b.address() == address), "{id}: {}", b.address());
    }
    assert_eq!(server.requests("/send")[0].body, "a=1");
    b.open(&server.url("/"));
    b.click("#window");
    let event = b.wait_event("window", |e| matches!(e, Event::WindowOpened { .. }));
    let Event::WindowOpened { opened, .. } = event else { unreachable!() };
    assert!(wait_until(|| b.state(opened).title.raw() == "A"));
    b.engine.close_page(opened).expect("close");
}

fn cookies_sent(server: &Server) -> Vec<Option<String>> {
    let requests = server.requests("/cookie");
    requests.iter().map(|r| r.header("Cookie").map(str::to_owned)).collect()
}

fn temporary_sessions_share_nothing() {
    let (server, b) = (Server::start(site), Bench::new());
    b.open(&server.url("/cookie"));
    b.script("localStorage.setItem('k', 'v')");
    b.open(&server.url("/cookie"));
    assert_eq!(b.find("p").text.raw(), "id=secret");

    let other = b.engine.open_session(SessionKind::Temporary).expect("session");
    let page = b.engine.open_page(other).expect("page");
    b.open_in(page, &server.url("/cookie"));
    assert_eq!(cookies_sent(&server), [None, Some("id=secret".into()), None]);
    let stored = b.script_in(page, b.main_frame(page), "return localStorage.getItem('k')");
    assert_eq!(stored.expect("script"), "null");

    assert_eq!(b.engine.close_session(other), Err(EngineError::SessionInUse));
    b.engine.close_page(page).expect("close");
    b.engine.close_session(other).expect("close session");
}

fn named_session_returns() {
    let (server, b) = (Server::start(site), Bench::new());
    let name = SessionName::new(&format!("test-{}", std::process::id())).expect("name");
    let visit = || {
        let kind = SessionKind::Named(name.clone());
        let session = b.engine.open_session(kind).expect("session");
        let page = b.engine.open_page(session).expect("page");
        b.open_in(page, &server.url("/cookie"));
        let busy = b.ask(|r| b.engine.delete_session_data(&name, r));
        assert_eq!(busy, Err(EngineError::SessionInUse));
        b.engine.close_page(page).expect("close");
        b.engine.close_session(session).expect("close session");
    };
    // The app's event loop releases closed views after each event. A test has no such
    // loop, so it needs its own pool.
    autoreleasepool(|_| visit());
    autoreleasepool(|_| visit());
    assert_eq!(cookies_sent(&server), [None, Some("id=secret".into())]);

    // WebKit lets go of the store a moment after the last page closes.
    let mut last = Ok(());
    let deleted = wait_until(|| {
        pump_for(Duration::from_millis(200));
        last = b.ask(|r| b.engine.delete_session_data(&name, r));
        last.is_ok()
    });
    assert!(deleted, "session data must be deletable: {last:?}");
}

fn old_labels_fail() {
    let server = page("<button>x</button><iframe src=/a></iframe>");
    let b = Bench::new();
    b.open(&server.url("/"));
    assert!(wait_until(|| b.engine.frames(b.page).expect("frames").len() == 2));
    let button = b.find("button").element;
    let child = b.engine.frames(b.page).expect("frames")[1];

    b.script("document.querySelector('button').remove()");
    let gone = b.ask(|r| b.engine.element_info(button, r));
    assert_eq!(gone.map(|_| ()), Err(EngineError::StaleElement));

    // The frame loads another document. The label of the first one must not reach it.
    b.script("document.querySelector('iframe').src = '/b'");
    b.wait_event(
        "frame removed",
        |e| matches!(e, Event::FrameRemoved { frame, .. } if *frame == child),
    );
    assert_eq!(b.script_in(b.page, child, "return 1"), Err(EngineError::StaleFrame));

    let main = b.main_frame(b.page);
    b.open(&server.url("/a"));
    assert_ne!(b.main_frame(b.page), main);
    assert_eq!(b.script_in(b.page, main, "return 1"), Err(EngineError::StaleFrame));
    let gone = b.ask(|r| b.engine.element_info(button, r));
    assert_eq!(gone.map(|_| ()), Err(EngineError::StaleFrame));
}

fn history_gives_new_id() {
    let (server, b) = (Server::start(site), Bench::new());
    b.open(&server.url("/a"));
    let first = b.main_frame(b.page);
    b.open(&server.url("/b"));
    b.events.borrow_mut().clear();
    b.engine.back(b.page).expect("back");
    b.wait_loaded(b.page);
    assert_ne!(first, b.main_frame(b.page));
    assert_eq!(b.script("return document.title"), "\"A\"");
}

/// Two sites have two processes, and their messages could arrive in any order. The
/// main frame must always belong to the document on screen.
fn main_frame_is_the_page_on_screen() {
    let (server, b) = (Server::start(site), Bench::new());
    let sites = [server.url("/named"), server.other_site_url("/named")];
    for round in 0..60 {
        let (one, two) = (&sites[round % 2], &sites[(round + 1) % 2]);
        b.events.borrow_mut().clear();
        b.start(b.page, &format!("{one}?{round}"));
        b.wait_event("commit", |e| matches!(e, Event::Committed { .. }));
        // Leave while the messages of the first page may still be on their way.
        pump_for(Duration::from_millis(round as u64 % 6));
        let second = format!("{two}?{round}");
        b.start(b.page, &second);
        // Not `LoadFinished`, which could still be that of the first page.
        let arrived = || b.address() == second && b.state(b.page).main_frame.is_some();
        assert!(wait_until(arrived), "round {round}: {}", b.address());
        let events = b.events.borrow();
        let last = events.iter().rposition(|e| matches!(e, Event::Committed { .. }));
        let after = &events[last.expect("commit")..];
        let origins: Vec<_> = after
            .iter()
            .filter_map(|e| match e {
                Event::FrameAdded { origin, main: true, .. } => Some(origin.raw().clone()),
                _ => None,
            })
            .collect();
        let origin = two.trim_end_matches("/named").to_owned();
        assert_eq!(origins, [origin], "round {round}: {events:#?}");
        drop(events);
        let shown = b.script("return document.title");
        assert_eq!(shown, format!("\"{two}?{round}\""));
    }
}

fn unknown_ids_are_errors() {
    let b = Bench::new();
    let (page, frame) = (PageId::from_raw(9999), FrameId::from_raw(9999));
    assert_eq!(b.engine.reload(page), Err(EngineError::NoSuchPage));
    assert_eq!(b.engine.close_page(page), Err(EngineError::NoSuchPage));
    assert_eq!(b.script_in(page, frame, "return 1"), Err(EngineError::NoSuchPage));
    assert_eq!(b.script_in(b.page, frame, "return 1"), Err(EngineError::StaleFrame));
    let session = SessionId::from_raw(9999);
    assert_eq!(b.engine.open_page(session), Err(EngineError::NoSuchSession));
    let shot = b.ask(|r| b.engine.screenshot(page, None, LIMIT, r));
    assert_eq!(shot.map(|_| ()), Err(EngineError::NoSuchPage));
}

/// Whoever uses the engine can ask what is missing. If one of these starts to work,
/// change it here and in `docs/architecture.md`.
fn gaps_are_visible() {
    let server =
        page("<body style='margin:0'><iframe src=/b style='margin:200px 0 0 50px'></iframe>");
    let b = Bench::new();
    let can = b.engine.capabilities();
    assert!(!can.frame_positions && !can.background_input && !can.page_change_events);
    assert!(!can.downloads && !can.request_log);
    assert_eq!(can.request_control, RequestControl::Navigations);
    assert!(can.isolated_scripts && can.cross_site_frames && can.screenshots && can.trusted_input);
    // What the first one means: this heading is 200 lower and 50 further to the right.
    b.open(&server.url("/"));
    let frame = wait_for("frame", || b.engine.frames(b.page).ok()?.get(1).copied());
    let found = b.ask(|r| b.engine.find_elements(b.page, frame, "h1", 1, r)).expect("find");
    let rect = found.first().expect("heading").rect;
    assert!(rect.x < 50.0 && rect.y < 200.0, "{rect:?}");
}

fn developer_tools_only_in_debug() {
    let b = Bench::new();
    assert_eq!(b.engine.capabilities().developer_tools, cfg!(debug_assertions));
}

/// Only the app with a window turns it on.
fn full_screen_is_off() {
    let server = page("<h1>x</h1>");
    let b = Bench::new();
    b.open(&server.url("/"));
    assert_eq!(b.script("return !!document.fullscreenEnabled"), "false");
}

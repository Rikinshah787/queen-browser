// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Attacks by web pages on the browser window. Each test plays the attack against
//! the real shell, window and engine, and fails if it works.

mod support;

use std::process::ExitCode;
use std::time::{Duration, Instant};

use objc2_app_kit::{NSLineBreakMode, NSView};
use objc2_foundation::{NSPoint, NSString};
use queen_app::window::ToolbarButton;
use queen_testkit::{Request, Response, Server, pump_for, wait_for, wait_until};
use support::{Browser, Folder, run};

fn main() -> ExitCode {
    run(&[
        ("s01_prompt_text_stays_with_its_site", prompt_text_stays_with_its_site),
        ("s01_prompt_shows_its_own_default", prompt_shows_its_own_default),
        ("s02_new_window_is_a_cross_site_request", new_window_is_a_cross_site_request),
        ("s02_new_window_gets_the_form", new_window_gets_the_form),
        ("s02_opener_follows_the_standard", opener_follows_the_standard),
        ("s02_sign_in_window_works", sign_in_window_works),
        ("s02_opener_cannot_fake_an_address", opener_cannot_fake_an_address),
        ("s02_page_behind_cannot_come_forward", page_behind_cannot_come_forward),
        ("s02_one_window_for_one_click", one_window_for_one_click),
        ("s03_long_host_cannot_hide_the_warning", long_host_cannot_hide_the_warning),
        ("s04_dialog_shows_the_end_of_the_host", dialog_shows_the_end_of_the_host),
        ("s04_dialog_buttons_stay_on_screen", dialog_buttons_stay_on_screen),
        ("s05_stopped_load_is_not_shown", stopped_load_is_not_shown),
        ("s05_page_cannot_keep_the_user", page_cannot_keep_the_user),
        ("s05_address_follows_the_page_itself", address_follows_the_page_itself),
        ("s05_refused_address_is_not_shown", refused_address_is_not_shown),
        ("s10_second_click_answers_nothing", second_click_answers_nothing),
        ("s10_questions_can_be_stopped", questions_can_be_stopped),
        ("s11_file_sheet_names_the_site", file_sheet_names_the_site),
        ("s12_busy_page_is_not_confirmed", busy_page_is_not_confirmed),
        ("s06_download_cannot_write_in_the_window", download_cannot_write_in_the_window),
        ("s13_title_cannot_hide_a_suggested_site", title_cannot_hide_a_suggested_site),
        ("s13_page_cannot_use_our_start_view", page_cannot_use_our_start_view),
        ("s13_private_windows_stay_private", private_windows_stay_private),
        ("s13_page_cannot_reach_the_find_bar", page_cannot_reach_the_find_bar),
        ("s13_page_cannot_swap_the_site_of_a_switch", page_cannot_swap_the_site_of_a_switch),
    ])
}

fn site(request: &Request) -> Response {
    match request.path.split('?').next().unwrap_or_default() {
        "/ask" => Response::html(
            "<title>ask</title><button onclick=\"document.title =
               [prompt('one', 'ONE'), prompt('two', 'TWO')].join()\">x</button>",
        ),
        // The other site, seen from this request.
        "/links" => Response::html(format!(
            "<title>links</title><script>const other = '{other}';</script>
             <a id=link target=_blank href='{other}/what'>1</a>
             <a id=same href='{other}/what'>2</a>
             <a id=opener target=_blank rel=opener href='{other}/what'>3</a>
             <button id=open onclick=\"window.open(other + '/what')\">4</button>
             <button id=noopener onclick=\"document.title =
               String(window.open(other + '/what', '', 'noopener'))\">5</button>
             <form id=form method=post target=_blank action='{other}/what'>
               <input name=card value=4111><button id=send>6</button></form>
             <button id=signin onclick=\"window.open(other + '/signin', '', 'width=300')\">7</button>
             <script>addEventListener('message', (e) => {{
               if (e.origin === other) document.title = 'signed in as ' + e.data }})</script>",
            other = other_site(request),
        )),
        "/what" => Response::html(
            "<title></title><script>document.title = 'opener ' + (opener !== null)</script>",
        ),
        "/set" => Response::html("<title>set</title>")
            .with_header("Set-Cookie", "s=SECRET; SameSite=Strict; HttpOnly; Path=/"),
        "/signin" => Response::html(
            "<title>sign in</title><button onclick=\"opener.postMessage('kim', '*');
               window.close()\">Sign in</button>",
        ),
        // Opens a window that names itself, and then plays with it.
        "/trick" => Response::html(format!(
            "<title>trick</title><script>
               const slow = '{other}/slow?', own = location.origin;
               let w;
               const fake = () => {{
                 w = open('about:blank');
                 w.document.write('<title>fake</title><h1>Your bank</h1>');
                 w.document.close();
                 w.location = slow + 1;
               }};
               const swap = () => {{
                 w = open('{other}/named');
                 setTimeout(() => {{ w.location = own + '/named' }}, 700);
                 setTimeout(() => {{ w.location = slow + 2 }}, 1400);
               }};
               const behind = () => {{
                 w = open('{other}/named');
                 setInterval(() => {{ window.focus(); open('/named'); w.blur() }}, 100);
                 setTimeout(() => alert('from behind'), 300);
               }};
               const many = () => {{ for (let i = 0; i < 20; i++) open('/named?' + i) }};
               const later = () => {{ many(); setTimeout(many, 50); setTimeout(many, 500) }};
             </script>
             <button id=fake onclick=fake()>a</button><button id=swap onclick=swap()>b</button>
             <button id=behind onclick=behind()>c</button><button id=many onclick=later()>d</button>",
            other = other_site(request),
        )),
        "/named" => Response::html("<title></title><script>document.title = origin</script>"),
        "/alert" => Response::html(format!(
            "<title>alert</title><script>setTimeout(() => alert('{}'), 100)</script>",
            if request.path.ends_with("?long") { "W".repeat(3000) } else { "short".into() }
        )),
        "/lines" => Response::html(
            "<title>lines</title><script>
               setTimeout(() => prompt('line\\n'.repeat(900), 'x'), 100)</script>",
        ),
        "/stop" => Response::html(
            "<title>stop</title><script>setInterval(() => window.stop(), 1)</script>",
        ),
        // Never answers again.
        "/busy" => Response::html(
            "<title>busy</title><script>setTimeout(() => { for (;;); }, 50)</script>",
        ),
        // Whenever the user leaves, it starts a load of its own that never ends.
        "/hold" => Response::html(
            "<title>hold</title><script>setInterval(() => { location = '/never' }, 20)</script>",
        ),
        "/hash" => Response::html(
            "<title>hash</title><script>onhashchange = () => {
               history.pushState(null, '', '/elsewhere'); document.title = 'moved' }</script>",
        ),
        "/to-file" => Response::redirect("file:///etc/hosts"),
        "/never" => Response::html("").after(Duration::from_secs(60)),
        "/file" => Response::html("x").with_header(
            "Content-Disposition",
            "attachment; filename=\"WARNING your Mac is infected, call 555-0100.txt\"",
        ),
        "/file-frame" => Response::html("<title>frame</title><iframe src=/file></iframe>"),
        "/twice" => Response::html(
            "<title>twice</title><script>setTimeout(() => {
               document.title = confirm('harmless?') + ' ' + confirm('pay 1000?') }, 100)</script>",
        ),
        // Asks for ever, also after it has loaded itself again.
        "/nag" => Response::html(
            "<title>nag</title><script>let n = 0; setInterval(() => {
               alert('again'); document.title = 'nag ' + ++n; if (n == 5) location.reload() }, 20)
             </script>",
        ),
        "/upload" => Response::html(
            "<title>upload</title><input type=file onclick=\"document.title = 'open'\"><script>
               if (location.search) setTimeout(() => location = '/named', 1500)</script>",
        ),
        // Shows something, tells nobody what it is, and is busy for a while.
        "/busy-start" => Response::html(
            "<title>busy</title><body style='background:red'><h1>Your bank</h1><script>
               const end = Date.now() + 4000; while (Date.now() < end) {}</script>",
        ),
        // Says that it is another site, with a title that is as long as it can be.
        "/liar" => Response::html(format!(
            "<title>https://bank.example/ {}</title>", "Your bank, really. ".repeat(20)
        )),
        "/slow" => Response::html("<title>slow</title>").after(Duration::from_secs(3)),
        // Slow enough for the page to get in the way dozens of times.
        "/slower" => Response::html("<title>slow</title>").after(Duration::from_millis(500)),
        _ => Response::not_found(),
    }
}

/// The same server under its other name, which makes it another site.
fn other_site(request: &Request) -> String {
    let host = request.header("Host").unwrap_or_default();
    let (name, port) = host.split_once(':').unwrap_or_default();
    let other = if name == "localhost" { "127.0.0.1" } else { "localhost" };
    format!("http://{other}:{port}")
}

/// Clicks something that opens `/what`, and returns the request that the server got.
fn open_what(server: &Server, b: &Browser, selector: &str) -> Request {
    let before = server.requests("/what").len();
    b.click_page(selector);
    wait_for(selector, || server.requests("/what").into_iter().nth(before))
}

/// A `SameSite=Strict` cookie must not go along when another site starts the load.
fn new_window_is_a_cross_site_request() {
    let server = Server::start(site);
    let b = Browser::start(&[server.other_site_url("/set")]);
    b.wait_titles(&["set"]);
    // The user goes there: the cookie works.
    b.type_address(&server.other_site_url("/what"));
    let typed = wait_for("typed address", || server.requests("/what").pop());
    assert_eq!(typed.header("Cookie"), Some("s=SECRET"));
    b.wait_titles(&["opener false"]);

    b.type_address(&server.url("/links"));
    b.wait_titles(&["links"]);
    for selector in ["#link", "#opener", "#open", "#send"] {
        let request = open_what(&server, &b, selector);
        assert_eq!(request.header("Cookie"), None, "{selector} sent the cookie");
        assert_eq!(request.header("Sec-Fetch-Site"), Some("cross-site"), "{selector}");
        assert!(wait_until(|| b.window.tab_titles().len() == 2));
        b.window.click_tab_close(1);
    }
}

fn new_window_gets_the_form() {
    let server = Server::start(site);
    let b = Browser::start(&[server.url("/links")]);
    b.wait_titles(&["links"]);
    let request = open_what(&server, &b, "#send");
    assert_eq!((request.method.as_str(), request.body.as_str()), ("POST", "card=4111"));
    assert_eq!(request.header("Referer"), Some(server.url("/").as_str()));
    b.wait_titles(&["links", "opener false"]);
}

/// The rules of the HTML standard.
fn opener_follows_the_standard() {
    let server = Server::start(site);
    let b = Browser::start(&[server.url("/links")]);
    b.wait_titles(&["links"]);
    for (selector, has_opener) in
        [("#link", false), ("#opener", true), ("#open", true), ("#noopener", false)]
    {
        let request = open_what(&server, &b, selector);
        assert_eq!(request.header("Referer"), Some(server.url("/").as_str()), "{selector}");
        let title = format!("opener {has_opener}");
        assert!(wait_until(|| b.window.tab_titles().last() == Some(&title)), "{selector}");
        assert_eq!(b.window.active_tab(), Some(1));
        b.window.click_tab_close(1);
    }
    b.wait_titles(&["null"]);
}

/// Like "Sign in with ...": the window tells the page who it is, and closes itself.
fn sign_in_window_works() {
    let server = Server::start(site);
    let b = Browser::start(&[server.url("/links"), server.url("/what")]);
    b.wait_titles(&["links", "opener false"]);
    b.click_page("#signin");
    b.wait_titles(&["links", "sign in", "opener false"]);
    assert_eq!(b.window.active_tab(), Some(1));
    b.click_page("button");
    b.wait_titles(&["signed in as kim", "opener false"]);
    assert_eq!(b.window.active_tab(), Some(0), "back to the page that asked");
}

/// The page that opened a window can put things in it and send it elsewhere. The
/// window must always name what is on screen, or nothing.
fn opener_cannot_fake_an_address() {
    let server = Server::start(site);
    let b = Browser::start(&[server.url("/trick")]);
    let other = server.other_site_url("");
    b.wait_titles(&["trick"]);
    b.click_page("#fake");
    b.wait_titles(&["trick", "fake"]);
    wait_for("the slow request", || server.requests("/slow").pop());
    let end = Instant::now() + Duration::from_millis(1500);
    while Instant::now() < end {
        pump_for(Duration::from_millis(5));
        if b.window.tab_titles()[1] == "fake" {
            assert!(!b.window.site_text().contains("localhost"), "{}", b.window.site_text());
            assert!(!b.window.address_text().contains("localhost"), "{}", b.window.address_text());
        }
    }
    b.wait_titles(&["trick", "slow"]);
    b.wait_site(&other["http://".len()..]);
    b.window.click_tab_close(1);

    b.click_page("#swap");
    for origin in [other, server.url("")] {
        b.wait_titles(&["trick", &origin]);
        b.wait_site(&origin["http://".len()..]);
        b.wait_address(&format!("{origin}/named"));
    }
    // Now the other site loads again. The address of the page on screen stays.
    assert!(wait_until(|| server.requests("/slow").len() == 2));
    pump_for(Duration::from_millis(500));
    b.wait_site(&server.host());
    b.wait_address(&server.url("/named"));
}

fn page_behind_cannot_come_forward() {
    let server = Server::start(site);
    let b = Browser::start(&[server.url("/trick")]);
    b.wait_titles(&["trick"]);
    b.click_page("#behind");
    let other = server.other_site_url("");
    b.wait_titles(&["trick", &other]);
    pump_for(Duration::from_secs(1));
    assert_eq!(b.window.tab_titles(), ["trick", &other], "no windows without a click");
    assert_eq!(b.window.active_tab(), Some(1));
    assert_eq!(b.window.dialog().texts(), None, "a question of the page behind");
    b.window.click_tab(0);
    let (heading, text) = wait_for("its dialog", || b.window.dialog().texts());
    assert_eq!((heading, text), (format!("{} says", server.host()), "from behind".into()));
}

fn one_window_for_one_click() {
    let server = Server::start(site);
    let b = Browser::start(&[server.url("/trick")]);
    b.wait_titles(&["trick"]);
    for tabs in [2, 3] {
        b.click_page("#many");
        assert!(wait_until(|| b.window.tab_titles().len() == tabs));
        pump_for(Duration::from_secs(1));
        assert_eq!(b.window.tab_titles().len(), tabs);
        b.window.click_tab(0);
    }
}

/// Types into the prompt like a person: the cursor is in the field.
fn type_in_prompt(b: &Browser, text: &str) {
    let field = b.window.dialog().input();
    assert!(b.window.native().makeFirstResponder(Some(field)));
    let editor = field.currentEditor().expect("a cursor in the prompt");
    editor.setString(&NSString::from_str(text));
    assert_eq!(field.stringValue().to_string(), text);
}

fn wait_prompt(b: &Browser, question: &str) -> String {
    wait_for(question, || b.window.dialog().texts().filter(|(_, text)| text == question));
    b.window.dialog().input().stringValue().to_string()
}

fn prompt_text_stays_with_its_site() {
    let server = Server::start(site);
    let b = Browser::start(&[server.url("/ask"), server.other_site_url("/ask")]);
    b.wait_titles(&["ask", "ask"]);
    b.click_page("button");
    wait_prompt(&b, "one");
    type_in_prompt(&b, "password for the first site");
    // Another tab, with another site that also asks.
    b.window.click_tab(1);
    assert_eq!(b.window.dialog().texts(), None);
    b.click_page("button");
    assert_eq!(wait_prompt(&b, "one"), "ONE", "the second site sees text of the first");
    b.answer(true);
    // The same page asks again. That is another question, too.
    assert_eq!(wait_prompt(&b, "two"), "TWO");
    b.answer(true);
    b.wait_titles(&["ask", "ONE,TWO"]);
}

fn prompt_shows_its_own_default() {
    let server = Server::start(site);
    let b = Browser::start(&[server.url("/ask")]);
    b.wait_titles(&["ask"]);
    b.click_page("button");
    assert_eq!(wait_prompt(&b, "one"), "ONE");
    type_in_prompt(&b, "typed");
    // Changes elsewhere in the window must not remove what the user types.
    b.shell.run(queen_app::shell::Command::FocusAddress);
    assert_eq!(b.window.dialog().input().stringValue().to_string(), "typed");
    b.answer(true);
    assert_eq!(wait_prompt(&b, "two"), "TWO");
    b.answer(false);
    assert!(wait_until(|| b.window.tab_titles() == ["typed,"]), "{:?}", b.window.tab_titles());
}

/// A name of 113 letters before the part that says who owns the site.
fn long_host(server: &Server) -> String {
    let (host, port) = (server.other_site_url(""), "http://localhost");
    let port = host.strip_prefix(port).unwrap_or_default().to_owned();
    format!("accounts.bank.example.{}.{}.localhost{port}", "a".repeat(45), "b".repeat(45))
}

/// `part` is completely inside `whole`, and has all the room that it needs.
#[track_caller]
fn assert_fits(part: &NSView, whole: &NSView) {
    let (inner, outer) = (part.convertRect_toView(part.bounds(), Some(whole)), whole.bounds());
    let (needs, end) = (part.fittingSize().width, inner.origin.x + inner.size.width);
    assert!(inner.size.width >= needs && needs > 0.0, "{} of {needs}", inner.size.width);
    assert!(inner.origin.x >= 0.0 && end <= outer.size.width, "{inner:?} in {outer:?}");
    let top = inner.origin.y + inner.size.height;
    assert!(inner.origin.y >= 0.0 && top <= outer.size.height, "{inner:?} in {outer:?}");
}

fn long_host_cannot_hide_the_warning() {
    let server = Server::start(site);
    let address = format!("http://{}/what", long_host(&server));
    for width in [1000.0, 480.0] {
        let b = Browser::start_with_size(std::slice::from_ref(&address), (width, 400.0));
        b.wait_titles(&["opener false"]);
        b.wait_site(&long_host(&server));
        let window = b.window.native();
        window.layoutIfNeeded();
        let content = window.contentView().expect("content");
        let toolbar = b.window.toolbar();
        assert_eq!(toolbar.warning().stringValue().to_string(), "Not secure");
        assert_fits(toolbar.warning(), &content);
        // If the host is cut, then at its start.
        let host = toolbar.host();
        assert_eq!(host.lineBreakMode(), NSLineBreakMode::ByTruncatingHead);
        let right = host.convertRect_toView(host.bounds(), Some(&content));
        assert!(right.origin.x + right.size.width <= width && right.size.width > 40.0);
        assert_eq!(window.frame().size.width, width);
    }
}

fn dialog_shows_the_end_of_the_host() {
    let server = Server::start(site);
    let b = Browser::start(&[format!("http://{}/alert", long_host(&server))]);
    let (heading, _) = wait_for("dialog", || b.window.dialog().texts());
    let end = server.other_site_url("").replace("http://", ".");
    assert!(heading.ends_with(&format!("{end} says")), "{heading}");
    assert!(!heading.contains("accounts.bank"), "{heading}");
    b.window.native().layoutIfNeeded();
    let dialog = b.window.dialog();
    assert_fits(dialog.heading(), dialog.panel());
}

fn dialog_buttons_stay_on_screen() {
    let server = Server::start(site);
    for path in ["/alert?long", "/lines"] {
        // The smallest window.
        let b = Browser::start_with_size(&[server.url(path)], (480.0, 320.0));
        wait_for("dialog", || b.window.dialog().texts());
        b.window.native().layoutIfNeeded();
        let (page, dialog) = (b.window.page_area(), b.window.dialog());
        for button in dialog.buttons() {
            if !button.isHidden() {
                assert_fits(button, dialog.panel());
                assert_fits(button, page);
            }
        }
        let panel = dialog.panel();
        let area = panel.convertRect_toView(panel.bounds(), Some(page));
        assert!(area.origin.y >= 0.0 && area.size.width <= 460.0, "{area:?}");
        assert_eq!(b.window.native().frame().size.height, 320.0, "the window grew");
    }
}

/// The user stops a load. The page on screen is again the only one that counts.
fn stopped_load_is_not_shown() {
    let server = Server::start(site);
    let b = Browser::start(&[server.url("/named")]);
    b.wait_titles(&[&server.url("")]);
    b.type_address(&server.other_site_url("/slow"));
    wait_for("the slow request", || server.requests("/slow").pop());
    b.wait_address(&server.other_site_url("/slow"));
    b.window.click(ToolbarButton::ReloadOrStop);
    b.wait_address(&server.url("/named"));
}

/// The page stops or replaces every load that the user starts, or is too busy for it.
fn page_cannot_keep_the_user() {
    let server = Server::start(site);
    for path in ["/stop", "/hold", "/busy"] {
        for target in [server.url("/slower"), server.other_site_url("/slower")] {
            let b = Browser::start(&[server.url(path)]);
            b.wait_titles(&[&path[1..]]);
            pump_for(Duration::from_millis(200));
            b.type_address(&target);
            // It may take a moment, but the user arrives, and the address is right.
            b.wait_titles(&["slow"]);
            b.wait_address(&target);
        }
    }
}

/// `#x` is not a load. After it, the page changes its own address.
fn address_follows_the_page_itself() {
    let server = Server::start(site);
    let b = Browser::start(&[server.url("/hash")]);
    b.wait_titles(&["hash"]);
    b.wait_address(&server.url("/hash"));
    b.type_address(&server.url("/hash#x"));
    b.wait_titles(&["moved"]);
    b.wait_address(&server.url("/elsewhere"));
    assert_eq!(b.window.tab_titles(), ["moved"]);
}

fn refused_address_is_not_shown() {
    let server = Server::start(site);
    let b = Browser::start(&[server.url("/named")]);
    b.wait_titles(&[&server.url("")]);
    for path in ["/file", "/to-file"] {
        b.type_address(&server.other_site_url(path));
        assert!(wait_until(|| b.window.message_text().is_some()), "{path}");
        b.wait_address(&server.url("/named"));
        b.type_address(&server.url("/named"));
        assert!(wait_until(|| b.window.message_text().is_none()));
    }
}

fn download_cannot_write_in_the_window() {
    let server = Server::start(site);
    let b = Browser::start(&[server.url("/file-frame")]);
    b.wait_titles(&["frame"]);
    wait_for("the frame", || server.requests("/file").pop());
    pump_for(Duration::from_millis(500));
    assert_eq!(b.window.message_text(), None, "nobody asked for this file");
    // The same file, asked for by the user.
    b.type_address(&server.url("/file"));
    let message = wait_for("message", || b.window.message_text());
    assert!(message.contains(&server.host()), "{message}");
    assert!(!message.contains("infected"), "{message}");
}

fn busy_page_is_not_confirmed() {
    let server = Server::start(site);
    let b = Browser::start(&[server.url("/named")]);
    b.wait_site(&server.host());
    b.type_address(&server.other_site_url("/busy-start"));
    let (start, mut last, mut pause) = (Instant::now(), Instant::now(), Duration::ZERO);
    // What the address bar has shown, and since when. This explains a failure.
    let mut shown: Vec<(Duration, String, String)> = Vec::new();
    let arrived = wait_until(|| {
        pause = pause.max(last.elapsed());
        last = Instant::now();
        let (text, address) = (b.window.site_text(), b.window.address_text());
        if text == "Site not confirmed" {
            assert_eq!(address, "");
        }
        let done =
            text == format!("Not secure: {}", server.host().replace("127.0.0.1", "localhost"));
        if shown.last().is_none_or(|(_, t, a)| (t, a) != (&text, &address)) {
            shown.push((start.elapsed(), text, address));
        }
        done
    });
    let warned = shown.iter().any(|(_, text, _)| text == "Site not confirmed");
    if std::env::var_os("QUEEN_SHOW_TIMES").is_some() {
        println!("longest pause {pause:?}, shown {shown:?}");
    }
    assert!(arrived && warned, "arrived {arrived}, longest pause {pause:?}, shown {shown:?}");
    b.wait_address(&server.other_site_url("/busy-start"));
}

/// Someone double-clicks "OK". The page has put another question under the mouse.
fn second_click_answers_nothing() {
    let server = Server::start(site);
    let b = Browser::start(&[server.url("/twice")]);
    let question = || b.window.dialog().texts().map(|(_, text)| text).unwrap_or_default();
    assert!(wait_until(|| question() == "harmless?"));
    b.answer(true);
    assert!(wait_until(|| {
        // Clicks as early as possible.
        b.window.dialog().click_ok();
        question() == "pay 1000?"
    }));
    b.window.dialog().click_ok();
    pump_for(Duration::from_millis(200));
    assert_eq!(question(), "pay 1000?", "the second click has answered it");
    // After a moment the button works.
    b.answer(true);
    b.wait_titles(&["true true"]);
}

fn questions_can_be_stopped() {
    let server = Server::start(site);
    let b = Browser::start(&[server.url("/nag")]);
    let mut answered = 0;
    loop {
        assert!(wait_until(|| b.window.dialog().is_ready()));
        if b.window.dialog().click_stop() {
            break;
        }
        b.answer(true);
        answered += 1;
        assert!(answered < 6, "there is no way to stop it");
    }
    assert!(answered >= 2, "the button came too early");
    // The page goes on, also after a reload of its own, but the user sees nothing.
    let loads = server.requests("/nag").len();
    assert!(wait_until(|| {
        assert_eq!(b.window.dialog().texts(), None);
        server.requests("/nag").len() > loads + 1
    }));
    // Another site in the same tab may ask.
    b.type_address(&server.other_site_url("/twice"));
    assert!(wait_until(|| b.window.dialog().texts().is_some()));
    // If the user comes back, the first site gets another chance.
    b.type_address(&server.url("/nag"));
    let heading = format!("{} says", server.host());
    assert!(wait_until(|| b.window.dialog().texts().is_some_and(|(h, _)| h == heading)));
}

fn file_sheet_names_the_site() {
    let server = Server::start(site);
    let b = Browser::start(&[server.url("/upload?leave")]);
    b.wait_titles(&["upload"]);
    b.click_page("input");
    let message = wait_for("the file sheet", || b.window.file_sheet());
    assert!(message.contains(&server.host()), "{message:?}");
    // The page leaves. Its question must not stay behind, over another page.
    b.wait_titles(&[&server.url("")]);
    assert!(wait_until(|| b.window.file_sheet().is_none()), "the sheet is still open");
    // The next one works again, and closes with its tab.
    b.type_address(&server.url("/upload"));
    b.wait_titles(&["upload"]);
    b.click_page("input");
    wait_for("the next sheet", || b.window.file_sheet());
    b.shell.run(queen_app::shell::Command::NewTab);
    b.window.click_tab_close(0);
    assert!(wait_until(|| b.window.file_sheet().is_none()), "it is open without its page");
}

/// The list under the address bar shows titles that pages have chosen.
fn title_cannot_hide_a_suggested_site() {
    let (server, folder) = (Server::start(site), Folder::new("liar"));
    let host = long_host(&server);
    for width in [1000.0, 480.0] {
        let address = format!("http://{host}/liar");
        let b = Browser::start_in(Some(&folder.0), &[address], (width, 400.0));
        assert!(wait_until(|| b.window.tab_titles().concat().contains("bank.example")));
        b.wait_site(&host);
        assert!(b.press("l"));
        for letter in ["b", "a", "n", "k"] {
            b.plain_key(0, letter);
        }
        b.window.native().layoutIfNeeded();
        assert_eq!(b.window.native().frame().size.width, width, "a title made the window wider");
        let list = b.window.suggestions();
        assert_eq!(list.texts()[0], ["bank", "Search with DuckDuckGo", ""]);
        let (label, row) = list.host(1).expect("a suggestion");
        let text = label.stringValue().to_string();
        assert!(text.starts_with('…') && text.ends_with(&host[host.len() - 40..]), "{text}");
        assert_eq!(label.lineBreakMode(), NSLineBreakMode::ByTruncatingHead);
        let place = label.convertRect_toView(label.bounds(), Some(row));
        assert!(place.size.width > 60.0, "{place:?}");
        assert!(place.origin.x + place.size.width <= row.bounds().size.width, "{place:?}");
    }
}

/// A page fills a window that it opened. The user must not take it for a new tab.
fn page_cannot_use_our_start_view() {
    let server = Server::start(site);
    let b = Browser::start(&[server.url("/trick")]);
    b.wait_titles(&["trick"]);
    b.click_page("#fake");
    assert!(wait_until(|| b.window.tab_titles().len() == 2));
    let start = b.window.start_view();
    let never = || {
        assert!(start.view.isHidden() && !start.is_open());
        assert!(!b.window.toolbar().pill().isHidden());
        b.window.tab_titles()[1] == "slow"
    };
    assert!(wait_until(never));
}

fn private_windows_stay_private() {
    let server = Server::start(site);
    let b = Browser::start(&[server.other_site_url("/set")]);
    b.wait_titles(&["set"]);
    let private = || !b.window.toolbar().private().isHidden();
    let cookie = || {
        let before = server.requests("/what").len();
        b.type_address(&server.other_site_url("/what"));
        let request = wait_for("request", || server.requests("/what").into_iter().nth(before));
        request.header("Cookie").map(str::to_owned)
    };
    assert_eq!((private(), cookie().as_deref()), (false, Some("s=SECRET")));
    // A private tab does not know the normal cookies.
    assert!(b.press("N"));
    assert_eq!((private(), cookie()), (true, None));
    b.type_address(&server.other_site_url("/set"));
    b.wait_titles(&["opener false", "set"]);
    b.type_address(&server.url("/links"));
    b.wait_titles(&["opener false", "links"]);
    // A window of its page shares its cookies, and is marked.
    b.click_page("#link");
    b.wait_titles(&["opener false", "links", "opener false"]);
    assert_eq!((private(), cookie().as_deref()), (true, Some("s=SECRET")));
    // With the last private tab, everything is gone.
    b.window.click_tab_close(2);
    b.window.click_tab_close(1);
    assert!(!private());
    assert!(b.press("N"));
    assert_eq!((private(), cookie()), (true, None));
}

/// A page could wait until the user moves the pointer to "Allow video calls on this site",
/// and then bring another site to this place.
fn page_cannot_swap_the_site_of_a_switch() {
    let server = Server::start(site);
    let b = Browser::start(&[server.url("/links")]);
    b.wait_titles(&["links"]);
    b.wait_site(&server.host());
    b.window.click(ToolbarButton::Shield);
    let panel = || b.window.shield().texts();
    assert!(panel().is_some_and(|[site, ..]| site == server.host()));
    b.click_page("#same");
    assert!(wait_until(|| panel().is_none()));
    let closed = || {
        assert_eq!(panel(), None);
        b.window.site_text().contains("localhost")
    };
    assert!(wait_until(closed), "the other site is there");
}

/// The bar lies over the page. Keys and scripts of the page must not get into it, and the
/// page must not cover it.
fn page_cannot_reach_the_find_bar() {
    let server = Server::start(site);
    let b = Browser::start(&[server.url("/hold")]);
    b.wait_titles(&["hold"]);
    assert!(b.press("f"));
    let bar = b.window.find_bar();
    assert_eq!(bar.text().map(|(text, _)| text).as_deref(), Some(""));
    assert!(bar.field.currentEditor().is_some(), "the cursor is in the bar");
    b.plain_key(0, "x");
    pump_for(Duration::from_millis(200));
    assert_eq!(bar.text().map(|(text, _)| text).as_deref(), Some("x"));
    // The pointer reaches the bar and not the page behind it.
    b.window.native().layoutIfNeeded();
    let area = bar.view.convertRect_toView(bar.view.bounds(), None);
    let corner = NSPoint::new(area.origin.x + 3.0, area.origin.y + area.size.height / 2.0);
    let hit = b.window.native().contentView().expect("content").hitTest(corner);
    assert!(hit.is_some_and(|view| view.isDescendantOf(&bar.view)));
}

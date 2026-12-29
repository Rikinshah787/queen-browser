// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Opens every site of a list in our own browser and saves pictures to look at.
//!
//!     cargo run --release --example site_run -- sites.txt target/site-run [seconds]
//!
//! The list has a name and an address on each line. Each site gets its own
//! temporary session. Pictures can show where you are, so keep them private.

use std::cell::RefCell;
use std::path::Path;
use std::process::ExitCode;
use std::rc::Rc;
use std::time::{Duration, Instant};

use objc2::MainThreadMarker;
use objc2::rc::autoreleasepool;
use objc2_app_kit::{NSApplication, NSApplicationActivationPolicy};
use queen_app::settings::Settings;
use queen_app::shell::Shell;
use queen_app::window::{BrowserWindow, Commands};
use queen_engine::{Engine, Image, SessionKind, WebAddress};
use queen_engine_webkit::WebKitEngine;
use queen_testkit::{pump_for, wait_until};

fn main() -> ExitCode {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let [list, folder, rest @ ..] = &args[..] else {
        eprintln!("usage: site_run LIST FOLDER [SECONDS]");
        return ExitCode::from(2);
    };
    let settle = rest.first().and_then(|s| s.parse().ok()).unwrap_or(8);
    let list = std::fs::read_to_string(list).expect("read the list");
    std::fs::create_dir_all(folder).expect("make the folder");
    let mtm = MainThreadMarker::new().expect("main thread");
    NSApplication::sharedApplication(mtm)
        .setActivationPolicy(NSApplicationActivationPolicy::Accessory);

    println!("name\tseconds\tstate\thost\ttitle\tmessage\tpictures");
    for line in list.lines() {
        let Some((name, address)) = line.split_once(' ') else { continue };
        let Ok(address) = WebAddress::parse(address.trim()) else { continue };
        autoreleasepool(|_| {
            println!("{name}\t{}", visit(&address, settle, &Path::new(folder).join(name), mtm));
        });
    }
    ExitCode::SUCCESS
}

fn visit(address: &WebAddress, settle: u64, file: &Path, mtm: MainThreadMarker) -> String {
    let engine = Rc::new(WebKitEngine::new(mtm));
    let session = engine.open_session(SessionKind::Temporary).expect("session");
    let commands = Commands::default();
    let window = BrowserWindow::new(engine.clone(), commands.clone(), None, || {}, mtm);
    let shell = Shell::new(engine.clone(), window.clone(), session, Settings::default());
    commands.connect(&shell);
    window.open_behind();

    let start = Instant::now();
    shell.start(std::slice::from_ref(address), None);
    let page = window.active_page().expect("a tab");
    // Some sites never stop loading. The pictures show what a person would see by then.
    let done = || engine.page_state(page).is_ok_and(|s| s.address.is_some() && !s.loading);
    let loaded = wait_until(done) || wait_until(done) || wait_until(done);
    let seconds = start.elapsed().as_secs_f64();
    pump_for(Duration::from_secs(settle));

    let slot: Rc<RefCell<Option<Image>>> = Rc::default();
    let (put, finished) = (slot.clone(), Rc::new(RefCell::new(false)));
    let flag = finished.clone();
    engine.screenshot(
        page,
        None,
        Duration::from_secs(9),
        Box::new(move |image| {
            *put.borrow_mut() = image.ok();
            *flag.borrow_mut() = true;
        }),
    );
    wait_until(|| *finished.borrow());
    let page_picture = slot.borrow_mut().take();
    let pictures = [("page", page_picture), ("window", window.picture())];
    let saved = pictures.iter().filter(|(kind, image)| {
        let path = file.with_extension(format!("{kind}.png"));
        image.as_ref().is_some_and(|image| std::fs::write(path, &image.png).is_ok())
    });
    let saved = saved.count();

    let result = format!(
        "{seconds:.1}\t{}\t{}\t{}\t{}\t{saved}",
        if loaded { "loaded" } else { "still loading" },
        window.site_text(),
        window.tab_titles().join(" | "),
        window.message_text().unwrap_or_default(),
    );
    window.native().close();
    result
}

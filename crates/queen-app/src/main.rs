// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Starts the browser.

#![forbid(unsafe_code)]

use std::process::ExitCode;
use std::rc::Rc;
use std::time::Duration;

use objc2::MainThreadMarker;
use objc2_app_kit::{NSApplication, NSApplicationActivationPolicy};
use queen_app::assistant::{Assistant, mac_model};
use queen_app::brand;
use queen_app::cli::{self, Options, Parsed};
use queen_app::profile::Profile;
use queen_app::settings::{self, Settings};
use queen_app::shell::{Command, Shell};
use queen_app::window::{BrowserWindow, Commands, install_menu, quit};
use queen_app::{headless, mcp};
use queen_engine::{Engine, SessionKind, WebAddress};
use queen_engine_webkit::native::{after, on_open_link, on_terminate_signal};

fn main() -> ExitCode {
    let options = match cli::parse(std::env::args().skip(1)) {
        Ok(Parsed::Run(options)) => options,
        Ok(Parsed::Help) => {
            print!("{}", cli::HELP);
            return ExitCode::SUCCESS;
        }
        Ok(Parsed::Version) => {
            println!("{} {}", brand::DISPLAY_NAME, env!("CARGO_PKG_VERSION"));
            return ExitCode::SUCCESS;
        }
        Err(problem) => {
            eprintln!("{problem}\nUse --help to see the options.");
            return ExitCode::from(2);
        }
    };
    match run(options) {
        Ok(()) => ExitCode::SUCCESS,
        Err(problem) => {
            eprintln!("The browser could not start: {problem}");
            ExitCode::FAILURE
        }
    }
}

fn run(options: Options) -> Result<(), String> {
    let mtm = MainThreadMarker::new().ok_or("not on the main thread")?;
    // Before anything starts a thread, so that every thread leaves the signal to us.
    on_terminate_signal(move || quit(mtm)).map_err(|e| e.to_string())?;

    let app = NSApplication::sharedApplication(mtm);
    if options.headless || options.mcp {
        // No Dock icon and no menu. `Prohibited` would hide all windows of an app: its pages
        // would count as hidden, and their pictures would not move.
        app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);
        if options.mcp {
            mcp::start(options, mtm)?
        } else {
            headless::start(options, mtm)?
        }
        app.run();
        return Ok(());
    }
    app.setActivationPolicy(NSApplicationActivationPolicy::Regular);

    let folder = settings::folder(&brand::bundle_id());
    let (settings, mut notes) = match &folder {
        Some(folder) => Settings::load(&folder.join("settings.conf")),
        None => Default::default(),
    };
    let profile = match &folder {
        Some(folder) if !options.temporary_session => Profile::normal(folder),
        _ => Profile::temporary(None),
    };
    notes.extend(profile.note.clone());

    let engine = options.engine(mtm)?;
    let session = engine.open_session(profile.kind.clone()).map_err(|e| e.to_string())?;
    let commands = Commands::default();
    install_menu(&commands, mtm);
    // Closing the only window ends the program.
    let window = BrowserWindow::new(
        engine.clone(),
        commands.clone(),
        options.window_size,
        move || quit(mtm),
        mtm,
    );
    let search = settings.search.clone();
    let search = Rc::new(move |words: &str| search.address(words).ok());
    let _assistant = Assistant::new(engine.clone(), window.clone(), mac_model(mtm), search, mtm);
    let shell = Shell::new(engine, window.clone(), session, settings);
    commands.connect(&shell);
    let open = move |link: String| {
        if let Ok(address) = WebAddress::parse(&link) {
            commands.send(Command::OpenLink(address));
        }
    };
    on_open_link(open, mtm);
    if let (Some(folder), SessionKind::Named(_)) = (&folder, &profile.kind) {
        let downloads = std::env::home_dir().map(|home| home.join("Downloads"));
        notes.extend(shell.keep_in(folder, downloads));
        if options.window_size.is_none() {
            window.remember_place();
        }
    }

    // First the page and then the window: WebKit starts its programs while macOS draws, and
    // the window is laid out only once.
    shell.start(&options.addresses, (!notes.is_empty()).then(|| notes.join(" ")));
    window.open();
    app.activate();
    if options.report_ready {
        after(Duration::ZERO, move || report_ready(window));
    }
    app.run();
    Ok(())
}

/// One line on standard output for the benchmark harness. It holds no addresses.
fn report_ready(window: Rc<BrowserWindow>) {
    if window.is_ready() {
        println!("{{\"event\":\"window-ready\"}}");
    } else {
        after(Duration::from_millis(5), move || report_ready(window));
    }
}

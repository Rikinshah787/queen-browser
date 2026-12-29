// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Takes pictures of our own window. All sites in them are invented and come from a
//! server on this Mac.
//!
//!     cargo run --release --example pictures -- target/pictures

use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, Instant};

use objc2::rc::Retained;
use objc2::{DowncastTarget, MainThreadMarker, MainThreadOnly};
use objc2_app_kit::{
    NSAppearance, NSAppearanceCustomization, NSApplication, NSApplicationActivationPolicy,
    NSAutoresizingMaskOptions, NSBox, NSBoxType, NSButton, NSColor, NSSwitch, NSTextField, NSView,
    NSWindowButton,
};
use objc2_foundation::{NSPoint, NSRect, NSSize, NSString};
use queen_app::assistant::{Assistant, mac_model};
use queen_app::library::Library;
use queen_app::settings::Settings;
use queen_app::shell::{Command, Shell, Site, ViewModel, Window};
use queen_app::window::{BrowserWindow, Commands};
use queen_engine::{SessionKind, WebAddress};
use queen_engine_webkit::WebKitEngine;
use queen_engine_webkit::native::color;
use queen_testkit::{Request, Response, Server, pump_for, wait_until};

const ARTICLE: &str = include_str!("pictures.html");
const TITLE: &str = "The balcony garden that waters itself";
const ADDRESS: &str = "https://garden.example/water/balcony";
const SITES: [(&str, &str); 6] = [
    ("garden", "Garden Notes"),
    ("nightsky", "Night Sky"),
    ("lakes", "Lake Maps"),
    ("recipes", "Easy Recipes"),
    ("birds", "Bird Calls"),
    ("bikes", "Bike Repair"),
];
const TRACKERS: [&str; 5] = [
    "ads.banner-wall.example",
    "count.page-meter.example",
    "id.follow-me.example",
    "pixel.shop-signal.example",
    "tags.click-map.example",
];

fn site(request: &Request) -> Response {
    let host = request.header("Host").unwrap_or_default();
    if host.starts_with("garden") {
        return Response::html(ARTICLE);
    }
    let title = SITES.iter().find(|(name, _)| host.starts_with(name)).map_or("", |(_, t)| *t);
    Response::html(format!("<title>{title}</title><h1>{title}</h1>"))
}

struct Studio {
    window: Rc<BrowserWindow>,
    shell: Rc<Shell>,
    folder: PathBuf,
}

impl Studio {
    fn run(&self, command: Command) {
        self.shell.run(command);
        pump_for(Duration::from_millis(500));
    }

    fn open(&self, address: &str, title: &str) {
        self.run(Command::SubmitAddress(address.into()));
        let shown = || self.window.tab_titles().iter().any(|t| t == title);
        assert!(wait_until(shown), "{title} did not open");
    }

    /// Saves one picture in the light and one in the dark look of macOS.
    fn take(&self, name: &str) {
        self.take_with(name, |_| {});
    }

    /// Shows something that the server on this Mac cannot give.
    fn show_with(&self, change: impl Fn(&mut ViewModel)) {
        let mut view = self.window.shown();
        change(&mut view);
        self.window.show(&view);
        pump_for(Duration::from_millis(250));
    }

    /// The same as `take`, but with such a change.
    fn take_with(&self, name: &str, change: impl Fn(&mut ViewModel)) {
        for (look, end) in [("NSAppearanceNameAqua", "light"), ("NSAppearanceNameDarkAqua", "dark")]
        {
            let look = NSAppearance::appearanceNamed(&NSString::from_str(look));
            self.window.native().setAppearance(look.as_deref());
            pump_for(Duration::from_millis(500));
            self.show_with(&change);
            let picture = self.window.picture().expect("a picture");
            let file = self.folder.join(format!("{name}-{end}.png"));
            std::fs::write(&file, &picture.png).expect("save the picture");
            println!("{} {} x {}", file.display(), picture.width, picture.height);
        }
    }

    fn time(&self, what: &str) {
        let start = Instant::now();
        for _ in 0..20 {
            assert!(self.window.picture().is_some());
        }
        println!("{:.1} ms for each picture of {what}", start.elapsed().as_secs_f64() * 50.0);
    }
}

/// The server on this Mac has no certificate and an ugly port number. In the pictures,
/// the sites therefore have invented names.
fn invent_names(view: &mut ViewModel) {
    view.message = None;
    for tab in &mut view.tabs {
        let name = tab.host.as_deref().and_then(|host| host.split_once(".localhost"));
        if let Some((name, _)) = name {
            tab.host = Some(format!("{name}.example"));
        }
    }
    // The names of these trackers are invented, too: a real one would be a real request.
    view.blocked_total = TRACKERS.len();
}

fn invent_address(view: &mut ViewModel) {
    invent_names(view);
    view.site = Some(Site { host: "garden.example".into(), encrypted: true });
    view.address = ADDRESS.into();
    view.blocked = TRACKERS.map(String::from).to_vec();
    let list = view.suggestions.iter_mut().flat_map(|suggestions| &mut suggestions.list);
    for entry in list.filter(|entry| entry.title == TITLE) {
        entry.address = WebAddress::parse(ADDRESS).expect("address");
    }
}

/// The same for the texts of the assistant.
fn invent_texts(view: &NSView, local: &str) {
    if let Some(label) = view.downcast_ref::<NSTextField>() {
        let text = label.stringValue().to_string().replace(local, ADDRESS);
        label.setStringValue(&NSString::from_str(&text));
    }
    view.subviews().iter().for_each(|view| invent_texts(&view, local));
}

/// macOS paints the buttons of the window and the switches gray, because the window is not
/// in front. We must not take the keyboard from the user, so we paint over them what macOS
/// shows in front.
fn paint(window: &BrowserWindow, place: NSRect, color: &NSColor) -> Retained<NSBox> {
    let shape = NSBox::new(window.native().mtm());
    shape.setBoxType(NSBoxType::Custom);
    shape.setCornerRadius(place.size.height / 2.0);
    shape.setBorderWidth(0.0);
    shape.setFillColor(color);
    shape.setFrame(place);
    shape.setAutoresizingMask(NSAutoresizingMaskOptions::ViewMinYMargin);
    window.native().contentView().expect("content").addSubview(&shape);
    shape
}

fn paint_window_buttons(window: &BrowserWindow) {
    for (button, red, green, blue) in [
        (NSWindowButton::CloseButton, 1.0, 0.373, 0.341),
        (NSWindowButton::MiniaturizeButton, 0.996, 0.737, 0.18),
        (NSWindowButton::ZoomButton, 0.157, 0.784, 0.251),
    ] {
        let button = window.native().standardWindowButton(button).expect("button");
        button.setHidden(true);
        let place = button.convertRect_toView(button.bounds(), None);
        paint(window, place, &NSColor::colorWithSRGBRed_green_blue_alpha(red, green, blue, 1.0));
    }
}

/// The switch that is on.
fn paint_switch(window: &BrowserWindow) -> [Retained<NSBox>; 2] {
    let switch = first::<NSSwitch>(&window.shield().view).expect("a switch");
    let place = switch.convertRect_toView(switch.bounds(), None);
    let right = place.origin.x + place.size.width;
    let middle = place.origin.y + place.size.height / 2.0;
    let part = |margin, width, height: f64| {
        let corner = NSPoint::new(right - margin - width, middle - height / 2.0);
        NSRect::new(corner, NSSize::new(width, height))
    };
    let track = paint(window, part(0.0, place.size.width, 20.0), &NSColor::systemBlueColor());
    [track, paint(window, part(2.0, 26.0, 16.0), &NSColor::whiteColor())]
}

/// The button of the assistant.
fn paint_ask(window: &BrowserWindow, panel: &NSView) -> Retained<NSBox> {
    let button = first::<NSButton>(panel).expect("a button");
    let place = button.convertRect_toView(button.alignmentRectForFrame(button.bounds()), None);
    let shape = paint(window, place, &color(0xB8_1D27, 0xB8_1D27));
    shape.setCornerRadius(6.0);
    shape.setContentViewMargins(NSSize::ZERO);
    let title = NSTextField::labelWithString(&button.title(), window.native().mtm());
    title.setTextColor(Some(&NSColor::whiteColor()));
    title.sizeToFit();
    let (inner, outer) = (title.frame().size, place.size);
    let middle = |inner: f64, outer: f64| (outer - inner) / 2.0;
    title.setFrameOrigin(NSPoint::new(
        middle(inner.width, outer.width),
        middle(inner.height, outer.height),
    ));
    shape.addSubview(&title);
    shape
}

fn first<T: DowncastTarget>(view: &NSView) -> Option<Retained<T>> {
    let views = view.subviews();
    views.iter().find_map(|view| view.clone().downcast().ok().or_else(|| first(&view)))
}

fn main() {
    let folder = std::env::args().nth(1).unwrap_or_else(|| "target/pictures".into());
    let folder = PathBuf::from(folder);
    // A new folder each time, because the browser reads what is in it.
    let data = std::env::temp_dir().join(format!("queen-pictures-{}", std::process::id()));
    for folder in [&folder, &data] {
        std::fs::create_dir_all(folder).expect("make the folder");
    }
    let mtm = MainThreadMarker::new().expect("main thread");
    NSApplication::sharedApplication(mtm)
        .setActivationPolicy(NSApplicationActivationPolicy::Accessory);
    let server = Server::start(site);
    let address =
        |name| server.other_site_url("/").replace("localhost", &format!("{name}.localhost"));
    invent_bookmarks(&data);

    let engine = Rc::new(WebKitEngine::new(mtm));
    assert!(engine.wait_for_trackers(), "no list of trackers");
    let session = queen_engine::Engine::open_session(&*engine, SessionKind::Temporary);
    let commands = Commands::default();
    let size = Some((1180.0, 760.0));
    let window = BrowserWindow::new(engine.clone(), commands.clone(), size, || {}, mtm);
    let session = session.expect("session");
    let shell = Shell::new(engine.clone(), window.clone(), session, Settings::default());
    commands.connect(&shell);
    let assistant = Assistant::new(engine, window.clone(), mac_model(mtm), Rc::new(|_| None), mtm);
    assert!(shell.keep_in(&data, None).is_empty());
    window.open_behind();
    paint_window_buttons(&window);
    shell.start(&[], None);
    let studio = Studio { window, shell, folder };

    studio.take_with("start", invent_names);
    studio.open(&address("garden"), TITLE);
    studio.take("page-not-secure");
    studio.take_with("page", invent_address);
    studio.time("a page");
    studio.run(Command::ToggleShield);
    studio.show_with(invent_address);
    let switch = paint_switch(&studio.window);
    studio.take_with("shield", invent_address);
    switch.iter().for_each(|part| part.removeFromSuperview());
    studio.run(Command::CloseShield);
    studio.run(Command::ToggleAssistant);
    studio.take_with("assistant-new", invent_address);
    // This answer is a real one, by the model of macOS.
    assistant.panel.type_and_ask("What do I need for this?");
    let is_done = || !assistant.panel.is_busy();
    assert!((0..6).any(|_| wait_until(is_done)), "no answer");
    println!("{:#?}", assistant.panel.texts());
    invent_texts(&assistant.panel.view, &address("garden"));
    let button = paint_ask(&studio.window, &assistant.panel.view);
    studio.take_with("assistant", invent_address);
    button.removeFromSuperview();
    studio.run(Command::ToggleAssistant);
    studio.run(Command::Find);
    studio.run(Command::FindText("bottle".into()));
    studio.take_with("find", invent_address);
    studio.run(Command::CloseFind);
    for (name, title) in &SITES[1..] {
        studio.run(Command::NewTab);
        studio.open(&address(name), title);
    }
    studio.run(Command::NextTab);
    studio.take_with("tabs", invent_address);
    studio.run(Command::FocusAddress);
    studio.run(Command::TypeAddress("ga".into()));
    studio.take_with("suggestions", invent_address);
    studio.run(Command::NewPrivateTab);
    studio.take_with("private", invent_names);
    studio.open(&address("garden"), TITLE);
    studio.take_with("private-page", invent_address);
    studio.run(Command::SubmitAddress("http://garden.localhost:9/".into()));
    studio.take("message");
    studio.run(Command::CloseActiveTab);
    studio.run(Command::NextTab);
    studio.window.native().setContentSize(NSSize::new(480.0, 420.0));
    studio.take_with("small", invent_address);
    studio.time("the smallest window");
    studio.window.native().close();
}

fn invent_bookmarks(folder: &Path) {
    let mut library = Library::open(folder, 1).expect("open the bookmarks");
    for (name, title) in SITES {
        let address = WebAddress::parse(&format!("https://{name}.example/")).expect("address");
        library.toggle_bookmark(&address, title, 1).expect("save the bookmark");
    }
}

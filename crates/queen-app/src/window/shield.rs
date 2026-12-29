// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The panel with the protections of the site on screen.

use objc2::MainThreadMarker;
use objc2::rc::{Retained, Weak};
use objc2_app_kit::{
    NSAccessibility, NSBezelStyle, NSBox, NSButton, NSControlSize, NSControlStateValueOff,
    NSControlStateValueOn, NSFont, NSLineBreakMode, NSSwitch, NSTextField, NSView,
};
use objc2_foundation::NSString;
use queen_engine_webkit::native::{click, on_action};

use super::{Commands, layout, palette};
use crate::shell::{Command, ViewModel, short_host};

const WIDTH: f64 = 310.0;
const MAX_HOSTS: usize = 8;

pub struct ShieldPanel {
    pub view: Retained<NSBox>,
    /// Covers the page area behind the panel. A click there closes the panel.
    outside: Retained<NSButton>,
    site: Retained<NSTextField>,
    connection: Retained<NSTextField>,
    count: Retained<NSTextField>,
    hosts: Retained<NSTextField>,
    copy: Retained<NSButton>,
    pub trackers: Retained<NSSwitch>,
    calls: Retained<NSSwitch>,
}

impl ShieldPanel {
    /// Lies at the top right of the page area, under the shield.
    pub fn new(content: &NSView, commands: &Commands, mtm: MainThreadMarker) -> Self {
        let site = layout::label(14.0, mtm);
        site.setFont(Some(&NSFont::systemFontOfSize_weight(14.0, 0.3)));
        // The end of a long host says who owns the site.
        site.setLineBreakMode(NSLineBreakMode::ByTruncatingHead);
        let connection = layout::label(12.0, mtm);
        let count = layout::label(13.0, mtm);
        let hosts = layout::label(12.0, mtm);
        hosts.setTextColor(Some(&palette::quiet()));
        hosts.setLineBreakMode(NSLineBreakMode::ByCharWrapping);
        hosts.setMaximumNumberOfLines(0);
        let copy = NSButton::new(mtm);
        copy.setBezelStyle(NSBezelStyle::Push);
        copy.setTitle(&NSString::from_str("Copy as Picture"));
        let send = commands.clone();
        on_action(&copy, move || send.send(Command::CopyBlocked));
        let (trackers, first) =
            switch("Block trackers on this site", commands, mtm, |on| Command::AllowTrackers(!on));
        let (calls, second) =
            switch("Allow video calls on this site", commands, mtm, Command::AllowCalls);

        let (above, below) = (layout::line(mtm), layout::line(mtm));
        layout::height(&above, 1.0);
        layout::height(&below, 1.0);
        let views: [&NSView; 9] =
            [&site, &connection, &above, &count, &hosts, &copy, &below, &first, &second];
        for label in [&site, &connection, &count, &hosts] {
            layout::resist(label, 1.0, 750.0);
        }
        let rows = layout::rows(&views, mtm);
        rows.setSpacing(10.0);
        rows.setCustomSpacing_afterView(3.0, &site);
        rows.setCustomSpacing_afterView(4.0, &count);
        let inside = NSView::new(mtm);
        inside.addSubview(&rows);
        layout::fill(&rows, &inside, 16.0, 14.0);

        let outside = NSButton::new(mtm);
        outside.setTransparent(true);
        outside.setTitle(&NSString::from_str("Close the panel"));
        outside.setKeyEquivalent(&NSString::from_str("\u{1b}"));
        let close = commands.clone();
        on_action(&outside, move || close.send(Command::CloseShield));
        content.addSubview(&outside);
        layout::fill(&outside, content, 0.0, 0.0);
        let view = layout::card(&inside, mtm);
        layout::width(&view, WIDTH);
        layout::pin_top_right(&view, content);
        let panel = Self { view, outside, site, connection, count, hosts, copy, trackers, calls };
        panel.show(&ViewModel::default());
        panel
    }

    pub fn show(&self, view: &ViewModel) {
        let site = view.site.as_ref().filter(|_| view.shield);
        self.view.setHidden(site.is_none());
        self.outside.setHidden(site.is_none());
        let Some(site) = site else { return };
        layout::set_text(&self.site, &short_host(&site.host));
        let (text, color) = if site.encrypted {
            ("The connection is encrypted.", palette::quiet())
        } else {
            ("Not secure: others can read and change this page.", palette::warning())
        };
        layout::set_text(&self.connection, text);
        self.connection.setTextColor(Some(&color));

        let count = view.blocked.len();
        let mut hosts: Vec<_> =
            view.blocked.iter().take(MAX_HOSTS).map(|host| short_host(host)).collect();
        if count > MAX_HOSTS {
            hosts.push(format!("and {} more", count - MAX_HOSTS));
        }
        let mut text = match count {
            _ if view.trackers_allowed => "Trackers are allowed on this site.".to_owned(),
            0 => "No trackers blocked on this page.".to_owned(),
            1 => "1 tracker blocked on this page:".to_owned(),
            many => format!("{many} trackers blocked on this page:"),
        };
        if let Some([what, why]) = view.no_blocking() {
            (text, hosts) = (what.to_owned(), vec![why.to_owned()]);
        }
        self.count.setStringValue(&NSString::from_str(&text));
        self.hosts.setHidden(hosts.is_empty());
        self.copy.setHidden(view.blocked.is_empty());
        self.hosts.setStringValue(&NSString::from_str(&hosts.join("\n")));

        let state = |on| if on { NSControlStateValueOn } else { NSControlStateValueOff };
        let blocks = view.no_blocking().is_none();
        self.trackers.setEnabled(blocks);
        self.trackers.setState(state(blocks && !view.trackers_allowed));
        self.calls.setState(state(view.calls_allowed));
    }

    /// The site, the connection, how many trackers and which ones. Nothing if the panel is
    /// closed.
    pub fn texts(&self) -> Option<[String; 4]> {
        let texts = [&self.site, &self.connection, &self.count, &self.hosts];
        let open = !self.view.isHidden();
        open.then(|| texts.map(|label| label.stringValue().to_string()))
    }

    /// If trackers are blocked, and if video calls are allowed.
    pub fn switches(&self) -> (bool, bool) {
        let on = |switch: &NSSwitch| switch.state() == NSControlStateValueOn;
        (on(&self.trackers), on(&self.calls))
    }

    /// Only if there is something to copy.
    pub fn click_copy(&self) -> bool {
        let shown = !self.copy.isHidden();
        shown.then(|| click(&self.copy)).is_some()
    }

    pub fn click_trackers(&self) {
        click(&self.trackers);
    }

    pub fn click_calls(&self) {
        click(&self.calls);
    }
}

/// A switch, and the row with its name. `command` gets the new state.
fn switch(
    name: &str,
    commands: &Commands,
    mtm: MainThreadMarker,
    command: impl Fn(bool) -> Command + 'static,
) -> (Retained<NSSwitch>, super::Stack) {
    let label = layout::label(13.0, mtm);
    label.setStringValue(&NSString::from_str(name));
    let switch = NSSwitch::new(mtm);
    switch.setControlSize(NSControlSize::Small);
    switch.setAccessibilityLabel(Some(&NSString::from_str(name)));
    // The switch is the owner of this closure, so it holds only a weak reference.
    let (weak, commands) = (Weak::from_retained(&switch), commands.clone());
    on_action(&switch, move || {
        if let Some(switch) = weak.load() {
            commands.send(command(switch.state() == NSControlStateValueOn));
        }
    });
    let row = layout::row(&[&label, &layout::gap(mtm), &switch], 8.0, mtm);
    (switch, row)
}

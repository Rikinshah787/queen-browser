// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A picture of what we blocked on a page, for users who want to show it to others.

use objc2::MainThreadMarker;
use objc2_app_kit::{NSBox, NSColor, NSFont, NSImageView, NSLineBreakMode, NSView};
use objc2_foundation::{NSPoint, NSRect, NSSize, NSString};
use queen_engine::Image;
use queen_engine_webkit::native::{color, serif, view_to_png};

use super::{layout, palette};

const SIZE: NSSize = NSSize::new(1200.0, 675.0);
const ROWS: usize = 12;

pub fn picture(site: &str, trackers: &[String], mtm: MainThreadMarker) -> Option<Image> {
    let [red, white, pale, ink] =
        [0xA8_1922, 0xFF_FFFF, 0xF6_D9DB, 0x1D_2128].map(|rgb| color(rgb, rgb));
    let area = |x, top, width, height| {
        NSRect::new(NSPoint::new(x, SIZE.height - top - height), NSSize::new(width, height))
    };
    let sheet = |color: &NSColor, radius, area| {
        let sheet = NSBox::new(mtm);
        layout::surface(&sheet, &NSView::new(mtm), color, radius);
        sheet.setFrame(area);
        sheet
    };
    let picture = sheet(&red, 0.0, NSRect::new(NSPoint::ZERO, SIZE));
    let write = |text: &str, font: &NSFont, color: &NSColor, area| {
        let label = layout::label(0.0, mtm);
        label.setStringValue(&NSString::from_str(text));
        label.setFont(Some(font));
        label.setTextColor(Some(color));
        label.setMaximumNumberOfLines(0);
        label.setLineBreakMode(NSLineBreakMode::ByWordWrapping);
        label.setFrame(area);
        picture.addSubview(&label);
    };

    let crown = NSImageView::imageViewWithImage(&palette::crown(44.0, &white), mtm);
    crown.setFrame(area(64.0, 56.0, 44.0, 44.0));
    picture.addSubview(&crown);
    write(
        "Queen Browser",
        &NSFont::systemFontOfSize_weight(30.0, 0.3),
        &white,
        area(122.0, 58.0, 400.0, 40.0),
    );
    let count = match trackers.len() {
        1 => "1 tracker".to_owned(),
        many => format!("{many} trackers"),
    };
    let size = if site.len() > 20 { 46.0 } else { 62.0 };
    let words = format!("{site} wanted to load {count}.\nMy browser said no.");
    write(&words, &serif(size, 0.4), &white, area(62.0, 146.0, 610.0, 390.0));
    let words = "Open source, for Mac:\ngithub.com/Rikinshah787/queen-browser";
    write(words, &NSFont::systemFontOfSize(24.0), &pale, area(62.0, 556.0, 610.0, 70.0));

    let rest = trackers.len().saturating_sub(ROWS);
    let last = (rest > 0).then(|| format!("and {} more", rest + 1));
    let shown = if rest > 0 { ROWS - 1 } else { ROWS };
    let names = trackers.iter().take(shown).map(|name| format!("✕  {name}")).chain(last);
    let names: Vec<_> = names.collect();
    let height = 36.0 + names.len() as f64 * 44.5;
    picture.addSubview(&sheet(&white, 20.0, area(720.0, 48.0, 416.0, height)));
    for (row, name) in names.iter().enumerate() {
        let area = area(746.0, 72.0 + row as f64 * 44.5, 364.0, 32.0);
        write(name, &NSFont::systemFontOfSize(23.0), &ink, area);
    }
    view_to_png(&picture)
}

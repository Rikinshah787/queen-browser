// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Our own colours and pictures. Everything else uses those of macOS.

use std::cell::RefCell;
use std::collections::HashMap;

use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::Bool;
use objc2_app_kit::{NSBezierPath, NSColor, NSImage, NSImageSymbolConfiguration};
use objc2_foundation::{NSArray, NSPoint, NSRect, NSSize, NSString};
use queen_engine_webkit::native::{HoverBox, color, looks_dark};

/// Only for "Ask", the crown and the ring around the address that the user types.
pub fn crown_red() -> Retained<NSColor> {
    color(0xB8_1D27, 0xFF_6B70)
}

/// For "Not secure" and "Site not confirmed". The orange of macOS is too light to read on
/// white.
pub fn warning() -> Retained<NSColor> {
    color(0xB3_5300, 0xFF_9F0A)
}

/// For words and signs that are less important. The gray of macOS is too pale to read well on
/// white.
pub fn quiet() -> Retained<NSColor> {
    color(0x5A_616E, 0xB8_BEC9)
}

/// The mark of a private tab stands out: dark on light, and light on dark.
pub fn mark() -> Retained<NSColor> {
    color(0x3A_3F4A, 0xD7_DBE3)
}

/// What is written on that mark.
pub fn on_mark() -> Retained<NSColor> {
    color(0xFF_FFFF, 0x1D_2128)
}

/// Behind the tabs, the toolbar and the start view.
pub fn ground() -> Retained<NSColor> {
    color(0xEC_EFF2, 0x1D_2128)
}

/// What lies on the ground: the active tab, the address, lists and small bars.
pub fn raised() -> Retained<NSColor> {
    color(0xFF_FFFF, 0x34_3A44)
}

/// Under the pointer.
pub fn light() -> Retained<NSColor> {
    NSColor::quaternarySystemFillColor()
}

/// Shows that the pointer is over something that can be clicked.
pub fn light_up(frame: &HoverBox, inside: bool) {
    let color = if inside { light() } else { NSColor::clearColor() };
    frame.setFillColor(&color);
}

/// Our crown. Only our own controls and our start view have it.
pub fn crown(size: f64, color: &Retained<NSColor>) -> Retained<NSImage> {
    /// In a square of 32 points, counted from the top left.
    const CORNERS: [(f64, f64); 7] = [
        (3.0, 9.0),
        (10.0, 15.0),
        (16.0, 5.0),
        (22.0, 15.0),
        (29.0, 9.0),
        (26.0, 26.0),
        (6.0, 26.0),
    ];
    let color = color.clone();
    image(size, move |area| {
        let path = NSBezierPath::bezierPath();
        for (index, (x, y)) in CORNERS.into_iter().enumerate() {
            let corner = NSPoint::new(area.origin.x + x * size / 32.0, y * size / 32.0);
            if index == 0 { path.moveToPoint(corner) } else { path.lineToPoint(corner) }
        }
        color.setFill();
        path.fill();
    })
}

/// A picture that comes with macOS. `name` is what VoiceOver reads.
pub fn symbol(symbol: &str, name: &str) -> Option<Retained<NSImage>> {
    NSImage::imageWithSystemSymbolName_accessibilityDescription(
        &NSString::from_str(symbol),
        Some(&NSString::from_str(name)),
    )
}

/// The same for a button with a shape, which would paint it in a gray that is too pale.
pub fn button_symbol(name: &str, meaning: &str) -> Option<Retained<NSImage>> {
    let look = NSImageSymbolConfiguration::configurationWithHierarchicalColor(&quiet());
    symbol(name, meaning)?.imageWithSymbolConfiguration(&look)
}

/// The same in another size. A weight of 0 is the normal one.
pub fn symbol_of(name: &str, meaning: &str, size: f64, weight: f64) -> Option<Retained<NSImage>> {
    let look = NSImageSymbolConfiguration::configurationWithPointSize_weight(size, weight);
    symbol(name, meaning)?.imageWithSymbolConfiguration(&look)
}

/// White letters are easy to read on all of these.
const TILES: [u32; 8] =
    [0x3B_6EA8, 0x2F_855A, 0x9C_4F96, 0xA8_5A1C, 0x2C_7A7B, 0x5A_67B8, 0xA8_476A, 0x5F_6B7A];

thread_local! {
    /// The icons of the sites that were open since the start.
    static ICONS: RefCell<HashMap<String, Retained<NSImage>>> = RefCell::default();
}

pub fn keep_icon(host: &str, icon: Retained<NSImage>) {
    ICONS.with_borrow_mut(|icons| icons.insert(host.into(), icon));
}

/// The icon of a site. If we do not have it, the first letter on a colour of its own.
pub fn tile(host: Option<&str>, size: f64) -> Option<Retained<NSImage>> {
    let host = host.unwrap_or_default();
    if let Some(icon) = ICONS.with_borrow(|icons| icons.get(host).cloned()) {
        return Some(image(size, move |area| {
            // A black icon must be visible in the dark look, and a small one in a large tile.
            let (large, dark) = (size > 32.0, looks_dark());
            if large || dark {
                color(0xFF_FFFF, 0xDF_E3EA).setFill();
                rounded(area).fill();
            }
            let inner = if large { size * 0.6 } else { size - if dark { 2.0 } else { 0.0 } };
            let edge = (size - inner) / 2.0;
            let corner = NSPoint::new(area.origin.x + edge, area.origin.y + edge);
            icon.drawInRect(NSRect::new(corner, NSSize::new(inner, inner)));
        }));
    }
    let host = host.strip_prefix("www.").unwrap_or(host);
    let Some(letter) = host.chars().next().filter(char::is_ascii_alphanumeric) else {
        return symbol_of("globe", "", size * 0.85, 0.0);
    };
    let rgb = TILES[hash(host) % TILES.len()];
    let fill = color(rgb, rgb);
    let look = NSImageSymbolConfiguration::configurationWithPointSize_weight(size * 0.85, 0.23);
    let colors = NSArray::from_retained_slice(&[NSColor::whiteColor(), fill.clone()]);
    let colors = NSImageSymbolConfiguration::configurationWithPaletteColors(&colors);
    let look = look.configurationByApplyingConfiguration(&colors);
    let letter = symbol(&format!("{}.square.fill", letter.to_ascii_lowercase()), "")?;
    let letter = letter.imageWithSymbolConfiguration(&look)?;
    Some(image(size, move |area| {
        // The square of the symbol has the same colour, so only its letter is seen.
        fill.setFill();
        rounded(area).fill();
        let inner = letter.size();
        let x = area.origin.x + (size - inner.width) / 2.0;
        let corner = NSPoint::new(x, (size - inner.height) / 2.0);
        letter.drawInRect(NSRect::new(corner, inner));
    }))
}

fn rounded(area: NSRect) -> Retained<NSBezierPath> {
    let round = area.size.width * 0.24;
    NSBezierPath::bezierPathWithRoundedRect_xRadius_yRadius(area, round, round)
}

/// macOS draws it again for the light and the dark look.
fn image(size: f64, draw: impl Fn(NSRect) + 'static) -> Retained<NSImage> {
    let draw = RcBlock::new(move |area| {
        draw(area);
        Bool::YES
    });
    NSImage::imageWithSize_flipped_drawingHandler(NSSize::new(size, size), true, &draw)
}

/// The same picture with a margin at both sides. A button leaves only 2 points between its
/// picture and its title.
pub fn with_margin(image: &Retained<NSImage>, margin: f64) -> Retained<NSImage> {
    let (image, size) = (image.clone(), image.size());
    let (template, meaning) = (image.isTemplate(), image.accessibilityDescription());
    let draw = RcBlock::new(move |_| {
        image.drawInRect(NSRect::new(NSPoint::new(margin, 0.0), size));
        Bool::YES
    });
    let size = NSSize::new(size.width + 2.0 * margin, size.height);
    let wide = NSImage::imageWithSize_flipped_drawingHandler(size, false, &draw);
    wide.setTemplate(template);
    wide.setAccessibilityDescription(meaning.as_deref());
    wide
}

/// The same for the same host, today and after an update.
fn hash(text: &str) -> usize {
    text.bytes().fold(7, |hash, byte| (hash * 31 + usize::from(byte)) % 1_000_003)
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::rc::Rc;

    use objc2_app_kit::{NSAppearance, NSColorSpace};

    use super::*;

    type Rgb = [f64; 3];

    /// What macOS draws for a colour in one look, over what is below it.
    fn draw(color: &Retained<NSColor>, look: &str, below: Rgb) -> Rgb {
        let result = Rc::new(Cell::new([0.0; 4]));
        let (color, put) = (color.clone(), result.clone());
        let read = RcBlock::new(move || {
            let space = NSColorSpace::sRGBColorSpace();
            let color = color.colorUsingColorSpace(&space).expect("a plain colour");
            let rgb = [color.redComponent(), color.greenComponent(), color.blueComponent()];
            put.set([rgb[0], rgb[1], rgb[2], color.alphaComponent()]);
        });
        let look = NSAppearance::appearanceNamed(&NSString::from_str(look)).expect("a look");
        look.performAsCurrentDrawingAppearance(&read);
        let [red, green, blue, alpha] = result.get();
        let mix = |top: f64, below: f64| top * alpha + below * (1.0 - alpha);
        [mix(red, below[0]), mix(green, below[1]), mix(blue, below[2])]
    }

    /// As in the Web Content Accessibility Guidelines: 1 is nothing to see, 21 is black on
    /// white.
    fn contrast(a: Rgb, b: Rgb) -> f64 {
        let light = |color: Rgb| {
            let part =
                |c: f64| if c <= 0.040_45 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) };
            0.2126 * part(color[0]) + 0.7152 * part(color[1]) + 0.0722 * part(color[2]) + 0.05
        };
        let (a, b) = (light(a), light(b));
        a.max(b) / a.min(b)
    }

    #[test]
    fn everything_is_easy_to_read() {
        let (label, gray) = (NSColor::labelColor(), quiet());
        let (none, chosen) = (NSColor::clearColor(), NSColor::tertiarySystemFillColor());
        let tiles = TILES.map(|rgb| ("tile", NSColor::whiteColor(), color(rgb, rgb), none.clone()));
        let mut pairs = vec![
            ("text on the ground", label.clone(), ground(), none.clone()),
            ("message", label.clone(), ground(), light()),
            ("active tab, host", label.clone(), raised(), none.clone()),
            ("chosen row", label, raised(), chosen.clone()),
            ("other tab, notes", gray.clone(), ground(), none.clone()),
            ("other tab under the pointer", gray.clone(), ground(), light()),
            ("rest of the address, hosts, lock, hints", gray.clone(), raised(), none.clone()),
            ("host under the pointer", gray.clone(), raised(), light()),
            ("host in the chosen row", gray, raised(), chosen),
            ("Not secure", warning(), raised(), none.clone()),
            ("Private", on_mark(), mark(), none.clone()),
            ("Ask", crown_red(), ground(), none.clone()),
            ("Ask under the pointer", crown_red(), ground(), light()),
        ];
        pairs.extend(tiles);
        let mut lowest = (f64::MAX, "", "");
        for look in ["NSAppearanceNameAqua", "NSAppearanceNameDarkAqua"] {
            for (name, text, surface, over) in &pairs {
                let below = draw(over, look, draw(surface, look, [0.0; 3]));
                let contrast = contrast(draw(text, look, below), below);
                println!("{contrast:5.2} {name} ({look})");
                if contrast < lowest.0 {
                    lowest = (contrast, name, look);
                }
            }
        }
        assert!(lowest.0 >= 4.5, "{lowest:?}");
    }
}

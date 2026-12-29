// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use std::ptr::NonNull;

use block2::RcBlock;
use objc2::rc::Retained;
use objc2_app_kit::{NSAppearance, NSAppearanceNameAqua, NSAppearanceNameDarkAqua, NSColor};
use objc2_foundation::NSArray;

/// A colour with one value for the light look and one for the dark look of macOS, each
/// as `0xRRGGBB`. Use it only for our own colours. AppKit has names for the usual ones.
pub fn color(light: u32, dark: u32) -> Retained<NSColor> {
    let (light, dark) = (plain(light), plain(dark));
    let choose = RcBlock::new(move |look: NonNull<NSAppearance>| {
        // SAFETY: AppKit passes a valid object, and both names are its own constants.
        let is_dark = unsafe {
            let names = NSArray::from_slice(&[NSAppearanceNameAqua, NSAppearanceNameDarkAqua]);
            let best = look.as_ref().bestMatchFromAppearancesWithNames(&names);
            best.is_some_and(|name| &*name == NSAppearanceNameDarkAqua)
        };
        NonNull::from(if is_dark { &*dark } else { &*light })
    });
    // SAFETY: The block owns both colours, so the one that it returns stays valid.
    unsafe { NSColor::colorWithName_dynamicProvider(None, &choose) }
}

fn plain(rgb: u32) -> Retained<NSColor> {
    let part = |shift: u32| f64::from((rgb >> shift) & 0xFF) / 255.0;
    NSColor::colorWithSRGBRed_green_blue_alpha(part(16), part(8), part(0), 1.0)
}

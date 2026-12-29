// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use std::ptr::NonNull;

use block2::RcBlock;
use objc2::rc::Retained;
use objc2_app_kit::{
    NSAppearance, NSAppearanceNameAqua, NSAppearanceNameDarkAqua, NSColor, NSFont,
    NSFontDescriptorSystemDesignSerif,
};
use objc2_foundation::NSArray;

/// A colour with one value for the light look and one for the dark look of macOS, each
/// as `0xRRGGBB`. Use it only for our own colours. AppKit has names for the usual ones.
pub fn color(light: u32, dark: u32) -> Retained<NSColor> {
    let (light, dark) = (plain(light), plain(dark));
    let choose = RcBlock::new(move |look: NonNull<NSAppearance>| {
        // SAFETY: AppKit passes a valid object.
        NonNull::from(if is_dark(unsafe { look.as_ref() }) { &*dark } else { &*light })
    });
    // SAFETY: The block owns both colours, so the one that it returns stays valid.
    unsafe { NSColor::colorWithName_dynamicProvider(None, &choose) }
}

fn is_dark(look: &NSAppearance) -> bool {
    // SAFETY: Both names are constants of AppKit.
    unsafe {
        let names = NSArray::from_slice(&[NSAppearanceNameAqua, NSAppearanceNameDarkAqua]);
        let best = look.bestMatchFromAppearancesWithNames(&names);
        best.is_some_and(|name| &*name == NSAppearanceNameDarkAqua)
    }
}

/// If something is being drawn for the dark look right now.
pub fn looks_dark() -> bool {
    is_dark(&NSAppearance::currentDrawingAppearance())
}

/// The letters of macOS that have small feet, for a headline.
pub fn serif(size: f64, weight: f64) -> Retained<NSFont> {
    let usual = NSFont::systemFontOfSize_weight(size, weight);
    // SAFETY: A constant of AppKit.
    let design = unsafe { NSFontDescriptorSystemDesignSerif };
    let serif = usual.fontDescriptor().fontDescriptorWithDesign(design);
    serif.and_then(|serif| NSFont::fontWithDescriptor_size(&serif, size)).unwrap_or(usual)
}

fn plain(rgb: u32) -> Retained<NSColor> {
    let part = |shift: u32| f64::from((rgb >> shift) & 0xFF) / 255.0;
    NSColor::colorWithSRGBRed_green_blue_alpha(part(16), part(8), part(0), 1.0)
}

// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use objc2::AnyThread;
use objc2::rc::Retained;
use objc2_app_kit::{
    NSBitmapImageFileType, NSBitmapImageRep, NSColorSpace, NSDeviceRGBColorSpace, NSImage,
    NSPasteboard, NSPasteboardTypePNG, NSView, NSWindow,
};
use objc2_foundation::{NSData, NSDictionary, NSSize};
use queen_engine::Image;

pub fn image_to_png(image: &NSImage) -> Option<Image> {
    let data = image.TIFFRepresentation()?;
    bitmap_to_png(&*NSBitmapImageRep::imageRepWithData(&data)?)
}

/// A picture of a window as it looks now, with the page in it and two pixels for each
/// point. It needs no permission, and the window does not move or flash.
pub fn window_to_png(window: &NSWindow) -> Option<Image> {
    let content = window.contentView()?;
    // The view around the content draws the background and the buttons of the window.
    // SAFETY: The window keeps this view alive, and we are on the main thread.
    view_to_png(&unsafe { content.superview() }.unwrap_or(content))
}

/// The same for a view, which can also be in no window.
pub fn view_to_png(view: &NSView) -> Option<Image> {
    view.layoutSubtreeIfNeeded();
    let area = view.bounds();
    let bitmap = empty_bitmap(area.size)?;
    view.cacheDisplayInRect_toBitmapImageRep(area, &bitmap);
    bitmap_to_png(&bitmap)
}

/// Puts a picture on a clipboard, instead of what was there.
pub fn copy_picture(picture: &Image, clipboard: &NSPasteboard) -> bool {
    clipboard.clearContents();
    // SAFETY: A constant of AppKit.
    let kind = unsafe { NSPasteboardTypePNG };
    clipboard.setData_forType(Some(&NSData::with_bytes(&picture.png)), kind)
}

/// A picture from 64 by 64 dots of red, green, blue and alpha, line by line.
pub fn image_of_dots(dots: &[u8]) -> Option<Retained<NSImage>> {
    const LINE: usize = 64 * 4;
    if dots.len() != 64 * LINE {
        return None;
    }
    let size = NSSize::new(32.0, 32.0);
    let bitmap = empty_bitmap(size)?;
    let line = usize::try_from(bitmap.bytesPerRow()).ok().filter(|line| *line >= LINE)?;
    let start = std::ptr::NonNull::new(bitmap.bitmapData())?;
    // SAFETY: The bitmap owns this memory: 64 lines of `line` bytes. Nobody else uses it now.
    let memory = unsafe { std::slice::from_raw_parts_mut(start.as_ptr(), 64 * line) };
    for (to, from) in memory.chunks_mut(line).zip(dots.chunks(LINE)) {
        for (to, from) in to.chunks_mut(4).zip(from.chunks(4)) {
            // AppKit wants the colours with their alpha already in them.
            let part = |n: usize| (u16::from(from[n]) * u16::from(from[3]) / 255) as u8;
            to.copy_from_slice(&[part(0), part(1), part(2), from[3]]);
        }
    }
    let image = NSImage::initWithSize(NSImage::alloc(), size);
    image.addRepresentation(&bitmap);
    Some(image)
}

fn empty_bitmap(size: NSSize) -> Option<Retained<NSBitmapImageRep>> {
    // SAFETY: Without memory of ours, the bitmap makes its own, and zero means that it finds
    // the length of a row by itself. The numbers fit to each other: four parts of 8 bits.
    let bitmap = unsafe {
        NSBitmapImageRep::initWithBitmapDataPlanes_pixelsWide_pixelsHigh_bitsPerSample_samplesPerPixel_hasAlpha_isPlanar_colorSpaceName_bytesPerRow_bitsPerPixel(
            NSBitmapImageRep::alloc(),
            std::ptr::null_mut(),
            (size.width * 2.0) as isize,
            (size.height * 2.0) as isize,
            8,
            4,
            true,
            false,
            NSDeviceRGBColorSpace,
            0,
            0,
        )
    }?;
    let bitmap = bitmap.bitmapImageRepByRetaggingWithColorSpace(&NSColorSpace::sRGBColorSpace())?;
    bitmap.setSize(size);
    Some(bitmap)
}

fn bitmap_to_png(bitmap: &NSBitmapImageRep) -> Option<Image> {
    // SAFETY: An empty dictionary is valid for every file type.
    let png = unsafe {
        bitmap.representationUsingType_properties(NSBitmapImageFileType::PNG, &NSDictionary::new())
    }?;
    Some(Image {
        width: u32::try_from(bitmap.pixelsWide()).ok()?,
        height: u32::try_from(bitmap.pixelsHigh()).ok()?,
        png: png.to_vec(),
    })
}

// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Small helpers for building views.

use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2_app_kit::{
    NSBezelStyle, NSBox, NSBoxType, NSButton, NSColor, NSFont, NSLayoutAttribute,
    NSLayoutConstraintOrientation, NSLineBreakMode, NSStackView, NSStackViewDistribution,
    NSTextField, NSUserInterfaceLayoutOrientation, NSView,
};
use objc2_foundation::{
    NSArray, NSEdgeInsets, NSIntersectionRect, NSPoint, NSRect, NSSize, NSString,
};

use super::{Stack, palette};

/// Views from top to bottom. The last one takes the space that is left.
pub fn rows(views: &[&NSView], mtm: MainThreadMarker) -> Stack {
    let stack = NSStackView::stackViewWithViews(&NSArray::from_slice(views), mtm);
    stack.setOrientation(NSUserInterfaceLayoutOrientation::Vertical);
    stack.setDistribution(NSStackViewDistribution::Fill);
    stack.setAlignment(NSLayoutAttribute::Leading);
    stack.setSpacing(0.0);
    for view in views {
        view.widthAnchor().constraintEqualToAnchor(&stack.widthAnchor()).setActive(true);
    }
    if let Some(last) = views.last() {
        last.setContentHuggingPriority_forOrientation(1.0, NSLayoutConstraintOrientation::Vertical);
    }
    stack
}

/// Views from left to right.
pub fn row(views: &[&NSView], spacing: f64, mtm: MainThreadMarker) -> Stack {
    let stack = NSStackView::stackViewWithViews(&NSArray::from_slice(views), mtm);
    stack.setOrientation(NSUserInterfaceLayoutOrientation::Horizontal);
    stack.setAlignment(NSLayoutAttribute::CenterY);
    stack.setDistribution(NSStackViewDistribution::Fill);
    stack.setSpacing(spacing);
    stack
}

/// Views from left to right, each as high as the row, without a space between them.
pub fn columns(views: &[&NSView], mtm: MainThreadMarker) -> Stack {
    let stack = row(views, 0.0, mtm);
    for view in views {
        view.heightAnchor().constraintEqualToAnchor(&stack.heightAnchor()).setActive(true);
    }
    stack
}

/// An empty view that takes the space that is left in a row.
pub fn gap(mtm: MainThreadMarker) -> Retained<NSView> {
    let gap = NSView::new(mtm);
    hug(&gap, 1.0);
    gap
}

pub fn padding(stack: &NSStackView, vertical: f64, horizontal: f64) {
    stack.setEdgeInsets(NSEdgeInsets {
        top: vertical,
        left: horizontal,
        bottom: vertical,
        right: horizontal,
    });
}

/// Keeps `inner` as large as `outer`, which contains it, less a margin.
pub fn fill(inner: &NSView, outer: &NSView, x: f64, y: f64) {
    inner.setTranslatesAutoresizingMaskIntoConstraints(false);
    for constraint in [
        inner.leadingAnchor().constraintEqualToAnchor_constant(&outer.leadingAnchor(), x),
        inner.trailingAnchor().constraintEqualToAnchor_constant(&outer.trailingAnchor(), -x),
        inner.topAnchor().constraintEqualToAnchor_constant(&outer.topAnchor(), y),
        inner.bottomAnchor().constraintEqualToAnchor_constant(&outer.bottomAnchor(), -y),
    ] {
        constraint.setActive(true);
    }
}

/// How hard a view defends its own size, up to 1000. Below that, it is cut off.
pub fn resist(view: &NSView, width: f32, height: f32) {
    view.setContentCompressionResistancePriority_forOrientation(
        width,
        NSLayoutConstraintOrientation::Horizontal,
    );
    view.setContentCompressionResistancePriority_forOrientation(
        height,
        NSLayoutConstraintOrientation::Vertical,
    );
}

/// How hard a view avoids to be wider than what is in it. The lowest one takes the space.
pub fn hug(view: &NSView, width: f32) {
    view.setContentHuggingPriority_forOrientation(width, NSLayoutConstraintOrientation::Horizontal);
}

pub fn height(view: &NSView, points: f64) {
    view.heightAnchor().constraintEqualToConstant(points).setActive(true);
}

pub fn width(view: &NSView, points: f64) {
    view.widthAnchor().constraintEqualToConstant(points).setActive(true);
}

/// Weaker than the size of the window (500), and stronger than what is in a view (250).
pub const WISH: f32 = 490.0;

/// Up to this width, if there is room.
pub fn width_up_to(view: &NSView, points: f64) {
    view.widthAnchor().constraintLessThanOrEqualToConstant(points).setActive(true);
    let wish = view.widthAnchor().constraintEqualToConstant(points);
    wish.setPriority(WISH);
    wish.setActive(true);
}

/// Makes a plain surface with round corners out of a box, around `inner`.
pub fn surface(frame: &NSBox, inner: &NSView, color: &NSColor, radius: f64) {
    frame.setBoxType(NSBoxType::Custom);
    frame.setBorderWidth(0.0);
    frame.setFillColor(color);
    frame.setCornerRadius(radius);
    frame.setContentViewMargins(NSSize::ZERO);
    frame.setContentView(Some(inner));
    fill(inner, frame, 0.0, 0.0);
}

/// A surface that lies over the page or the toolbar.
pub fn card(inner: &NSView, mtm: MainThreadMarker) -> Retained<NSBox> {
    let frame = NSBox::new(mtm);
    surface(&frame, inner, &palette::raised(), 10.0);
    frame.setBorderColor(&NSColor::separatorColor());
    frame.setBorderWidth(1.0);
    frame.setTranslatesAutoresizingMaskIntoConstraints(false);
    frame
}

/// Places a small panel over the page, near the buttons that open it.
pub fn pin_top_right(view: &NSView, content: &NSView) {
    content.addSubview(view);
    let (right, top) = (view.trailingAnchor(), view.topAnchor());
    let right = right.constraintEqualToAnchor_constant(&content.trailingAnchor(), -16.0);
    right.setActive(true);
    let top = top.constraintEqualToAnchor_constant(&content.topAnchor(), 10.0);
    top.setActive(true);
}

/// A thin line across.
pub fn line(mtm: MainThreadMarker) -> Retained<NSBox> {
    let line = NSBox::new(mtm);
    line.setBoxType(NSBoxType::Custom);
    line.setBorderWidth(0.0);
    line.setFillColor(&NSColor::separatorColor());
    line
}

/// One line of text. If there is too little room, its end is left out.
pub fn label(size: f64, mtm: MainThreadMarker) -> Retained<NSTextField> {
    let label = NSTextField::labelWithString(&NSString::new(), mtm);
    label.setFont(Some(&NSFont::systemFontOfSize(size)));
    label.setLineBreakMode(NSLineBreakMode::ByTruncatingTail);
    label
}

pub fn set_text(label: &NSTextField, text: &str) {
    let text = NSString::from_str(text);
    label.setStringValue(&text);
    label.setToolTip(Some(&text));
}

/// A button that shows a system symbol, and its shape only under the pointer. `name` is
/// also what VoiceOver reads.
pub fn symbol_button(symbol: &str, name: &str, mtm: MainThreadMarker) -> Retained<NSButton> {
    let button = NSButton::new(mtm);
    button.setBezelStyle(NSBezelStyle::AccessoryBarAction);
    button.setShowsBorderOnlyWhileMouseInside(true);
    button.setContentTintColor(Some(&palette::quiet()));
    set_symbol(&button, symbol, name);
    button
}

pub fn set_symbol(button: &NSButton, symbol: &str, name: &str) {
    let text = NSString::from_str(name);
    match palette::button_symbol(symbol, name) {
        Some(image) => {
            button.setTitle(&NSString::new());
            button.setImage(Some(&image));
        }
        // Words are better than an empty button.
        None => button.setTitle(&text),
    }
    button.setToolTip(Some(&text));
}

/// Moves a window to the screen that has the largest part of it, and makes it smaller if it
/// does not fit.
pub fn on_a_screen(window: NSRect, screens: &[NSRect]) -> NSRect {
    let part = |screen: &NSRect| {
        let part = NSIntersectionRect(window, *screen).size;
        part.width * part.height
    };
    // If no screen has a part of it, this is the first one, with the menu bar.
    let best = screens.iter().rev().max_by(|a, b| part(a).total_cmp(&part(b)));
    let Some(screen) = best else { return window };
    let fit = |at: f64, size: f64, from: f64, room: f64| {
        let size = size.min(room);
        (at.min(from + room - size).max(from), size)
    };
    let (at, from) = (window.origin, screen.origin);
    let (x, width) = fit(at.x, window.size.width, from.x, screen.size.width);
    let (y, height) = fit(at.y, window.size.height, from.y, screen.size.height);
    NSRect::new(NSPoint::new(x, y), NSSize::new(width, height))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_window_opens_on_a_screen() {
        let rect = |x, y, w, h| NSRect::new(NSPoint::new(x, y), NSSize::new(w, h));
        let screens = [rect(0.0, 0.0, 1440.0, 860.0), rect(1440.0, 200.0, 1920.0, 1080.0)];
        let place = |window| on_a_screen(window, &screens);
        for good in [rect(100.0, 50.0, 1200.0, 800.0), rect(1500.0, 300.0, 1200.0, 800.0)] {
            assert_eq!(place(good), good);
        }
        // The screen where it was is gone.
        assert_eq!(place(rect(-3000.0, 5000.0, 1200.0, 800.0)), rect(0.0, 60.0, 1200.0, 800.0));
        // It hangs over the edge, or is too large.
        assert_eq!(place(rect(3000.0, 300.0, 1200.0, 800.0)), rect(2160.0, 300.0, 1200.0, 800.0));
        assert_eq!(place(rect(10.0, 10.0, 3000.0, 2000.0)), screens[1]);
        assert_eq!(on_a_screen(screens[1], &[]), screens[1]);
    }
}

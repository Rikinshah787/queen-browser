// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Small helpers for building views.

use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2_app_kit::{
    NSButton, NSColor, NSFont, NSImage, NSLayoutAttribute, NSLayoutConstraintOrientation,
    NSLineBreakMode, NSStackView, NSStackViewDistribution, NSTextField,
    NSUserInterfaceLayoutOrientation, NSView,
};
use objc2_foundation::{NSArray, NSEdgeInsets, NSString};

use super::Stack;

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

pub fn height(view: &NSView, points: f64) {
    view.heightAnchor().constraintEqualToConstant(points).setActive(true);
}

pub fn width(view: &NSView, points: f64) {
    view.widthAnchor().constraintEqualToConstant(points).setActive(true);
}

/// A button without a border that shows a system symbol. `name` is also what
/// VoiceOver reads.
pub fn symbol_button(symbol: &str, name: &str, mtm: MainThreadMarker) -> Retained<NSButton> {
    let button = NSButton::new(mtm);
    button.setBordered(false);
    set_symbol(&button, symbol, name);
    button
}

pub fn set_symbol(button: &NSButton, symbol: &str, name: &str) {
    let name = NSString::from_str(name);
    let image = NSImage::imageWithSystemSymbolName_accessibilityDescription(
        &NSString::from_str(symbol),
        Some(&name),
    );
    match image {
        Some(image) => {
            button.setTitle(&NSString::new());
            button.setImage(Some(&image));
        }
        // Words are better than an empty button.
        None => button.setTitle(&name),
    }
    button.setToolTip(Some(&name));
}

/// A line of our own text for the user, for example why a page did not open.
pub fn message_bar(mtm: MainThreadMarker) -> Retained<NSTextField> {
    let label = NSTextField::labelWithString(&NSString::new(), mtm);
    label.setFont(Some(&NSFont::systemFontOfSize(12.0)));
    label.setLineBreakMode(NSLineBreakMode::ByTruncatingTail);
    label.setDrawsBackground(true);
    label.setBackgroundColor(Some(&NSColor::systemYellowColor().colorWithAlphaComponent(0.25)));
    label.setSelectable(true);
    label.setHidden(true);
    height(&label, 22.0);
    label
}

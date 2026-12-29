// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Mouse, keyboard, scroll and text input that the page sees as real.

use objc2::rc::Retained;
use objc2::{DefinedClass, msg_send};
use objc2_app_kit::{NSEvent, NSEventModifierFlags, NSEventType, NSScreen, NSWindow};
use objc2_core_graphics::{CGEvent, CGScrollEventUnit};
use objc2_foundation::{NSNotFound, NSPoint, NSProcessInfo, NSRange, NSString};
use objc2_web_kit::WKWebView;
use queen_engine::{EngineError, Feature, InputEvent, Key, Point, Result};

use crate::view::PageView;

pub fn send(view: &PageView, input: &InputEvent) -> Result<()> {
    let window = match view.window() {
        Some(window) if !view.isHiddenOrHasHiddenAncestor() => window,
        _ => return Err(EngineError::Unsupported(Feature::BackgroundInput)),
    };
    // SAFETY: A plain getter, on the main thread.
    if *input != InputEvent::Script && unsafe { view.magnification() } != 1.0 {
        return Err(EngineError::Engine("the page is zoomed in".into()));
    }
    match input {
        InputEvent::Click(at) => {
            let at = to_window(view, *at)?;
            let event = mouse(&window, NSEventType::MouseMoved, at)?;
            view.mouseMoved(&event);
            let event = mouse(&window, NSEventType::LeftMouseDown, at)?;
            view.mouseDown(&event);
            let event = mouse(&window, NSEventType::LeftMouseUp, at)?;
            view.mouseUp(&event);
        }
        InputEvent::Scroll { at, dy } => scroll(view, to_window(view, *at)?, *dy * zoom(view))?,
        InputEvent::Text(text) => insert_text(view, text),
        InputEvent::Key(key) => {
            let event = key_event(&window, NSEventType::KeyDown, *key)?;
            view.keyDown(&event);
            let event = key_event(&window, NSEventType::KeyUp, *key)?;
            view.keyUp(&event);
        }
        InputEvent::Script => view.count_input(),
    }
    view.ivars().by_assistant.set(true);
    Ok(())
}

/// The size of one CSS pixel in the view.
pub fn zoom(view: &WKWebView) -> f64 {
    // SAFETY: A plain getter, on the main thread.
    unsafe { view.pageZoom() }
}

/// The view's own coordinates start at the top left, like CSS pixels.
fn to_window(view: &WKWebView, at: Point) -> Result<NSPoint> {
    let (size, zoom) = (view.bounds().size, zoom(view));
    let at = NSPoint::new(at.x * zoom, at.y * zoom);
    let inside = (0.0..size.width).contains(&at.x) && (0.0..size.height).contains(&at.y);
    if !inside {
        return Err(EngineError::InvalidArgument("the point is not in view".into()));
    }
    Ok(view.convertPoint_toView(at, None))
}

fn no_event() -> EngineError {
    EngineError::Engine("could not make the input event".into())
}

fn now() -> f64 {
    NSProcessInfo::processInfo().systemUptime()
}

fn mouse(window: &NSWindow, kind: NSEventType, at: NSPoint) -> Result<Retained<NSEvent>> {
    let (clicks, pressure) = match kind {
        NSEventType::LeftMouseDown => (1, 1.0),
        NSEventType::LeftMouseUp => (1, 0.0),
        _ => (0, 0.0),
    };
    NSEvent::mouseEventWithType_location_modifierFlags_timestamp_windowNumber_context_eventNumber_clickCount_pressure(
        kind, at, NSEventModifierFlags::empty(), now(), window.windowNumber(), None, 0, clicks, pressure,
    )
    .ok_or_else(no_event)
}

fn key_event(window: &NSWindow, kind: NSEventType, key: Key) -> Result<Retained<NSEvent>> {
    // Hardware key codes and the characters that AppKit uses for them.
    let (code, text) = match key {
        Key::Enter => (36, "\r"),
        Key::Tab => (48, "\t"),
        Key::Backspace => (51, "\u{7f}"),
        Key::Escape => (53, "\u{1b}"),
        Key::ArrowLeft => (123, "\u{f702}"),
        Key::ArrowRight => (124, "\u{f703}"),
        Key::ArrowDown => (125, "\u{f701}"),
        Key::ArrowUp => (126, "\u{f700}"),
    };
    let flags = if code >= 123 {
        NSEventModifierFlags::Function | NSEventModifierFlags::NumericPad
    } else {
        NSEventModifierFlags::empty()
    };
    let text = NSString::from_str(text);
    NSEvent::keyEventWithType_location_modifierFlags_timestamp_windowNumber_context_characters_charactersIgnoringModifiers_isARepeat_keyCode(
        kind, NSPoint::ZERO, flags, now(), window.windowNumber(), None, &text, &text, false, code,
    )
    .ok_or_else(no_event)
}

fn insert_text(view: &PageView, text: &str) {
    let text = NSString::from_str(text);
    let range = NSRange::new(NSNotFound as usize, 0);
    // SAFETY: WKWebView implements this public NSTextInputClient method, with these types.
    // The range means "replace the selection".
    let _: () = unsafe { msg_send![view, insertText: &*text, replacementRange: range] };
}

fn scroll(view: &PageView, at: NSPoint, dy: f64) -> Result<()> {
    if !dy.is_finite() || dy.abs() > 100_000.0 {
        return Err(EngineError::InvalidArgument("scroll distance".into()));
    }
    // The type conversion cannot overflow because of the check above.
    let wheel = -(dy.round() as i32);
    let event = CGEvent::new_scroll_wheel_event2(None, CGScrollEventUnit::Pixel, 1, wheel, 0, 0)
        .ok_or_else(no_event)?;
    // An event made this way has no window. AppKit then gives its place from the bottom left
    // of the first screen, and WebKit reads that as a place in the window.
    let screens = NSScreen::screens(objc2::MainThreadOnly::mtm(view));
    let height = screens.firstObject().map_or(0.0, |s| s.frame().size.height);
    CGEvent::set_location(Some(&event), NSPoint::new(at.x, height - at.y));
    let event = NSEvent::eventWithCGEvent(&event).ok_or_else(no_event)?;
    view.scrollWheel(&event);
    Ok(())
}

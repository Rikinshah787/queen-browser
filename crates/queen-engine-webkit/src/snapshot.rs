// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Screenshots of a page.

use std::time::Duration;

use block2::RcBlock;
use objc2::MainThreadMarker;
use objc2_app_kit::NSImage;
use objc2_foundation::{NSError, NSPoint, NSRect, NSSize};
use objc2_web_kit::{WKSnapshotConfiguration, WKWebView};
use queen_engine::{EngineError, Image, Rect, Reply};

use crate::input::zoom;
use crate::native::image_to_png;
use crate::reply::Once;

pub fn take(
    view: &WKWebView,
    area: Option<Rect>,
    limit: Duration,
    reply: Reply<Image>,
    mtm: MainThreadMarker,
) {
    // SAFETY: A plain constructor, on the main thread.
    let configuration = unsafe { WKSnapshotConfiguration::new(mtm) };
    if let Some(area) = area {
        let zoom = zoom(view);
        let size = NSSize::new(area.width * zoom, area.height * zoom);
        let rect = NSRect::new(NSPoint::new(area.x * zoom, area.y * zoom), size);
        // SAFETY: A plain setter. WebKit limits the area to the view.
        unsafe { configuration.setRect(rect) };
    }
    let once = Once::with_limit(reply, limit);
    let done = RcBlock::new(move |image: *mut NSImage, error: *mut NSError| {
        // SAFETY: WebKit passes null or a valid object that lives during this call.
        let (image, error) = unsafe { (image.as_ref(), error.as_ref()) };
        once.send_later(match (image, error) {
            (Some(image), None) => {
                image_to_png(image).ok_or_else(|| EngineError::Engine("no picture".into()))
            }
            (_, Some(error)) => Err(EngineError::Engine(error.localizedDescription().to_string())),
            (None, None) => Err(EngineError::Engine("no picture".into())),
        });
    });
    // SAFETY: On the main thread, and WebKit copies the block.
    unsafe { view.takeSnapshotWithConfiguration_completionHandler(Some(&configuration), &done) };
}

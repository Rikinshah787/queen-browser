// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Printing, with the print panel of the system.

use objc2_app_kit::NSPrintInfo;
use objc2_web_kit::WKWebView;
use queen_engine::{EngineError, Result};

/// Opens the panel on the window that this page is in.
pub fn print(view: &WKWebView) -> Result<()> {
    let window =
        view.window().ok_or_else(|| EngineError::Engine("the page is in no window".into()))?;
    if window.attachedSheet().is_some() {
        // The panel, or something else that needs an answer first, is already open.
        return Ok(());
    }
    // SAFETY: On the main thread, with valid objects. Nobody is told when the panel closes.
    unsafe {
        let operation = view.printOperationWithPrintInfo(&NSPrintInfo::sharedPrintInfo());
        // WebKit's view for the paper starts without a size. That is enough for printing, but
        // other apps report an empty preview in the panel.
        if let Some(paper) = operation.view() {
            paper.setFrame(view.bounds());
        }
        operation.runOperationModalForWindow_delegate_didRunSelector_contextInfo(
            &window,
            None,
            None,
            std::ptr::null_mut(),
        );
    }
    Ok(())
}

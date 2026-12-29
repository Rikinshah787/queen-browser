// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The public name. It is set in `branding.env` and nowhere else.

use objc2_foundation::NSBundle;

pub const DISPLAY_NAME: &str = env!("QUEEN_DISPLAY_NAME");

/// The identifier in the app bundle. It decides where macOS and WebKit keep our
/// data. The built-in value is for a program that runs outside a bundle.
pub fn bundle_id() -> String {
    NSBundle::mainBundle()
        .bundleIdentifier()
        .map_or_else(|| env!("QUEEN_BUNDLE_ID").to_owned(), |id| id.to_string())
}

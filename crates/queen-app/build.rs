// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Gives the code the name and identifier from `branding.env`.

use std::path::Path;

fn main() {
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../branding.env");
    println!("cargo:rerun-if-changed={}", file.display());
    let text = std::fs::read_to_string(&file).expect("branding.env is readable");
    for key in ["QUEEN_DISPLAY_NAME", "QUEEN_BUNDLE_ID"] {
        let value = text
            .lines()
            .find_map(|line| line.strip_prefix(key)?.strip_prefix('='))
            .unwrap_or_else(|| panic!("branding.env has no {key}"));
        println!("cargo:rustc-env={key}={}", value.trim_matches('"'));
    }
}

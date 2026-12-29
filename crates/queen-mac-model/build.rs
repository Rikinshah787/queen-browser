// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Compiles `model.swift` into a small static library. Apple gives access to its model only
//! in Swift. The compiler is part of the Command Line Tools, which Rust needs anyway.

use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=model.swift");
    println!("cargo:rerun-if-env-changed=MACOSX_DEPLOYMENT_TARGET");
    let variable = |name: &str| std::env::var(name).unwrap_or_else(|_| panic!("no {name}"));
    let out = variable("OUT_DIR");
    let processor = match variable("CARGO_CFG_TARGET_ARCH").as_str() {
        "aarch64" => "arm64".to_owned(),
        other => other.to_owned(),
    };
    let target = format!("{processor}-apple-macos{}", variable("MACOSX_DEPLOYMENT_TARGET"));

    xcrun(&[
        "swiftc",
        "-emit-library",
        "-static",
        "-parse-as-library",
        "-O",
        "-warnings-as-errors",
        "-module-name",
        "QueenMacModel",
        "-target",
        &target,
        "-o",
        &format!("{out}/libqueen_mac_model.a"),
        "model.swift",
    ]);
    println!("cargo:rustc-link-search=native={out}");
    println!("cargo:rustc-link-lib=static=queen_mac_model");
    // Swift itself is a part of macOS. This is where the linker finds its names.
    let sdk = xcrun(&["--sdk", "macosx", "--show-sdk-path"]);
    println!("cargo:rustc-link-search=native={}/usr/lib/swift", sdk.trim());
}

fn xcrun(arguments: &[&str]) -> String {
    let output = Command::new("xcrun").args(arguments).output().expect("xcrun starts");
    let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).into_owned();
    assert!(output.status.success(), "xcrun {arguments:?}: {}", text(&output.stderr));
    text(&output.stdout)
}

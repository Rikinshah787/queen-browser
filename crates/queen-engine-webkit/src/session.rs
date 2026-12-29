// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Storage sessions.

use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2_foundation::{NSString, NSUUID};
use objc2_web_kit::WKWebsiteDataStore;
use queen_engine::{SessionKind, SessionName};

pub fn open_store(kind: &SessionKind, mtm: MainThreadMarker) -> Retained<WKWebsiteDataStore> {
    match kind {
        // SAFETY: A plain constructor, on the main thread. Each call makes a separate store.
        SessionKind::Temporary => unsafe { WKWebsiteDataStore::nonPersistentDataStore(mtm) },
        SessionKind::Named(name) => {
            let id = store_id(name);
            // SAFETY: On the main thread. WebKit refuses only the all-zero identifier, and
            // `id_bytes` always sets the version bits.
            unsafe { WKWebsiteDataStore::dataStoreForIdentifier(&id, mtm) }
        }
    }
}

/// WebKit finds a store on disk by UUID. The same name always gives the same one.
pub fn store_id(name: &SessionName) -> Retained<NSUUID> {
    // `NSUUID::from_bytes` stops with a type error in debug builds on macOS 27.
    NSUUID::from_string(&NSString::from_str(&id_text(name.as_str())))
        .expect("id_text gives a valid UUID, which the tests check")
}

/// FNV-1a, 128 bits, marked as a "custom" version 8 UUID. The names are our own,
/// so this does not need to resist someone who looks for collisions.
fn id_bytes(name: &str) -> [u8; 16] {
    let hash = name.bytes().fold(0x6c62_272e_07bb_0142_62b8_2175_6295_c58d_u128, |hash, byte| {
        (hash ^ u128::from(byte)).wrapping_mul(0x0000_0000_0100_0000_0000_0000_0000_013b)
    });
    let mut bytes = hash.to_be_bytes();
    bytes[6] = (bytes[6] & 0x0f) | 0x80;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    bytes
}

fn id_text(name: &str) -> String {
    let hex: String = id_bytes(name).iter().map(|b| format!("{b:02x}")).collect();
    let parts = [&hex[..8], &hex[8..12], &hex[12..16], &hex[16..20], &hex[20..]];
    parts.join("-")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_give_stable_and_different_ids() {
        assert_eq!(id_bytes("default"), id_bytes("default"));
        assert_ne!(id_bytes("default"), id_bytes("defaulu"));
        assert_ne!(id_bytes("a"), id_bytes("b"));
        // Changing this would lose the data of existing users.
        assert_eq!(id_text("default"), "f6a7cc4a-ce4f-878d-9cca-62ee18b51626");
        for name in ["default", "a", "test-1"] {
            assert!(NSUUID::from_string(&NSString::from_str(&id_text(name))).is_some());
        }
    }
}

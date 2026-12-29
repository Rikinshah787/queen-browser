// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Storage sessions.

use std::ffi::{CStr, c_char, c_void};

use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{MainThreadMarker, msg_send};
use objc2_foundation::{NSArray, NSString, NSUUID};
use objc2_web_kit::WKWebsiteDataStore;
use queen_engine::{SessionKind, SessionName};

#[link(name = "Network", kind = "framework")]
unsafe extern "C" {
    fn nw_endpoint_create_host(host: *const c_char, port: *const c_char) -> *mut AnyObject;
    fn nw_proxy_config_create_http_connect(
        proxy: *mut AnyObject,
        tls: *mut c_void,
    ) -> *mut AnyObject;
}

/// The list of proxies that WebKit wants, with one in it.
pub type Proxy = Retained<NSArray<AnyObject>>;

pub fn proxy(host: &CStr, port: &CStr) -> Option<Proxy> {
    // SAFETY: Both functions copy what they get, and return a new object that we own, or
    // null. These objects may be in an `NSArray`.
    let proxy = unsafe {
        let endpoint = Retained::from_raw(nw_endpoint_create_host(host.as_ptr(), port.as_ptr()))?;
        let endpoint = Retained::as_ptr(&endpoint).cast_mut();
        Retained::from_raw(nw_proxy_config_create_http_connect(endpoint, std::ptr::null_mut()))?
    };
    Some(NSArray::from_retained_slice(&[proxy]))
}

pub fn use_proxy(store: &WKWebsiteDataStore, proxy: &Proxy) {
    // SAFETY: `objc2-web-kit` leaves out this property. It takes an array of proxies.
    let _: () = unsafe { msg_send![store, setProxyConfigurations: &**proxy] };
}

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

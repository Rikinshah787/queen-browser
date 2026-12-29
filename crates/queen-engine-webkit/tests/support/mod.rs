// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Private and unusual calls that only the tests need.

use std::ffi::{CString, c_char, c_void};

use objc2::msg_send;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2_app_kit::NSView;
use objc2_foundation::NSArray;
use queen_testkit::Server;

#[link(name = "Network", kind = "framework")]
unsafe extern "C" {
    fn nw_endpoint_create_host(host: *const c_char, port: *const c_char) -> *mut AnyObject;
    fn nw_proxy_config_create_http_connect(
        proxy: *mut AnyObject,
        tls: *mut c_void,
    ) -> *mut AnyObject;
}

/// Sends all requests of this page's session to `server`, whatever host they name. So
/// a test can have a public site without the internet.
pub fn send_everything_to(server: &Server, view: &NSView) {
    let host = server.host();
    let (host, port) = host.split_once(':').expect("port");
    let (host, port) = (CString::new(host).expect("host"), CString::new(port).expect("port"));
    // SAFETY: Both functions return a new object that we own, and these objects may be in an
    // `NSArray`. The view is a `WKWebView`, on the main thread.
    unsafe {
        let endpoint = Retained::from_raw(nw_endpoint_create_host(host.as_ptr(), port.as_ptr()));
        let endpoint = Retained::into_raw(endpoint.expect("endpoint"));
        let proxy = nw_proxy_config_create_http_connect(endpoint, std::ptr::null_mut());
        drop(Retained::from_raw(endpoint));
        let proxies = NSArray::from_retained_slice(&[Retained::from_raw(proxy).expect("proxy")]);
        let configuration: Retained<AnyObject> = msg_send![view, configuration];
        let store: Retained<AnyObject> = msg_send![&*configuration, websiteDataStore];
        let _: () = msg_send![&*store, setProxyConfigurations: &*proxies];
    }
}

/// Ends the process of a page, as if it had crashed.
pub fn kill_page(view: &NSView) {
    // SAFETY: A getter without arguments that returns a `pid_t`. It is private, so only tests
    // use it. The view is a `WKWebView`, on the main thread.
    let process: i32 = unsafe { msg_send![view, _webProcessIdentifier] };
    assert!(process > 1);
    let process = process.to_string();
    let status = std::process::Command::new("/bin/kill").args(["-9", &process]).status();
    assert!(status.expect("kill").success());
}

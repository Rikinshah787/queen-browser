// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Private and unusual calls that only the tests need.

use std::ffi::{CString, c_char, c_void};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};

use objc2::msg_send;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2_app_kit::NSView;
use objc2_foundation::{NSArray, NSString, NSURL, NSURLRequest};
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

/// Shows a page as if `address` had sent it, also an `https` one.
pub fn show_as(view: &NSView, address: &str, html: &str) {
    let url = NSURL::URLWithString(&NSString::from_str(address)).expect("address");
    let (request, html) = (NSURLRequest::requestWithURL(&url), NSString::from_str(html));
    // SAFETY: Valid objects of the types that this method of `WKWebView` takes, on the main
    // thread.
    let _: Option<Retained<AnyObject>> =
        unsafe { msg_send![view, loadSimulatedRequest: &*request, responseHTMLString: &*html] };
}

/// A server with a certificate that nobody trusts. It exists only in a temporary
/// folder, and is never added to this Mac.
pub struct BadCertificateServer {
    process: Child,
    folder: PathBuf,
    pub port: u16,
}

impl BadCertificateServer {
    pub fn start() -> Self {
        let folder = std::env::temp_dir().join(format!("queen-tls-{}", std::process::id()));
        std::fs::create_dir_all(&folder).expect("temporary folder");
        let (key, certificate) = (folder.join("key.pem"), folder.join("certificate.pem"));
        let openssl = || {
            let mut command = Command::new("/usr/bin/openssl");
            command.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
            command
        };
        let made = openssl()
            .args(["req", "-x509", "-newkey", "rsa:2048", "-nodes", "-days", "2"])
            .args(["-subj", "/CN=localhost", "-keyout"])
            .arg(&key)
            .arg("-out")
            .arg(&certificate)
            .status();
        assert!(made.expect("openssl").success());
        let free = std::net::TcpListener::bind("127.0.0.1:0").expect("a free local port");
        let port = free.local_addr().expect("a local address").port();
        drop(free);
        let process = openssl()
            .args(["s_server", "-www", "-accept", &port.to_string(), "-key"])
            .arg(&key)
            .arg("-cert")
            .arg(&certificate)
            .spawn()
            .expect("openssl");
        Self { process, folder, port }
    }

    /// True if it answers someone who does not check the certificate.
    pub fn answers(&self) -> bool {
        let address = format!("https://127.0.0.1:{}/", self.port);
        let curl = Command::new("/usr/bin/curl")
            .args(["--silent", "--insecure", "--max-time", "2", "--output", "/dev/null", &address])
            .status();
        curl.is_ok_and(|status| status.success())
    }
}

impl Drop for BadCertificateServer {
    fn drop(&mut self) {
        let _ = self.process.kill();
        let _ = self.process.wait();
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}

/// Ends the process of a page, as if it had crashed.
pub fn kill_page(view: &NSView) {
    // SAFETY: A getter without arguments that returns a `pid_t`. It is private, so only tests
    // use it. The view is a `WKWebView`, on the main thread.
    let process: i32 = unsafe { msg_send![view, _webProcessIdentifier] };
    assert!(process > 1);
    let process = process.to_string();
    let status = Command::new("/bin/kill").args(["-9", &process]).status();
    assert!(status.expect("kill").success());
}

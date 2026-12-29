// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Receives WebKit's callbacks and turns them into engine-neutral events.

use std::ffi::c_void;
use std::rc::Weak;

use block2::DynBlock;
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, Bool, NSObject, NSObjectProtocol};
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_app_kit::NSEventModifierFlags;
use objc2_foundation::{
    NSArray, NSDictionary, NSError, NSHTTPURLResponse, NSKeyValueChangeKey, NSProcessInfo,
    NSString, NSURL, NSURLRequest,
};
use objc2_web_kit::*;
use queen_engine::{
    DialogKind, Event, LoadError, LoadErrorKind, NavigationCause, NavigationRequest, PageId,
    Permission, Untrusted, WebAddress,
};

use crate::engine::Inner;
use crate::page::FULL_SCREEN;
use crate::pending::{PendingChooser, PendingDialog};

/// The middle one in the numbers of WebKit, which are not those of AppKit.
const MIDDLE_BUTTON: isize = 4;

pub struct Ivars {
    /// Weak, because the engine owns the pages and the pages own their delegates.
    engine: Weak<Inner>,
    page: PageId,
}

define_class!(
    // SAFETY: NSObject has no rules for subclasses, and we do not implement `Drop`.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "QueenPageDelegate"]
    #[ivars = Ivars]
    pub struct Delegate;

    // SAFETY: NSObjectProtocol has no extra rules.
    unsafe impl NSObjectProtocol for Delegate {}

    impl Delegate {
        // SAFETY: The signature matches `-[NSObject observeValueForKeyPath:...]`.
        #[unsafe(method(observeValueForKeyPath:ofObject:change:context:))]
        fn observe(
            &self,
            key: Option<&NSString>,
            _object: Option<&AnyObject>,
            _change: Option<&NSDictionary<NSKeyValueChangeKey, AnyObject>>,
            _context: *mut c_void,
        ) {
            let key = key.map(ToString::to_string).unwrap_or_default();
            self.with(|engine, page| match key.as_str() {
                FULL_SCREEN => engine.full_screen_changed(page),
                key => engine.page_changed(page, key == "URL"),
            });
        }
    }

    // SAFETY: The signatures match the protocol.
    unsafe impl WKScriptMessageHandler for Delegate {
        #[unsafe(method(userContentController:didReceiveScriptMessage:))]
        fn did_receive_message(&self, _scripts: &WKUserContentController, message: &WKScriptMessage) {
            // SAFETY: Plain getters, on the main thread.
            let (body, frame) = unsafe { (message.body(), message.frameInfo()) };
            let Some(body) = body.downcast_ref::<NSString>().map(ToString::to_string) else {
                return;
            };
            match body.split_once(':') {
                Some(("here", document)) => {
                    let document = document.to_owned();
                    let (main, origin) = (is_main(&frame), origin_of(&frame));
                    self.with(|engine, page| {
                        engine.frame_added(page, frame, main, document, origin);
                    });
                }
                Some(("gone", document)) => {
                    self.with(|engine, page| engine.frame_removed(page, document));
                }
                Some(("failed", what)) => {
                    let Some((document, host)) = what.split_once(':') else { return };
                    let (document, main) = (document.to_owned(), is_main(&frame));
                    self.with(|engine, page| engine.element_failed(page, main, document, host));
                }
                _ => {}
            }
        }
    }

    // SAFETY: The signatures match the protocol, and every decision handler is called once.
    unsafe impl WKNavigationDelegate for Delegate {
        #[unsafe(method(webView:decidePolicyForNavigationAction:decisionHandler:))]
        fn decide_action(
            &self,
            _view: &WKWebView,
            action: &WKNavigationAction,
            decide: &DynBlock<dyn Fn(WKNavigationActionPolicy)>,
        ) {
            let request = self.with(|_, page| navigation_request(page, action));
            let main_frame = request.as_ref().is_some_and(|request| request.main_frame);
            // SAFETY: Plain getters, on the main thread.
            let (download, target) =
                unsafe { (action.shouldPerformDownload(), action.targetFrame()) };
            // SAFETY: Plain getters, on the main thread.
            let (kind, keys, button) = unsafe {
                (action.navigationType(), action.modifierFlags(), action.buttonNumber())
            };
            let aside = kind == WKNavigationType::LinkActivated
                && (keys.contains(NSEventModifierFlags::Command) || button == MIDDLE_BUTTON)
                && target.is_some()
                && !download;
            let address = request.as_ref().map(|request| request.address.clone());
            let allowed = request.is_some_and(|request| {
                let ask = |engine: &Inner, _| {
                    engine.allows(request, download, target.is_none() || aside)
                };
                self.with(ask).unwrap_or(false)
            });
            if let Some(address) = address.filter(|_| allowed && aside) {
                decide.call((WKNavigationActionPolicy::Cancel,));
                self.emit(|page| Event::TabRequested { page, address });
                return;
            }
            decide.call((match allowed {
                false => WKNavigationActionPolicy::Cancel,
                true if download => WKNavigationActionPolicy::Download,
                true if main_frame => allow_without_app(),
                true => WKNavigationActionPolicy::Allow,
            },));
        }

        #[unsafe(method(webView:decidePolicyForNavigationResponse:decisionHandler:))]
        fn decide_response(
            &self,
            _view: &WKWebView,
            response: &WKNavigationResponse,
            decide: &DynBlock<dyn Fn(WKNavigationResponsePolicy)>,
        ) {
            // SAFETY: Plain getters, on the main thread.
            let (can_show, main_frame, response) = unsafe {
                (response.canShowMIMEType(), response.isForMainFrame(), response.response())
            };
            let attachment = response
                .downcast_ref::<NSHTTPURLResponse>()
                .and_then(|r| r.valueForHTTPHeaderField(&NSString::from_str("Content-Disposition")))
                .is_some_and(|v| {
                    v.to_string().trim_start().to_ascii_lowercase().starts_with("attachment")
                });
            let address = url_text(response.URL());
            if can_show && !attachment {
                if main_frame {
                    self.with(|engine, page| engine.arrives(page, &address));
                }
                decide.call((WKNavigationResponsePolicy::Allow,));
                return;
            }
            let file_name = response.suggestedFilename().map(|n| Untrusted::new(n.to_string()));
            let save = self.with(|engine, page| {
                engine.may_save(page, Untrusted::new(address), file_name, main_frame)
            });
            decide.call((match save {
                Some(true) => WKNavigationResponsePolicy::Download,
                _ => WKNavigationResponsePolicy::Cancel,
            },));
        }

        #[unsafe(method(webView:navigationAction:didBecomeDownload:))]
        fn action_became_download(
            &self,
            _view: &WKWebView,
            _action: &WKNavigationAction,
            download: &WKDownload,
        ) {
            self.with(|engine, page| engine.save(page, download));
        }

        #[unsafe(method(webView:navigationResponse:didBecomeDownload:))]
        fn response_became_download(
            &self,
            _view: &WKWebView,
            _response: &WKNavigationResponse,
            download: &WKDownload,
        ) {
            self.with(|engine, page| engine.save(page, download));
        }

        #[unsafe(method(webView:didStartProvisionalNavigation:))]
        fn did_start(&self, _view: &WKWebView, navigation: Option<&WKNavigation>) {
            self.with(|engine, page| engine.load_started(page, navigation));
        }

        #[unsafe(method(webView:didReceiveServerRedirectForProvisionalNavigation:))]
        fn did_redirect(&self, view: &WKWebView, _navigation: Option<&WKNavigation>) {
            // SAFETY: A plain getter, on the main thread.
            let to = Untrusted::new(url_text(unsafe { view.URL() }));
            self.emit(|page| Event::Redirected { page, to });
        }

        #[unsafe(method(webView:didCommitNavigation:))]
        fn did_commit(&self, _view: &WKWebView, navigation: Option<&WKNavigation>) {
            self.with(|engine, page| engine.committed(page, navigation));
        }

        #[unsafe(method(webView:didFinishNavigation:))]
        fn did_finish(&self, _view: &WKWebView, _navigation: Option<&WKNavigation>) {
            self.with(|engine, page| engine.finished(page));
        }

        #[unsafe(method(webView:didFailProvisionalNavigation:withError:))]
        fn did_fail_early(
            &self,
            _view: &WKWebView,
            navigation: Option<&WKNavigation>,
            error: &NSError,
        ) {
            self.with(|engine, page| engine.failed(page, navigation, false, load_error(error)));
        }

        #[unsafe(method(webView:didFailNavigation:withError:))]
        fn did_fail_late(
            &self,
            _view: &WKWebView,
            navigation: Option<&WKNavigation>,
            error: &NSError,
        ) {
            self.with(|engine, page| engine.failed(page, navigation, true, load_error(error)));
        }

        #[unsafe(method(webViewWebContentProcessDidTerminate:))]
        fn did_crash(&self, _view: &WKWebView) {
            self.with(|engine, page| engine.crashed(page));
        }
    }

    // SAFETY: The signatures match the protocol. Every completion handler is called once,
    // either here or by the `Pending` types, which also call it when they are dropped.
    unsafe impl WKUIDelegate for Delegate {
        #[unsafe(method_id(webView:createWebViewWithConfiguration:forNavigationAction:windowFeatures:))]
        fn create_window(
            &self,
            _view: &WKWebView,
            configuration: &WKWebViewConfiguration,
            action: &WKNavigationAction,
            _features: &WKWindowFeatures,
        ) -> Option<Retained<WKWebView>> {
            // SAFETY: A plain getter, on the main thread.
            let request = unsafe { action.request() };
            let address = request_address(&request);
            self.with(|engine, page| engine.open_window(page, configuration, address)).flatten()
        }

        #[unsafe(method(webViewDidClose:))]
        fn did_close(&self, _view: &WKWebView) {
            self.emit(|page| Event::CloseRequested { page });
        }

        #[unsafe(method(webView:runJavaScriptAlertPanelWithMessage:initiatedByFrame:completionHandler:))]
        fn alert(
            &self,
            _view: &WKWebView,
            message: &NSString,
            frame: &WKFrameInfo,
            done: &DynBlock<dyn Fn()>,
        ) {
            let pending = PendingDialog::alert(done.copy());
            self.open_dialog(pending, DialogKind::Alert, message, frame);
        }

        #[unsafe(method(webView:runJavaScriptConfirmPanelWithMessage:initiatedByFrame:completionHandler:))]
        fn confirm(
            &self,
            _view: &WKWebView,
            message: &NSString,
            frame: &WKFrameInfo,
            done: &DynBlock<dyn Fn(Bool)>,
        ) {
            let pending = PendingDialog::confirm(done.copy());
            self.open_dialog(pending, DialogKind::Confirm, message, frame);
        }

        #[unsafe(method(webView:runJavaScriptTextInputPanelWithPrompt:defaultText:initiatedByFrame:completionHandler:))]
        fn prompt(
            &self,
            _view: &WKWebView,
            message: &NSString,
            default: Option<&NSString>,
            frame: &WKFrameInfo,
            done: &DynBlock<dyn Fn(*mut NSString)>,
        ) {
            let default = default.map(ToString::to_string).unwrap_or_default();
            let pending = PendingDialog::prompt(done.copy(), default.clone());
            let kind = DialogKind::Prompt { default: Untrusted::new(default) };
            self.open_dialog(pending, kind, message, frame);
        }

        #[unsafe(method(webView:runOpenPanelWithParameters:initiatedByFrame:completionHandler:))]
        fn choose_files(
            &self,
            _view: &WKWebView,
            parameters: &WKOpenPanelParameters,
            frame: &WKFrameInfo,
            done: &DynBlock<dyn Fn(*mut NSArray<NSURL>)>,
        ) {
            let pending = PendingChooser::new(done.copy());
            // SAFETY: Plain getters, on the main thread.
            let (multiple, directories) = unsafe {
                (parameters.allowsMultipleSelection(), parameters.allowsDirectories())
            };
            let origin = origin_of(frame);
            self.with(|engine, page| {
                engine.open_chooser(page, pending, multiple, directories, origin);
            });
        }

        #[unsafe(method(webView:requestMediaCapturePermissionForOrigin:initiatedByFrame:type:decisionHandler:))]
        fn media_permission(
            &self,
            _view: &WKWebView,
            _origin: &WKSecurityOrigin,
            frame: &WKFrameInfo,
            kind: WKMediaCaptureType,
            decide: &DynBlock<dyn Fn(WKPermissionDecision)>,
        ) {
            decide.call((WKPermissionDecision::Deny,));
            let permission = match kind {
                WKMediaCaptureType::Camera => Permission::Camera,
                WKMediaCaptureType::Microphone => Permission::Microphone,
                _ => Permission::CameraAndMicrophone,
            };
            let origin = origin_of(frame);
            self.emit(|page| Event::PermissionDenied { page, origin, permission });
        }
    }
);

impl Delegate {
    pub fn new(engine: Weak<Inner>, page: PageId, mtm: MainThreadMarker) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(Ivars { engine, page });
        // SAFETY: `init` of NSObject has no arguments and always works.
        unsafe { msg_send![super(this), init] }
    }

    pub fn with<R>(&self, f: impl FnOnce(&Inner, PageId) -> R) -> Option<R> {
        let engine = self.ivars().engine.upgrade()?;
        Some(f(&engine, self.ivars().page))
    }

    fn emit(&self, event: impl FnOnce(PageId) -> Event) {
        self.with(|engine, page| engine.emit(event(page)));
    }

    fn open_dialog(
        &self,
        pending: PendingDialog,
        kind: DialogKind,
        message: &NSString,
        frame: &WKFrameInfo,
    ) {
        let (message, origin) = (Untrusted::new(message.to_string()), origin_of(frame));
        // SAFETY: A plain getter, on the main thread.
        let main = unsafe { frame.isMainFrame() };
        self.with(|engine, page| engine.open_dialog(page, pending, kind, message, origin, main));
    }
}

/// `_WKNavigationActionPolicyAllowWithoutTryingAppLink`, a private value of WebKit. It is
/// defined as `WKNavigationActionPolicyAllow + 2` in
/// `Source/WebKit/UIProcess/API/Cocoa/WKNavigationDelegatePrivate.h`. With plain `Allow`,
/// `NavigationState::tryInterceptNavigation` in `UIProcess/Cocoa/NavigationState.mm` can
/// open another app that is registered for the link, instead of loading the page. There
/// is no public way to say no that keeps the request as it is.
const ALLOW_WITHOUT_APP: WKNavigationActionPolicy =
    WKNavigationActionPolicy(WKNavigationActionPolicy::Allow.0 + 2);

/// The versions of macOS on which our tests have run with that value. On another one we
/// use the public value, because the private one could be gone or mean something else.
const TESTED_MACOS: [isize; 1] = [27];

fn allow_without_app() -> WKNavigationActionPolicy {
    let version = NSProcessInfo::processInfo().operatingSystemVersion().majorVersion;
    if TESTED_MACOS.contains(&version) {
        ALLOW_WITHOUT_APP
    } else {
        WKNavigationActionPolicy::Allow
    }
}

fn navigation_request(page: PageId, action: &WKNavigationAction) -> NavigationRequest {
    // SAFETY: Plain getters, on the main thread.
    let (request, target, kind, source) = unsafe {
        // The source can be missing, although the header file says otherwise.
        let source: Option<Retained<WKFrameInfo>> = msg_send![action, sourceFrame];
        (action.request(), action.targetFrame(), action.navigationType(), source)
    };
    NavigationRequest {
        page,
        address: Untrusted::new(request_address(&request)),
        method: request.HTTPMethod().map_or_else(|| "GET".to_owned(), |m| m.to_string()),
        // No target frame means a new window, which would have its own main frame.
        main_frame: target.is_none_or(|frame| is_main(&frame)),
        cause: match kind {
            WKNavigationType::LinkActivated => NavigationCause::Link,
            WKNavigationType::FormSubmitted => NavigationCause::FormSubmit,
            WKNavigationType::FormResubmitted => NavigationCause::FormResubmit,
            WKNavigationType::BackForward => NavigationCause::BackForward,
            WKNavigationType::Reload => NavigationCause::Reload,
            _ => NavigationCause::Other,
        },
        from: source.and_then(|frame| WebAddress::parse(origin_of(&frame).raw()).ok()),
    }
}

pub fn url_text(url: Option<Retained<NSURL>>) -> String {
    url.and_then(|url| url.absoluteString()).map(|text| text.to_string()).unwrap_or_default()
}

fn request_address(request: &NSURLRequest) -> String {
    url_text(request.URL())
}

fn is_main(frame: &WKFrameInfo) -> bool {
    // SAFETY: A plain getter, on the main thread.
    unsafe { frame.isMainFrame() }
}

/// Like `https://example.com`, or an empty string for a document without a site.
fn origin_of(frame: &WKFrameInfo) -> Untrusted<String> {
    // SAFETY: Plain getters, on the main thread.
    let (scheme, host, port) = unsafe {
        let origin = frame.securityOrigin();
        (origin.protocol().to_string(), origin.host().to_string(), origin.port())
    };
    Untrusted::new(match (host.is_empty(), port) {
        (true, _) => String::new(),
        (false, 0) => format!("{scheme}://{host}"),
        (false, port) => format!("{scheme}://{host}:{port}"),
    })
}

fn load_error(error: &NSError) -> LoadError {
    let network = error.domain().to_string() == "NSURLErrorDomain";
    let kind = match error.code() {
        -999 if network => LoadErrorKind::Cancelled,
        -1001 if network => LoadErrorKind::TimedOut,
        -1003 | -1006 if network => LoadErrorKind::HostNotFound,
        -1004 | -1005 if network => LoadErrorKind::CannotConnect,
        -1009 if network => LoadErrorKind::Offline,
        -1206..=-1200 | -1022 if network => LoadErrorKind::Insecure,
        // "Frame load interrupted": we refused the address or the response.
        102 if !network => LoadErrorKind::Refused,
        // A redirect to a file, or to a kind of address that WebKit does not know.
        -1002 | -1102 if network => LoadErrorKind::Refused,
        _ => LoadErrorKind::Other,
    };
    LoadError { kind, message: error.localizedDescription().to_string() }
}

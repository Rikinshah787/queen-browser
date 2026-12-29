// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use std::path::PathBuf;
use std::time::Duration;

use crate::{
    DialogAnswer, DialogId, ElementInfo, ElementRef, Event, Exceptions, FileChooserId, FrameId,
    Image, InputEvent, NavigationDecision, NavigationRequest, PageId, PageState, Point, Rect,
    Result, SessionId, SessionKind, SessionName, Untrusted, WebAddress,
};

/// Called exactly once, later, on the main thread.
pub type Reply<T> = Box<dyn FnOnce(Result<T>)>;

/// Which requests an engine lets us see and stop.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RequestControl {
    None,
    /// Page and frame navigations only.
    Navigations,
    All,
}

/// What an engine can do. Check this before relying on a feature.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Capabilities {
    pub isolated_scripts: bool,
    /// Scripts can run in frames from other sites.
    pub cross_site_frames: bool,
    /// Positions of elements in a frame count from the top left of the page, so that
    /// they can be clicked. If false, they count from the top left of the frame, and only
    /// elements of the main document can be clicked.
    pub frame_positions: bool,
    pub screenshots: bool,
    pub trusted_input: bool,
    /// Pages that are not on screen accept input.
    pub background_input: bool,
    /// [`Engine::download`] works. Files that a page offers need only a folder.
    pub downloads: bool,
    pub page_change_events: bool,
    pub request_control: RequestControl,
    /// Every request can be seen when it starts and ends, and saved as a log.
    pub request_log: bool,
    /// Developer tools can be opened. Always false in release builds.
    pub developer_tools: bool,
}

/// A web engine. All calls happen on the main thread.
///
/// A new engine blocks addresses that [`crate::check_address`] refuses, in every
/// frame, and nothing in this interface can turn that off.
pub trait Engine {
    fn capabilities(&self) -> Capabilities;

    /// Receives every event. There is one handler; a new one replaces the old one.
    fn set_event_handler(&self, handler: Box<dyn Fn(Event)>);

    /// Asked before each navigation that the address rule allows. If it says
    /// no, nothing is sent. This includes forms and each redirect.
    fn set_navigation_policy(&self, policy: Box<dyn Fn(&NavigationRequest) -> NavigationDecision>);

    /// Turns protections off for some sites. It counts for documents that load from now on.
    fn set_exceptions(&self, exceptions: Exceptions);

    /// If trackers are blocked, apart from the exceptions. Nothing while the engine still
    /// prepares its list. When this changes, every page gets a [`Event::StateChanged`].
    fn blocks_trackers(&self) -> Option<bool> {
        Some(false)
    }

    /// Where files from pages are saved. Without a folder, as in a new engine, they are
    /// refused.
    fn set_download_folder(&self, folder: Option<PathBuf>);

    // Sessions

    fn open_session(&self, kind: SessionKind) -> Result<SessionId>;
    /// Fails with `SessionInUse` while pages are open. Temporary data is dropped.
    fn close_session(&self, session: SessionId) -> Result<()>;
    /// Delete everything that a named session kept on disk. It must be closed.
    fn delete_session_data(&self, name: &SessionName, reply: Reply<()>);

    // Pages

    fn open_page(&self, session: SessionId) -> Result<PageId>;
    /// Open dialogs and file choosers of the page are cancelled.
    fn close_page(&self, page: PageId) -> Result<()>;
    fn page_state(&self, page: PageId) -> Result<PageState>;

    // Navigation

    fn navigate(&self, page: PageId, address: &WebAddress) -> Result<()>;
    fn back(&self, page: PageId) -> Result<()>;
    fn forward(&self, page: PageId) -> Result<()>;
    fn reload(&self, page: PageId) -> Result<()>;
    fn stop(&self, page: PageId) -> Result<()>;

    // The view

    /// Finds a text in the page, selects it and scrolls to it. At the end of the page the
    /// search starts again. The reply is false if the text is not there.
    fn find_text(&self, page: PageId, text: &str, forward: bool, reply: Reply<bool>);
    /// The size of the page on screen. 1.0 is the normal size.
    fn set_zoom(&self, page: PageId, zoom: f64) -> Result<()>;
    /// Opens the print panel of the system for this page.
    fn print(&self, page: PageId) -> Result<()>;

    // Reading the page

    /// The documents that are in the page now, main document first.
    fn frames(&self, page: PageId) -> Result<Vec<FrameId>>;

    /// Run the body of an async function in one document, in a world that the
    /// page's own scripts cannot see. The reply is the returned value as JSON.
    fn run_script(
        &self,
        page: PageId,
        frame: FrameId,
        body: &str,
        limit: Duration,
        reply: Reply<Untrusted<String>>,
    );

    /// Up to `max` elements that match a CSS selector.
    fn find_elements(
        &self,
        page: PageId,
        frame: FrameId,
        selector: &str,
        max: u32,
        reply: Reply<Vec<ElementInfo>>,
    );
    /// Where an element is now.
    fn element_info(&self, element: ElementRef, reply: Reply<ElementInfo>);
    /// The top element at a point of the main document.
    fn element_at(&self, page: PageId, at: Point, reply: Reply<Option<ElementInfo>>);

    /// A picture of the visible area, or of part of it.
    fn screenshot(&self, page: PageId, area: Option<Rect>, limit: Duration, reply: Reply<Image>);

    // Acting on the page

    fn send_input(&self, page: PageId, input: InputEvent) -> Result<()>;
    fn answer_dialog(&self, dialog: DialogId, answer: DialogAnswer) -> Result<()>;
    /// No files means cancel.
    fn answer_file_chooser(&self, chooser: FileChooserId, files: &[PathBuf]) -> Result<()>;
    /// Save an address as a file.
    fn download(&self, page: PageId, address: &WebAddress, to: PathBuf, reply: Reply<()>);
}

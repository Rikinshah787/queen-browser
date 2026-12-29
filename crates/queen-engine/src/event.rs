// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use std::path::PathBuf;

use crate::{BlockReason, DialogId, FileChooserId, FrameId, LoadError, PageId, Untrusted};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DialogKind {
    Alert,
    Confirm,
    Prompt { default: Untrusted<String> },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Permission {
    Camera,
    Microphone,
    CameraAndMicrophone,
}

/// Something that happened in a page.
#[derive(Clone, Debug)]
pub enum Event {
    /// A main-frame load started. The old page is still on screen.
    LoadStarted {
        page: PageId,
    },
    /// The server sent the load to another address. This is only a note about
    /// progress. What is on screen is in `PageState::address`.
    Redirected {
        page: PageId,
        to: Untrusted<String>,
    },
    /// A new document is on screen. All earlier frames of the page are gone. Its
    /// address is not known yet: `PageState::address` is `None` until the document
    /// has told it, a moment later.
    Committed {
        page: PageId,
    },
    /// The page is complete, and `PageState::address` is known. It is `None` only if
    /// the document did not answer for some seconds. This event is not sent if
    /// another load started first.
    LoadFinished {
        page: PageId,
    },
    LoadFailed {
        page: PageId,
        /// False if the old page is still on screen.
        committed: bool,
        /// True for the last load that the host started with `navigate`, `back`,
        /// `forward` or `reload`. False if a page started it, or if the host has
        /// already started another.
        requested: bool,
        error: LoadError,
    },
    /// The last load that the host started needed no new document, for example
    /// because only the part after `#` is different.
    LoadedInPlace {
        page: PageId,
    },
    /// The title, address, loading state or history changed.
    StateChanged {
        page: PageId,
    },
    /// A navigation was refused before anything was sent.
    NavigationBlocked {
        page: PageId,
        address: Untrusted<String>,
        main_frame: bool,
        reason: BlockReason,
    },
    FrameAdded {
        page: PageId,
        frame: FrameId,
        origin: Untrusted<String>,
        main: bool,
    },
    FrameRemoved {
        page: PageId,
        frame: FrameId,
    },
    /// The page waits until `Engine::answer_dialog` is called.
    DialogOpened {
        page: PageId,
        dialog: DialogId,
        kind: DialogKind,
        message: Untrusted<String>,
        /// The site that opened it, which can be a frame inside the page.
        origin: Untrusted<String>,
        /// The page itself asks, and not a frame inside it.
        main_frame: bool,
    },
    /// The page waits until `Engine::answer_file_chooser` is called.
    FileChooserOpened {
        page: PageId,
        chooser: FileChooserId,
        multiple: bool,
        directories: bool,
        /// The site that asks, which can be a frame inside the page.
        origin: Untrusted<String>,
    },
    /// The page opened a window. `opened` is a new page in the same session, and
    /// the engine is already loading `address` in it, as a request of `page`.
    /// The host must show it or close it. At most one comes from each click or
    /// key press.
    WindowOpened {
        page: PageId,
        opened: PageId,
        address: Untrusted<String>,
    },
    /// The user clicked a link with Command: it belongs in a tab of its own. The page
    /// itself does not move.
    TabRequested {
        page: PageId,
        address: Untrusted<String>,
    },
    /// The script of a page that was opened by another page wants to close it.
    CloseRequested {
        page: PageId,
    },
    /// A download was refused. No file was written.
    DownloadBlocked {
        page: PageId,
        address: Untrusted<String>,
        file_name: Option<Untrusted<String>>,
        /// False if it came from a frame inside the page and the user did nothing
        /// in the page just before.
        expected: bool,
    },
    /// A file from this address is being saved. One `DownloadEnded` with the same file
    /// follows, also if the page is gone by then.
    DownloadStarted {
        page: PageId,
        address: Untrusted<String>,
        file: PathBuf,
    },
    DownloadEnded {
        page: PageId,
        file: PathBuf,
        /// Why the file is not complete. Nothing is left in the folder then.
        error: Option<String>,
    },
    PermissionDenied {
        page: PageId,
        origin: Untrusted<String>,
        permission: Permission,
    },
    /// The process that showed the page stopped. Reload to continue.
    PageCrashed {
        page: PageId,
    },
}

impl Event {
    pub fn page(&self) -> PageId {
        match self {
            Self::LoadStarted { page }
            | Self::Redirected { page, .. }
            | Self::Committed { page }
            | Self::LoadFinished { page }
            | Self::LoadFailed { page, .. }
            | Self::LoadedInPlace { page }
            | Self::StateChanged { page }
            | Self::NavigationBlocked { page, .. }
            | Self::FrameAdded { page, .. }
            | Self::FrameRemoved { page, .. }
            | Self::DialogOpened { page, .. }
            | Self::FileChooserOpened { page, .. }
            | Self::WindowOpened { page, .. }
            | Self::TabRequested { page, .. }
            | Self::CloseRequested { page }
            | Self::DownloadBlocked { page, .. }
            | Self::DownloadStarted { page, .. }
            | Self::DownloadEnded { page, .. }
            | Self::PermissionDenied { page, .. }
            | Self::PageCrashed { page } => *page,
        }
    }
}

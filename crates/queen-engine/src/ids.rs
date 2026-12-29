// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Identities. Every number is given out once and never used again, so an old
//! label fails with an error instead of pointing at something new.

macro_rules! id {
    ($(#[$doc:meta])* $name:ident) => {
        $(#[$doc])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
        pub struct $name(u64);

        impl $name {
            /// For engine implementations. The number must never be reused.
            pub const fn from_raw(raw: u64) -> Self {
                Self(raw)
            }

            pub fn raw(self) -> u64 {
                self.0
            }
        }
    };
}

id!(
    /// A storage session: cookies, cache and site data.
    SessionId
);
id!(
    /// One page (one tab). It stays the same while the page navigates.
    PageId
);
id!(
    /// One document in one frame. A frame that loads a new document gets a new id.
    FrameId
);
id!(
    /// An open alert, confirm or prompt.
    DialogId
);
id!(
    /// An open request to choose files.
    FileChooserId
);

/// An element that was seen in one document. It stops working when that
/// document is replaced or the element is removed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ElementRef {
    pub page: PageId,
    pub frame: FrameId,
    /// Number given out inside the document.
    pub number: u32,
}

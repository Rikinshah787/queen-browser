// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Which session the window uses.

use std::fs::{File, TryLockError};
use std::path::Path;

use queen_engine::{SessionKind, SessionName};

const NORMAL: &str = "default";

/// The session to open, and what must stay alive while it is in use.
#[derive(Debug)]
pub struct Profile {
    pub kind: SessionKind,
    /// Something the user should know.
    pub note: Option<String>,
    _lock: Option<File>,
}

impl Profile {
    pub fn temporary(note: Option<&str>) -> Self {
        Self { kind: SessionKind::Temporary, note: note.map(str::to_owned), _lock: None }
    }

    /// The normal session, which keeps cookies and site data. Only one running
    /// copy of the browser may use it, because two could damage its files. Any
    /// other copy gets a temporary session.
    pub fn normal(folder: &Path) -> Self {
        let Some(name) = SessionName::new(NORMAL) else { return Self::temporary(None) };
        let lock = std::fs::create_dir_all(folder)
            .and_then(|()| File::create(folder.join("default.lock")));
        let Ok(lock) = lock else {
            return Self::temporary(Some(
                "Site data cannot be kept: the data folder is not writable.",
            ));
        };
        match lock.try_lock() {
            Ok(()) => Self { kind: SessionKind::Named(name), note: None, _lock: Some(lock) },
            Err(TryLockError::WouldBlock) => Self::temporary(Some(
                "The browser is already open. This window is temporary and keeps nothing.",
            )),
            Err(TryLockError::Error(_)) => {
                Self::temporary(Some("Site data cannot be kept: the data folder cannot be locked."))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_one_copy_uses_the_normal_session() {
        let folder = std::env::temp_dir().join(format!("queen-profile-{}", std::process::id()));
        let first = Profile::normal(&folder);
        assert!(matches!(first.kind, SessionKind::Named(_)) && first.note.is_none());
        let second = Profile::normal(&folder);
        assert!(second.kind == SessionKind::Temporary && second.note.is_some());
        drop(first);
        assert!(matches!(Profile::normal(&folder).kind, SessionKind::Named(_)));
        std::fs::remove_dir_all(&folder).expect("remove test folder");
    }

    #[test]
    fn unusable_folder_gives_a_temporary_session() {
        let profile = Profile::normal(Path::new("/dev/null/x"));
        assert!(profile.kind == SessionKind::Temporary && profile.note.is_some());
    }
}

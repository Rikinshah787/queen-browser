// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Saves files that pages offer.
//!
//! If the server of a file sends the browser on to another site, WebKit ends the download
//! and loads that address as a page. So the rules for navigations count there too.

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Weak;

use block2::DynBlock;
use objc2::rc::Retained;
use objc2::runtime::{NSObject, NSObjectProtocol, ProtocolObject};
use objc2::{DefinedClass, MainThreadOnly, define_class, msg_send};
use objc2_foundation::{
    NSData, NSError, NSProgressReporting, NSString, NSURL, NSURLErrorCancelled, NSURLResponse,
};
use objc2_web_kit::{WKDownload, WKDownloadDelegate};
use queen_engine::{Event, PageId, Untrusted};

use crate::delegate::url_text;
use crate::engine::Inner;

/// Where files go, and what is being saved now. A download goes on if its page is closed.
#[derive(Default)]
pub struct Downloads {
    pub folder: RefCell<Option<PathBuf>>,
    active: RefCell<Vec<Retained<Saver>>>,
}

impl Downloads {
    pub fn start(&self, engine: Weak<Inner>, page: PageId, download: &WKDownload) {
        let saver = Saver::alloc(download.mtm());
        let saver = saver.set_ivars(Ivars { engine, page, file: RefCell::default() });
        // SAFETY: `init` of NSObject has no arguments and always works.
        let saver: Retained<Saver> = unsafe { msg_send![super(saver), init] };
        // SAFETY: On the main thread. WebKit keeps only a weak reference, so we keep the saver.
        unsafe { download.setDelegate(Some(ProtocolObject::from_ref(&*saver))) };
        self.active.borrow_mut().push(saver);
    }

    /// A place in the folder where nothing is yet, and where no other download will be.
    fn place(&self, suggested: &str) -> Option<PathBuf> {
        let folder = self.folder.borrow().clone().filter(|folder| folder.is_dir())?;
        let (name, end) = clean_name(suggested);
        let numbered = (2..10_000).map(|number| format!("{name} {number}{end}"));
        let mut files = std::iter::once(format!("{name}{end}")).chain(numbered);
        let taken = |file: &PathBuf| {
            let active = self.active.borrow();
            file.symlink_metadata().is_ok()
                || part(file).symlink_metadata().is_ok()
                || active.iter().any(|saver| saver.ivars().file.borrow().as_ref() == Some(file))
        };
        files.find_map(|name| Some(folder.join(name)).filter(|file| !taken(file)))
    }
}

/// Where a file is while it arrives. Only a complete file gets its own name, so quitting
/// in the middle does not leave something that looks complete.
fn part(file: &std::path::Path) -> PathBuf {
    let mut name = file.as_os_str().to_owned();
    name.push(".part");
    name.into()
}

/// Gives the complete file its name. It never takes the place of another one.
fn finish(file: &std::path::Path) -> Option<String> {
    let result = match file.symlink_metadata() {
        Ok(_) => Err(std::io::ErrorKind::AlreadyExists.into()),
        Err(_) => std::fs::rename(part(file), file),
    };
    result.err().map(|error| {
        let _ = std::fs::remove_file(part(file));
        error.to_string()
    })
}

/// Makes a file name that cannot leave the folder, hide the file, or hide what it is. The
/// end, like `.zip`, is the second part.
fn clean_name(suggested: &str) -> (String, String) {
    let last = suggested.rsplit(['/', '\\']).next().unwrap_or_default().replace(':', "-");
    let line = Untrusted::new(last).display_line(1000);
    let line = line.trim_start_matches(['.', ' ']);
    let (name, end) = match line.rsplit_once('.') {
        Some((name, end)) if end.len() < 20 => (name, format!(".{end}")),
        _ => (line, String::new()),
    };
    let mut name = if name.is_empty() { "download" } else { name }.to_owned();
    // macOS allows 255 bytes for all of it.
    while name.len() > 200 {
        name.pop();
    }
    (name, end)
}

pub struct Ivars {
    engine: Weak<Inner>,
    page: PageId,
    /// Known once the server has answered.
    file: RefCell<Option<PathBuf>>,
}

define_class!(
    // SAFETY: NSObject has no rules for subclasses, and we do not implement `Drop`.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "QueenDownloadDelegate"]
    #[ivars = Ivars]
    pub struct Saver;

    // SAFETY: NSObjectProtocol has no extra rules.
    unsafe impl NSObjectProtocol for Saver {}

    // SAFETY: The signatures match the protocol, and every handler is called once.
    unsafe impl WKDownloadDelegate for Saver {
        #[unsafe(method(download:decideDestinationUsingResponse:suggestedFilename:completionHandler:))]
        fn decide_place(
            &self,
            _download: &WKDownload,
            response: &NSURLResponse,
            name: &NSString,
            decide: &DynBlock<dyn Fn(*mut NSURL)>,
        ) {
            let (page, name) = (self.ivars().page, name.to_string());
            let address = Untrusted::new(url_text(response.URL()));
            let engine = self.ivars().engine.upgrade();
            let file = engine.as_ref().and_then(|engine| engine.downloads.place(&name));
            *self.ivars().file.borrow_mut() = file.clone();
            let url = file.as_deref().map(part).and_then(NSURL::from_file_path);
            if let Some(engine) = engine {
                engine.emit(match file {
                    Some(file) => Event::DownloadStarted { page, address, file },
                    // The folder is gone.
                    None => {
                        let file_name = Some(Untrusted::new(name));
                        Event::DownloadBlocked { page, address, file_name, expected: true }
                    }
                });
            }
            // Null means "do not save it".
            let url = url.as_ref().map_or(std::ptr::null(), Retained::as_ptr);
            decide.call((url.cast_mut(),));
        }

        #[unsafe(method(downloadDidFinish:))]
        fn finished(&self, download: &WKDownload) {
            self.end(download, None);
        }

        #[unsafe(method(download:didFailWithError:resumeData:))]
        fn failed(&self, download: &WKDownload, error: &NSError, _resume: Option<&NSData>) {
            self.end(download, Some(error));
        }
    }
);

impl Saver {
    fn end(&self, download: &WKDownload, error: Option<&NSError>) {
        let Some(engine) = self.ivars().engine.upgrade() else { return };
        // Keeps this object until the end of this function.
        let mut active = engine.downloads.active.borrow_mut();
        let _own: Vec<_> = active.extract_if(.., |saver| std::ptr::eq(&**saver, self)).collect();
        drop(active);
        let (page, file) = (self.ivars().page, self.ivars().file.take());
        engine.emit(match file {
            Some(file) => {
                // If nothing has arrived, WebKit has made no file. So if there is one, another
                // program has taken the name in the meantime.
                if error.is_some() && download.progress().completedUnitCount() > 0 {
                    let _ = std::fs::remove_file(part(&file));
                }
                let error = match error {
                    Some(error) => Some(error.localizedDescription().to_string()),
                    None => finish(&file),
                };
                Event::DownloadEnded { page, file, error }
            }
            // It is a page load now, or we did not want it.
            None if error.is_some_and(|error| error.code() == NSURLErrorCancelled) => return,
            None => {
                // SAFETY: A plain getter, on the main thread.
                let request = unsafe { download.originalRequest() };
                let address = Untrusted::new(url_text(request.and_then(|r| r.URL())));
                Event::DownloadBlocked { page, address, file_name: None, expected: true }
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_safe() {
        let long = "ü".repeat(300);
        for (suggested, name, end) in [
            ("report.pdf", "report", ".pdf"),
            ("a.tar.gz", "a.tar", ".gz"),
            ("no ending", "no ending", ""),
            ("../../.ssh/authorized_keys", "authorized_keys", ""),
            ("..\\..\\run.bat", "run", ".bat"),
            ("/etc/passwd", "passwd", ""),
            (".zshrc", "zshrc", ""),
            ("...", "download", ""),
            ("", "download", ""),
            (".", "download", ""),
            ("a:b.txt", "a-b", ".txt"),
            ("photo\u{202e}gpj.app", "photogpj", ".app"),
            ("a\n\tb.txt", "a b", ".txt"),
            (&format!("{long}.zip"), &long[..200], ".zip"),
        ] {
            assert_eq!(clean_name(suggested), (name.to_owned(), end.to_owned()), "{suggested:?}");
        }
    }

    #[test]
    fn never_takes_a_name_that_exists() {
        let folder = std::env::temp_dir().join(format!("queen-names-{}", std::process::id()));
        std::fs::create_dir_all(&folder).expect("temporary folder");
        let downloads = Downloads::default();
        assert_eq!(downloads.place("a.txt"), None, "no folder is set");
        *downloads.folder.borrow_mut() = Some(folder.clone());
        for name in ["a.txt", "a 2.txt", "a 3.txt"] {
            assert_eq!(downloads.place("a.txt"), Some(folder.join(name)));
            // A link that leads nowhere also counts.
            std::os::unix::fs::symlink("/nowhere/at/all", folder.join(name)).expect("link");
        }
        std::fs::remove_dir_all(&folder).expect("remove temporary folder");
        assert_eq!(downloads.place("a.txt"), None, "the folder is gone");
    }
}

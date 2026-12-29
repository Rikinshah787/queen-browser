// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What the browser remembers for the user: visited pages and bookmarks.
//!
//! Two text files that only the user can read. Each line is one page: the time in
//! seconds since 1970, the address and the title. Nothing here is ever sent anywhere.

use std::fs;
use std::io::{self, ErrorKind, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use queen_engine::WebAddress;

const HISTORY_SECONDS: u64 = 90 * 24 * 60 * 60;
/// A page that opens itself again and again must not fill the disk.
const MAX_HISTORY: usize = 20_000;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub time: u64,
    /// Without a user name or password.
    pub address: WebAddress,
    /// One clean line. It can be empty.
    pub title: String,
}

/// Without a folder it writes nothing, and it does not remember visits at all.
#[derive(Debug, Default)]
pub struct Library {
    folder: Option<PathBuf>,
    /// Oldest first. Each address is there once.
    history: Vec<Entry>,
    /// Shared with the window, which gets it again and again.
    bookmarks: Rc<Vec<Entry>>,
}

impl Library {
    /// Reads both files and forgets visits that are too old.
    pub fn open(folder: &Path, now: u64) -> io::Result<Self> {
        let mut library = Self { folder: Some(folder.to_owned()), ..Self::default() };
        for line in read(&folder.join("history"))?.lines() {
            library.history.extend(parse(line).filter(|e| e.time + HISTORY_SECONDS > now));
        }
        // Only the last visit of a page counts.
        library
            .history
            .sort_by(|a, b| a.address.as_str().cmp(b.address.as_str()).then(b.time.cmp(&a.time)));
        library.history.dedup_by(|a, b| a.address == b.address);
        library.history.sort_by_key(|entry| entry.time);
        let bookmarks = read(&folder.join("bookmarks"))?;
        library.bookmarks = Rc::new(bookmarks.lines().filter_map(parse).collect());
        // Only tidying. If the disk is full, the old file stays, and nothing else is lost.
        let _ = library.write("history", &library.history);
        Ok(library)
    }

    pub fn bookmarks(&self) -> &Rc<Vec<Entry>> {
        &self.bookmarks
    }

    pub fn visited(&mut self, address: &WebAddress, title: &str, now: u64) -> io::Result<()> {
        let Some(folder) = &self.folder else { return Ok(()) };
        let Some(entry) = entry(address, title, now) else { return Ok(()) };
        // One more line is enough. Old ones go at the next start.
        write_line(&folder.join("history"), &entry)?;
        self.history.retain(|old| old.address != entry.address);
        self.history.push(entry);
        if self.history.len() > MAX_HISTORY {
            self.history.drain(..MAX_HISTORY / 10);
            self.write("history", &self.history)?;
        }
        Ok(())
    }

    /// The pages that were visited last, the newest first.
    pub fn recent(&self, max: usize) -> Vec<Entry> {
        self.history.iter().rev().take(max).cloned().collect()
    }

    pub fn clear_history(&mut self) -> io::Result<()> {
        self.history.clear();
        self.write("history", &[])
    }

    pub fn is_bookmarked(&self, address: &WebAddress) -> bool {
        entry(address, "", 0).is_some_and(|e| self.bookmarks.iter().any(|b| b.address == e.address))
    }

    /// Adds the page, or removes it if it is there.
    pub fn toggle_bookmark(
        &mut self,
        address: &WebAddress,
        title: &str,
        now: u64,
    ) -> io::Result<()> {
        let Some(entry) = entry(address, title, now) else { return Ok(()) };
        let bookmarks = Rc::make_mut(&mut self.bookmarks);
        let before = bookmarks.len();
        bookmarks.retain(|old| old.address != entry.address);
        if bookmarks.len() == before {
            bookmarks.push(entry);
        }
        self.write("bookmarks", &self.bookmarks)
    }

    /// Up to `max` pages that contain every typed word in the address or title. First
    /// come sites whose name starts with the text, then bookmarks, then recent visits.
    pub fn suggest(&self, typed: &str, max: usize) -> Vec<Entry> {
        let typed = typed.trim().to_lowercase();
        let typed = without_scheme(&typed);
        let words: Vec<_> = typed.split_whitespace().collect();
        if words.is_empty() {
            return Vec::new();
        }
        let found = |entry: &&Entry| {
            let text = format!("{} {}", without_scheme(entry.address.as_str()), entry.title);
            let text = text.to_lowercase();
            words.iter().all(|word| text.contains(word))
        };
        let rank = |entry: &Entry, bookmarked: bool| {
            let site = without_scheme(entry.address.as_str());
            let site = site.strip_prefix("www.").unwrap_or(site);
            (site.starts_with(typed), bookmarked, entry.time)
        };
        let bookmarks = self.bookmarks.iter().filter(found).map(|e| (rank(e, true), e));
        let visits = self.history.iter().rev().filter(found);
        let visits = visits.filter(|e| !self.bookmarks.iter().any(|b| b.address == e.address));
        let mut all: Vec<_> = bookmarks.chain(visits.map(|e| (rank(e, false), e))).collect();
        all.sort_by(|(a, _), (b, _)| b.cmp(a));
        all.into_iter().take(max).map(|(_, entry)| entry.clone()).collect()
    }

    fn write(&self, name: &str, entries: &[Entry]) -> io::Result<()> {
        let Some(folder) = &self.folder else { return Ok(()) };
        let lines: String = entries.iter().map(line).collect();
        write_private(&folder.join(name), &lines)
    }
}

/// Only web pages are worth remembering.
fn entry(address: &WebAddress, title: &str, time: u64) -> Option<Entry> {
    let address = WebAddress::parse(&address.display()).ok().filter(|a| !a.is_blank())?;
    Some(Entry { time, address, title: title.replace(['\n', '\r'], " ").trim().to_owned() })
}

fn line(entry: &Entry) -> String {
    format!("{} {} {}\n", entry.time, entry.address.as_str(), entry.title)
}

/// A line that we do not understand is left out.
fn parse(line: &str) -> Option<Entry> {
    let mut parts = line.splitn(3, ' ');
    let time = parts.next()?.parse().ok()?;
    entry(&WebAddress::parse(parts.next()?).ok()?, parts.next().unwrap_or_default(), time)
}

fn without_scheme(address: &str) -> &str {
    address.split_once("://").map_or(address, |(_, rest)| rest)
}

/// The text of a file. A file that is not there is empty.
pub fn read(file: &Path) -> io::Result<String> {
    match fs::read(file) {
        Ok(bytes) => Ok(String::from_utf8_lossy(&bytes).into_owned()),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(String::new()),
        Err(error) => Err(error),
    }
}

/// Replaces a file. Only the user can read it, and after a crash either the old or the
/// new file is complete.
pub fn write_private(file: &Path, text: &str) -> io::Result<()> {
    let new = file.with_extension("new");
    let mut options = fs::OpenOptions::new();
    options.write(true).create(true).truncate(true).mode(0o600);
    options.open(&new)?.write_all(text.as_bytes())?;
    fs::rename(&new, file)
}

fn write_line(file: &Path, entry: &Entry) -> io::Result<()> {
    let mut options = fs::OpenOptions::new();
    options.append(true).create(true).mode(0o600);
    options.open(file)?.write_all(line(entry).as_bytes())
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::PermissionsExt;

    use super::*;

    const DAY: u64 = 24 * 60 * 60;

    fn address(text: &str) -> WebAddress {
        WebAddress::parse(text).expect(text)
    }

    fn found(library: &Library, typed: &str) -> Vec<String> {
        library.suggest(typed, 6).iter().map(|e| e.address.as_str().to_owned()).collect()
    }

    #[test]
    fn pages_are_found_again_after_a_restart() {
        let folder = std::env::temp_dir().join(format!("queen-library-{}", std::process::id()));
        fs::create_dir_all(&folder).expect("test folder");
        let mut library = Library::open(&folder, 100 * DAY).expect("open");
        let visit = |library: &mut Library, text: &str, title: &str, day: u64| {
            library.visited(&address(text), title, day * DAY).expect("write");
        };
        visit(&mut library, "https://old.test/", "Old news", 5);
        visit(&mut library, "https://a.test/tea", "Green tea\nand more", 99);
        visit(&mut library, "https://kim:secret@b.test/", "", 99);
        visit(&mut library, "https://a.test/tea", "Black tea", 100);
        visit(&mut library, "about:blank", "", 100);
        library.toggle_bookmark(&address("https://c.test/"), "Tea house", DAY).expect("write");

        let mut library = Library::open(&folder, 100 * DAY).expect("open");
        assert_eq!(found(&library, "tea"), ["https://c.test/", "https://a.test/tea"]);
        assert_eq!(library.suggest("black", 6)[0].title, "Black tea");
        assert_eq!(found(&library, "b.test"), ["https://b.test/"], "no password is kept");
        assert!(found(&library, "old").is_empty(), "older than 90 days");
        for name in ["history", "bookmarks"] {
            let mode = fs::metadata(folder.join(name)).expect(name).permissions().mode();
            assert_eq!(mode & 0o777, 0o600, "{name}");
        }
        let text = read(&folder.join("history")).expect("history");
        assert_eq!(text.lines().count(), 2, "{text}");

        library.clear_history().expect("write");
        assert_eq!(read(&folder.join("history")).expect("history"), "");
        assert_eq!(found(&library, "tea"), ["https://c.test/"], "bookmarks stay");
        fs::remove_dir_all(&folder).expect("remove test folder");
    }

    #[test]
    fn a_failed_tidying_does_not_hide_the_bookmarks() {
        let folder = std::env::temp_dir().join(format!("queen-full-{}", std::process::id()));
        // Nothing can be written to the place of the new history, as on a full disk.
        fs::create_dir_all(folder.join("history.new")).expect("test folder");
        fs::write(folder.join("bookmarks"), "1 https://a.test/ A\n").expect("bookmarks");
        let library = Library::open(&folder, DAY).expect("open");
        assert_eq!(library.bookmarks().len(), 1);
        fs::remove_dir_all(&folder).expect("remove test folder");
    }

    #[test]
    fn a_temporary_library_forgets() {
        let mut library = Library::default();
        library.visited(&address("https://a.test/"), "A", 1).expect("nothing to write");
        assert!(found(&library, "a").is_empty());
        library.toggle_bookmark(&address("https://a.test/"), "A", 1).expect("memory");
        assert!(library.is_bookmarked(&address("https://a.test/")));
        library.toggle_bookmark(&address("https://a.test/"), "A", 1).expect("memory");
        assert!(!library.is_bookmarked(&address("https://a.test/")));
    }

    #[test]
    fn the_name_of_a_site_comes_first() {
        let mut library = Library::default();
        for (time, text, title) in [
            (1, "https://www.news.test/", "All of today"),
            (3, "https://a.test/news", "x"),
            (2, "https://b.test/", "Good news"),
        ] {
            library.history.extend(entry(&address(text), title, time));
        }
        let all = ["https://www.news.test/", "https://a.test/news", "https://b.test/"];
        assert_eq!(found(&library, " News"), all);
        assert_eq!(found(&library, "https://www.ne"), all[..1]);
        assert_eq!(found(&library, "good news"), all[2..]);
        assert!(found(&library, "https://").is_empty() && found(&library, "zebra").is_empty());
        assert_eq!(library.suggest("news", 2).len(), 2);
    }

    #[test]
    fn damaged_lines_are_left_out() {
        for line in ["", "x", "1", "1 file:///etc/hosts x", "1 about:blank", "-1 https://a.test/"] {
            assert_eq!(parse(line), None, "{line}");
        }
        assert_eq!(parse("7 https://a.test/").map(|e| e.time), Some(7));
    }
}

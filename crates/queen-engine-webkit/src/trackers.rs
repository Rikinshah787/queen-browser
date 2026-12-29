// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The block list for trackers.
//!
//! The names come from `lists/trackers.txt`. WebKit compiles them into one large file.
//! That takes seconds, so it happens once for each new list, in the background.

use std::cell::RefCell;
use std::iter::successors;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;
use std::time::Duration;

use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2_foundation::{NSData, NSDataCompressionAlgorithm, NSURL};
use objc2_web_kit::{WKContentRuleList, WKContentRuleListStore};

use crate::block::{self, RuleList};
use crate::native::after;

/// One rule for each name. It counts only in the pages of other sites, so everybody can
/// still open the site of a tracker itself.
const RULE: &str = r#"{"trigger":{"url-filter":"^[a-z]+://([^/]*[.@])?NAME[/:]","url-filter-is-case-sensitive":true,"load-type":["third-party"]},"action":{"type":"block"}}"#;

/// The names on the list, sorted. They are read when somebody first needs them.
static NAMES: LazyLock<Vec<&'static str>> = LazyLock::new(|| {
    let text: &'static str = file().and_then(|file| read(&file)).unwrap_or_default().leak();
    text.lines().filter(|line| !line.starts_with('#')).collect()
});

/// The list is packed in the app, and plain text in the source tree. Cargo says where that
/// is, because the program can be in a target folder somewhere else.
fn file() -> Option<PathBuf> {
    let program = std::env::current_exe().ok()?.canonicalize().ok()?;
    let source = std::env::var_os("CARGO_MANIFEST_DIR").map(PathBuf::from).unwrap_or_default();
    let places = |folder: &Path| {
        [folder.join("Resources/trackers.lzfse"), folder.join("lists/trackers.txt")]
    };
    program.ancestors().chain(source.ancestors()).flat_map(places).find(|file| file.is_file())
}

fn is_packed(file: &Path) -> bool {
    file.extension().is_some_and(|end| end == "lzfse")
}

fn read(file: &Path) -> Option<String> {
    let mut bytes = std::fs::read(file).ok()?;
    if is_packed(file) {
        let format = NSDataCompressionAlgorithm::LZFSE;
        let text = NSData::with_bytes(&bytes).decompressedDataUsingAlgorithm_error(format);
        bytes = text.ok()?.to_vec();
    }
    String::from_utf8(bytes).ok()
}

/// The name on the list that covers this host.
pub fn find(host: &str) -> Option<&'static str> {
    let mut names = successors(Some(host), |name| name.split_once('.').map(|(_, rest)| rest));
    names.find_map(|name| NAMES.binary_search(&name).ok()).map(|index| NAMES[index])
}

/// Gets nothing if there is no list.
type Then = Box<dyn FnOnce(Option<&WKContentRuleList>)>;

enum State {
    /// With everyone who waits for it.
    Compiling(Vec<Then>),
    Ready(Retained<WKContentRuleList>),
    Failed,
}

thread_local! {
    /// All engines of this program use the same list. They live on the main thread.
    static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
}

/// Gives the list to `then`: now, or when WebKit has compiled it.
pub fn when_ready(mtm: MainThreadMarker, then: impl FnOnce(Option<&WKContentRuleList>) + 'static) {
    if STATE.with_borrow(Option::is_none) {
        STATE.set(Some(start(mtm).unwrap_or_else(failed)));
    }
    let ready = STATE.with_borrow_mut(|state| match state {
        Some(State::Ready(list)) => Some((list.clone(), then)),
        Some(State::Compiling(waiting)) => {
            waiting.push(Box::new(then));
            None
        }
        _ => None,
    });
    if let Some((list, then)) = ready {
        then(Some(&list));
    }
}

/// True if there is a list. Nothing while WebKit compiles it.
pub fn is_ready() -> Option<bool> {
    STATE.with_borrow(|state| match state {
        Some(State::Compiling(_)) => None,
        state => Some(matches!(state, Some(State::Ready(_)))),
    })
}

/// Waits while WebKit compiles the list. True if there is one now.
pub fn wait() -> bool {
    let is_done = || STATE.with_borrow(|state| !matches!(state, Some(State::Compiling(_))));
    block::run_loop_until(Duration::from_secs(60), is_done);
    STATE.with_borrow(|state| matches!(state, Some(State::Ready(_))))
}

fn failed(problem: String) -> State {
    eprintln!("Trackers are not blocked: {problem}");
    State::Failed
}

fn start(mtm: MainThreadMarker) -> Result<State, String> {
    let file = file().ok_or("the list is missing")?;
    let bytes = std::fs::read(&file).map_err(|error| error.to_string())?;
    let list = RuleList::new(store(mtm), "queen-trackers", (RULE, bytes));
    if let Ok(list) = block::wait(|then| list.look_up(then)) {
        return Ok(State::Ready(list));
    }
    // WebKit reads the rules on this thread, and needs a tenth of a second. The window comes
    // first, and pages wait.
    after(Duration::ZERO, move || {
        let rule = |name: &&str| RULE.replace("NAME", &name.replace('.', r"\\."));
        let rules = format!("[{}]", NAMES.iter().map(rule).collect::<Vec<_>>().join(","));
        list.compile(&rules, Box::new(compiled));
    });
    Ok(State::Compiling(Vec::new()))
}

fn compiled(result: Result<Retained<WKContentRuleList>, String>) {
    let list = result.as_ref().ok().cloned();
    let before = STATE.replace(Some(result.map_or_else(failed, State::Ready)));
    if let Some(State::Compiling(waiting)) = before {
        waiting.into_iter().for_each(|then| then(list.as_deref()));
    }
}

/// Where WebKit keeps compiled lists. For the app, that is the normal place in the user's
/// Library. A program from the source tree uses the `target` folder: test programs get a
/// new name with each build, and each name has its own place in the Library.
pub fn store(mtm: MainThreadMarker) -> Retained<WKContentRuleListStore> {
    let in_source_tree = || {
        let file = file().filter(|file| !is_packed(file))?;
        let folder = file.ancestors().nth(2)?.join("target/lists");
        std::fs::create_dir_all(&folder).ok()?;
        // SAFETY: On the main thread, with the address of a folder that exists.
        unsafe {
            WKContentRuleListStore::storeWithURL(Some(&*NSURL::from_directory_path(&folder)?), mtm)
        }
    };
    // SAFETY: On the main thread.
    in_source_tree()
        .or_else(|| unsafe { WKContentRuleListStore::defaultStore(mtm) })
        .expect("WebKit has a store for block lists")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn list_is_usable() {
        assert!((50_000..150_000).contains(&NAMES.len()), "{} names", NAMES.len());
        assert!(NAMES.is_sorted());
        // Other characters could have a meaning in the rules.
        let is_plain = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || "._-".contains(c);
        for name in NAMES.iter() {
            assert!(name.contains('.') && name.chars().all(is_plain), "{name:?}");
        }
    }

    #[test]
    fn finds_names_and_hosts_below_them() {
        for host in ["google-analytics.com", "www.google-analytics.com", "a.b.google-analytics.com"]
        {
            assert_eq!(find(host), Some("google-analytics.com"), "{host}");
        }
        for host in ["xgoogle-analytics.com", "google-analytics.com.example", "com", "", "."] {
            assert_eq!(find(host), None, "{host}");
        }
    }

    /// `scripts/bundle.sh` packs the list with this program.
    #[test]
    fn packed_list_is_the_same() {
        let plain = file().expect("the list");
        let packed = std::env::temp_dir().join(format!("queen-{}.lzfse", std::process::id()));
        let status = std::process::Command::new("/usr/bin/compression_tool")
            .args(["-encode", "-a", "lzfse", "-i"])
            .arg(&plain)
            .arg("-o")
            .arg(&packed)
            .status();
        let (before, after) = (read(&plain), read(&packed));
        std::fs::remove_file(&packed).expect("remove temporary file");
        assert!(status.expect("compression_tool").success());
        assert!(before.is_some() && before == after);
    }
}

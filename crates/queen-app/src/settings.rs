// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! User settings. A small text file with `name = value` lines:
//! `~/Library/Application Support/<bundle id>/settings.conf`.

use std::io;
use std::path::{Path, PathBuf};

use queen_engine::{AddressRefused, Exceptions, WebAddress};

use crate::library::{read, write_private};

/// Where the address bar sends words that are not an address.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SearchEngine {
    /// An `https` address with `{query}` in it.
    template: String,
}

const QUERY: &str = "{query}";
const KNOWN: [(&str, &str); 3] = [
    ("DuckDuckGo", "https://duckduckgo.com/?q={query}"),
    ("Startpage", "https://www.startpage.com/sp/search?query={query}"),
    ("Mojeek", "https://www.mojeek.com/search?q={query}"),
];

impl Default for SearchEngine {
    /// DuckDuckGo says that it does not keep a search history for its visitors.
    fn default() -> Self {
        Self { template: KNOWN[0].1.to_owned() }
    }
}

impl SearchEngine {
    /// A known name, or an `https` address with `{query}` after the host.
    pub fn parse(value: &str) -> Option<Self> {
        if let Some((_, template)) = KNOWN.iter().find(|(name, _)| name.to_lowercase() == value) {
            return Some(Self { template: (*template).to_owned() });
        }
        let engine = Self { template: value.to_owned() };
        let (one, two) = (engine.address("a").ok()?, engine.address("b").ok()?);
        let valid = value.contains(QUERY) && one.is_encrypted() && one.same_origin(&two);
        valid.then_some(engine)
    }

    pub fn address(&self, words: &str) -> Result<WebAddress, AddressRefused> {
        let words: String = url::form_urlencoded::byte_serialize(words.as_bytes()).collect();
        WebAddress::parse(&self.template.replace(QUERY, &words))
    }

    /// Who gets the words, so that the user knows it before typing.
    pub fn name(&self) -> String {
        let known = KNOWN.iter().find(|(_, template)| *template == self.template);
        let host = || self.address("").ok().and_then(|address| address.host()).unwrap_or_default();
        known.map_or_else(host, |(name, _)| (*name).to_owned())
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Settings {
    pub search: SearchEngine,
    /// Open the tabs of the last time again.
    pub restore: bool,
    /// Sites with a protection turned off.
    pub exceptions: Exceptions,
}

impl Settings {
    /// A missing file means the defaults. Anything we do not understand keeps
    /// its default and is reported, so that a mistake is never silent.
    pub fn load(file: &Path) -> (Self, Vec<String>) {
        match read(file) {
            Ok(text) => Self::parse(&text),
            Err(error) => (Self::default(), vec![format!("Settings not read: {error}")]),
        }
    }

    fn parse(text: &str) -> (Self, Vec<String>) {
        let (mut settings, mut problems) = (Self::default(), Vec::new());
        let lines = text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#'));
        for line in lines {
            let (name, value) = split(line);
            let known = match name {
                "search" => SearchEngine::parse(value).map(|search| settings.search = search),
                "restore" => match value {
                    "yes" => Some(true),
                    "no" => Some(false),
                    _ => None,
                }
                .map(|restore| settings.restore = restore),
                "allow_trackers" => hosts(value).map(|h| settings.exceptions.trackers = h),
                "allow_calls" => hosts(value).map(|h| settings.exceptions.calls = h),
                _ => None,
            };
            if known.is_none() {
                problems.push(format!("Settings: this line was not understood: {line:?}"));
            }
        }
        (settings, problems)
    }

    /// Writes only the exceptions. People may keep notes in this file, so every other
    /// line stays as it is.
    pub fn save_exceptions(&self, file: &Path) -> io::Result<()> {
        let mut text = read(file)?;
        for (name, hosts) in
            [("allow_trackers", &self.exceptions.trackers), ("allow_calls", &self.exceptions.calls)]
        {
            text = with_line(&text, name, &hosts.join(" "));
        }
        write_private(file, &text)
    }
}

fn split(line: &str) -> (&str, &str) {
    let (name, value) = line.split_once('=').unwrap_or((line, ""));
    (name.trim(), value.trim())
}

/// Host names with spaces between them.
fn hosts(value: &str) -> Option<Vec<String>> {
    let host = |name: &str| {
        let host = WebAddress::parse(&format!("https://{name}/")).ok()?.host()?;
        (host == name).then_some(host)
    };
    value.split_whitespace().map(host).collect()
}

/// The same text with one setting changed. Without a value, its line goes.
fn with_line(text: &str, name: &str, value: &str) -> String {
    let others = text.lines().filter(|line| split(line).0 != name);
    let mut text: String = others.map(|line| format!("{line}\n")).collect();
    if !value.is_empty() {
        text += &format!("{name} = {value}\n");
    }
    text
}

pub fn folder(bundle_id: &str) -> Option<PathBuf> {
    Some(std::env::home_dir()?.join("Library/Application Support").join(bundle_id))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_search_is_private_and_encrypted() {
        let address = SearchEngine::default().address("a&b=c d/é#").expect("address");
        assert_eq!(address.as_str(), "https://duckduckgo.com/?q=a%26b%3Dc+d%2F%C3%A9%23");
    }

    #[test]
    fn search_settings() {
        for (name, _) in KNOWN {
            assert_eq!(
                SearchEngine::parse(&name.to_lowercase()).map(|e| e.name()),
                Some(name.into())
            );
        }
        let own = SearchEngine::parse("https://s.example/?q={query}").expect("own engine");
        assert_eq!(own.name(), "s.example");
        for bad in [
            "",
            "other",
            "http://s.example/?q={query}",
            "https://s.example/",
            "https://{query}.example/",
        ] {
            assert!(SearchEngine::parse(bad).is_none(), "{bad}");
        }
    }

    #[test]
    fn file_format() {
        let (settings, problems) = Settings::parse("# note\n\nsearch = mojeek\n");
        assert_eq!(settings.search, SearchEngine::parse("mojeek").expect("known"));
        assert!(problems.is_empty());
        let (settings, problems) = Settings::parse("search = x\ncolour = red\nnonsense");
        assert_eq!((settings, problems.len()), (Settings::default(), 3));
    }

    #[test]
    fn sites_and_tabs() {
        let text = "restore = yes\nallow_trackers = a.test b.test\nallow_calls=\n";
        let (settings, problems) = Settings::parse(text);
        assert_eq!((settings.restore, problems.len()), (true, 0));
        assert_eq!(settings.exceptions.trackers, ["a.test", "b.test"]);
        for bad in ["restore = maybe", "allow_calls = https://a.test", "allow_trackers = A.test"] {
            assert_eq!(Settings::parse(bad).1.len(), 1, "{bad}");
        }
    }

    #[test]
    fn a_change_keeps_the_notes_of_the_user() {
        let text = "# mine\nallow_calls = a.test\nsearch = mojeek";
        let text = with_line(text, "allow_calls", "a.test b.test");
        assert_eq!(text, "# mine\nsearch = mojeek\nallow_calls = a.test b.test\n");
        assert_eq!(with_line(&text, "allow_calls", ""), "# mine\nsearch = mojeek\n");
    }

    #[test]
    fn missing_file_is_fine() {
        let (settings, problems) = Settings::load(Path::new("/nonexistent/settings.conf"));
        assert_eq!((settings, problems.len()), (Settings::default(), 0));
    }
}

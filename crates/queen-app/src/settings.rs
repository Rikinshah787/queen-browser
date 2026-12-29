// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! User settings. A small text file with `name = value` lines:
//! `~/Library/Application Support/<bundle id>/settings.conf`.

use std::path::{Path, PathBuf};

use queen_engine::{AddressRefused, WebAddress};

/// Where the address bar sends words that are not an address.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SearchEngine {
    /// An `https` address with `{query}` in it.
    template: String,
}

const QUERY: &str = "{query}";
const KNOWN: [(&str, &str); 3] = [
    ("duckduckgo", "https://duckduckgo.com/?q={query}"),
    ("startpage", "https://www.startpage.com/sp/search?query={query}"),
    ("mojeek", "https://www.mojeek.com/search?q={query}"),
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
        if let Some((_, template)) = KNOWN.iter().find(|(name, _)| *name == value) {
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
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Settings {
    pub search: SearchEngine,
}

impl Settings {
    /// A missing file means the defaults. Anything we do not understand keeps
    /// its default and is reported, so that a mistake is never silent.
    pub fn load(file: &Path) -> (Self, Vec<String>) {
        match std::fs::read_to_string(file) {
            Ok(text) => Self::parse(&text),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Default::default(),
            Err(error) => (Self::default(), vec![format!("Settings not read: {error}")]),
        }
    }

    fn parse(text: &str) -> (Self, Vec<String>) {
        let (mut settings, mut problems) = (Self::default(), Vec::new());
        let lines = text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#'));
        for line in lines {
            let (name, value) = line.split_once('=').unwrap_or((line, ""));
            match (name.trim(), SearchEngine::parse(value.trim())) {
                ("search", Some(search)) => settings.search = search,
                ("search", None) => problems.push("Settings: unknown search engine".into()),
                (name, _) => problems.push(format!("Settings: unknown name {name:?}")),
            }
        }
        (settings, problems)
    }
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
            assert!(SearchEngine::parse(name).is_some(), "{name}");
        }
        assert!(SearchEngine::parse("https://s.example/?q={query}").is_some());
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
    fn missing_file_is_fine() {
        let (settings, problems) = Settings::load(Path::new("/nonexistent/settings.conf"));
        assert_eq!((settings, problems.len()), (Settings::default(), 0));
    }
}

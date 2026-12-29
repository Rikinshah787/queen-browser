// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What the text in the address bar means.

use queen_engine::{AddressRefused, WebAddress};
use url::Host;

use crate::settings::SearchEngine;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Input {
    Empty,
    Address(WebAddress),
    /// Ordinary words, to look up with the search engine.
    Search(String),
    Refused(AddressRefused),
}

/// Schemes that people or attackers use, but that we do not load. Text that
/// starts with one of these is never sent to a search engine.
const REFUSED_SCHEMES: [&str; 16] = [
    "about",
    "blob",
    "chrome",
    "data",
    "facetime",
    "file",
    "ftp",
    "itms-apps",
    "javascript",
    "mailto",
    "sms",
    "ssh",
    "tel",
    "vbscript",
    "view-source",
    "ws",
];

pub fn parse(text: &str) -> Input {
    let text = text.trim();
    if text.is_empty() {
        return Input::Empty;
    }
    if let Some((scheme, rest)) = split_scheme(text) {
        let scheme = scheme.to_ascii_lowercase();
        let refused = REFUSED_SCHEMES.contains(&scheme.as_str());
        if refused || rest.starts_with("//") || scheme == "http" || scheme == "https" {
            return match WebAddress::parse(text) {
                Ok(address) => Input::Address(address),
                Err(reason) => Input::Refused(reason),
            };
        }
    }
    match bare_address(text) {
        Some(address) => Input::Address(address),
        None => Input::Search(text.to_owned()),
    }
}

/// The address to load for `text`, or `None` if there is nothing to load.
pub fn resolve(text: &str, search: &SearchEngine) -> Result<Option<WebAddress>, AddressRefused> {
    match parse(text) {
        Input::Empty => Ok(None),
        Input::Address(address) => Ok(Some(address)),
        Input::Search(words) => search.address(&words).map(Some),
        Input::Refused(reason) => Err(reason),
    }
}

fn split_scheme(text: &str) -> Option<(&str, &str)> {
    let (scheme, rest) = text.split_once(':')?;
    let valid = scheme.starts_with(|c: char| c.is_ascii_alphabetic())
        && scheme.bytes().all(|b| b.is_ascii_alphanumeric() || b"+-.".contains(&b));
    valid.then_some((scheme, rest))
}

/// An address without a scheme, such as `example.com/page` or `localhost:3000`.
fn bare_address(text: &str) -> Option<WebAddress> {
    if text.contains(char::is_whitespace) {
        return None;
    }
    let host_and_port = text.split(['/', '?', '#']).next()?;
    // An e-mail address is not a web address.
    if host_and_port.is_empty() || host_and_port.contains('@') {
        return None;
    }
    let address = WebAddress::parse(&format!("https://{text}")).ok()?;
    let host = address.as_str().strip_prefix("https://")?;
    let host = Host::parse(split_port(host.split('/').next()?)).ok()?;
    match &host {
        // `3.14` and `42` are numbers, although an address parser accepts them.
        Host::Ipv4(ip) if split_port(host_and_port) != ip.to_string() => return None,
        Host::Ipv4(_) | Host::Ipv6(_) => {}
        Host::Domain(name) if is_local_name(name) => {}
        Host::Domain(name) => {
            let (rest, last) = name.trim_end_matches('.').rsplit_once('.')?;
            let real = last.len() >= 2 && !last.bytes().any(|b| b.is_ascii_digit());
            if rest.split('.').any(str::is_empty) || !(real || last.starts_with("xn--")) {
                return None;
            }
        }
    }
    if uses_plain_http(&host) {
        return WebAddress::parse(&format!("http://{text}")).ok();
    }
    Some(address)
}

fn split_port(host: &str) -> &str {
    match host.rsplit_once(':') {
        Some((name, port)) if port.bytes().all(|b| b.is_ascii_digit()) => name,
        _ => host,
    }
}

fn is_local_name(name: &str) -> bool {
    name == "localhost" || name.ends_with(".localhost")
}

/// Hosts that usually have no certificate: this Mac, and addresses given as
/// numbers. For everything else we try `https`.
///
/// HTTPS-first is planned for phase 2. It must leave loopback addresses alone
/// (`localhost`, `127.0.0.0/8`, `::1`), also when they are links or typed with
/// `http://`. Local development and our own benchmarks depend on them, and that
/// traffic never leaves the Mac.
fn uses_plain_http(host: &Host<String>) -> bool {
    match host {
        Host::Domain(name) => is_local_name(name),
        Host::Ipv4(_) | Host::Ipv6(_) => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[track_caller]
    fn opens(text: &str, address: &str) {
        match parse(text) {
            Input::Address(a) => assert_eq!(a.as_str(), address, "{text}"),
            other => panic!("{text}: {other:?}"),
        }
    }

    #[test]
    fn complete_addresses() {
        opens("https://example.com/a?b#c", "https://example.com/a?b#c");
        opens("  HTTP://Example.com ", "http://example.com/");
        opens("about:blank", "about:blank");
    }

    #[test]
    fn addresses_without_a_scheme() {
        opens("example.com", "https://example.com/");
        opens("example.com/a b".split(' ').next().unwrap_or(""), "https://example.com/a");
        opens("news.example.co.uk:8443/x?y=1", "https://news.example.co.uk:8443/x?y=1");
        opens("bücher.example", "https://xn--bcher-kva.example/");
        opens("localhost", "http://localhost/");
        opens("localhost:3000/a", "http://localhost:3000/a");
        opens("app.localhost:3000", "http://app.localhost:3000/");
        opens("127.0.0.1:8080", "http://127.0.0.1:8080/");
        opens("192.168.1.1/admin", "http://192.168.1.1/admin");
        opens("[::1]:8080/", "http://[::1]:8080/");
    }

    #[test]
    fn words_are_searches() {
        for text in [
            "rust",
            "rust browser",
            "what is example.com",
            "3.14",
            "42",
            "1.2.3",
            "a..b",
            "me@example.com",
            "c++",
            "site:example.com",
            "std::vec",
            "e.g.",
            "?",
            "/etc/hosts",
            "define:word",
            "how to: cook",
        ] {
            assert_eq!(parse(text), Input::Search(text.into()), "{text}");
        }
        assert_eq!(parse("  "), Input::Empty);
    }

    #[test]
    fn other_schemes_are_refused_and_not_searched() {
        for text in [
            "javascript:alert(1)",
            "JAVASCRIPT:alert(1)",
            "javascript: alert(1)",
            "file:///etc/passwd",
            "file:/etc/passwd",
            "data:text/html,<b>x",
            "about:config",
            "ftp://example.com",
            "ssh://me:secret@example.com",
            "mailto:a@example.com",
            "x-apple.systempreferences://x",
            "chrome://settings",
            "view-source:https://a.com",
        ] {
            let result = parse(text);
            assert!(
                matches!(result, Input::Refused(AddressRefused::Scheme(_))),
                "{text}: {result:?}"
            );
        }
        for text in ["https://", "http://a b.com/", "https://exa mple.com"] {
            assert!(matches!(parse(text), Input::Refused(_)), "{text}");
        }
    }
}

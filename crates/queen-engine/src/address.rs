// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Addresses that the browser may load.

use std::fmt;

use url::Url;

/// An address that is safe to load: `http`, `https` or exactly `about:blank`.
/// No other scheme can be put in this type.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct WebAddress(Url);

/// Why a string is not a [`WebAddress`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AddressRefused {
    /// It is not a complete address.
    Invalid,
    /// It is a valid address with a scheme that we do not load.
    Scheme(String),
}

impl fmt::Display for AddressRefused {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Invalid => write!(f, "not a valid web address"),
            Self::Scheme(scheme) => write!(f, "{scheme}: addresses are not allowed"),
        }
    }
}

impl std::error::Error for AddressRefused {}

impl WebAddress {
    pub fn parse(text: &str) -> Result<Self, AddressRefused> {
        Self::from_url(Url::parse(text).map_err(|_| AddressRefused::Invalid)?)
    }

    pub fn from_url(url: Url) -> Result<Self, AddressRefused> {
        match url.scheme() {
            "http" | "https" if url.has_host() => Ok(Self(url)),
            "about" if url.as_str() == "about:blank" => Ok(Self(url)),
            scheme => Err(AddressRefused::Scheme(scheme.chars().take(32).collect())),
        }
    }

    pub fn blank() -> Self {
        // A constant that the tests cover, so this cannot depend on page content.
        Self(Url::parse("about:blank").expect("about:blank is a valid address"))
    }

    pub fn is_blank(&self) -> bool {
        self.0.scheme() == "about"
    }

    pub fn has_fragment(&self) -> bool {
        self.0.fragment().is_some()
    }

    /// True if the addresses differ at most in the part after `#`.
    pub fn same_document(&self, other: &Self) -> bool {
        let [mut a, mut b] = [self.0.clone(), other.0.clone()];
        a.set_fragment(None);
        b.set_fragment(None);
        a == b
    }

    /// True for `https`. It says nothing about who runs the site.
    pub fn is_encrypted(&self) -> bool {
        self.0.scheme() == "https"
    }

    /// The complete address, to give to an engine.
    pub fn as_str(&self) -> &str {
        self.0.as_str()
    }

    /// The host as it is really looked up, with a port if it is unusual.
    /// International names stay in their `xn--` form, so that look-alike letters
    /// cannot imitate another site.
    pub fn host(&self) -> Option<String> {
        let host = self.0.host_str()?;
        Some(match self.0.port() {
            Some(port) => format!("{host}:{port}"),
            None => host.to_owned(),
        })
    }

    /// The address for our own interface. A user name in the address is left out,
    /// because `https://bank.com@evil.com` goes to `evil.com`.
    pub fn display(&self) -> String {
        if self.0.username().is_empty() && self.0.password().is_none() {
            return self.0.to_string();
        }
        let mut url = self.0.clone();
        // Both calls only fail for addresses without a host, and those have no user name.
        let _ = url.set_username("");
        let _ = url.set_password(None);
        url.to_string()
    }

    pub fn same_origin(&self, other: &Self) -> bool {
        // `about:blank` has an opaque origin, which equals nothing.
        self.0.origin() == other.0.origin()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ok(text: &str) -> WebAddress {
        WebAddress::parse(text).expect(text)
    }

    #[test]
    fn accepts_only_the_three_kinds() {
        for text in ["http://a.test/", "https://a.test/x?y#z", "about:blank"] {
            ok(text);
        }
        for text in [
            "file:///etc/passwd",
            "javascript:alert(1)",
            "data:text/html,hi",
            "blob:https://a.test/1",
            "about:srcdoc",
            "about:blank#x",
            "ftp://a.test/",
            "mailto:a@a.test",
            "view-source:https://a.test/",
            "x-apple.systempreferences:",
        ] {
            assert!(matches!(WebAddress::parse(text), Err(AddressRefused::Scheme(_))), "{text}");
        }
        assert_eq!(WebAddress::parse("a.test"), Err(AddressRefused::Invalid));
    }

    #[test]
    fn scheme_tricks_do_not_help() {
        for text in ["JaVaScRiPt:alert(1)", " java\nscript:alert(1)", "\tfile:///x"] {
            assert!(WebAddress::parse(text).is_err(), "{text:?}");
        }
    }

    #[test]
    fn same_document_ignores_only_the_fragment() {
        let same = |a, b| ok(a).same_document(&ok(b));
        assert!(same("https://a.test/x#1", "https://a.test/x"));
        assert!(!same("https://a.test/x?1", "https://a.test/x"));
        assert!(ok("https://a.test/#").has_fragment() && !ok("https://a.test/").has_fragment());
    }

    #[test]
    fn host_is_the_real_host() {
        let host = |text| ok(text).host().unwrap_or_default();
        assert_eq!(host("https://bank.com@evil.test/bank.com"), "evil.test");
        assert_eq!(host("https://EXAMPLE.test:443/"), "example.test");
        assert_eq!(host("http://a.test:8080/"), "a.test:8080");
        assert_eq!(host("https://аpple.com/"), "xn--pple-43d.com");
        assert_eq!(host("http://0x7f.1/"), "127.0.0.1");
        assert_eq!(ok("about:blank").host(), None);
    }

    #[test]
    fn display_hides_user_names() {
        assert_eq!(ok("https://bank.com:x@evil.test/a").display(), "https://evil.test/a");
    }

    #[test]
    fn origins() {
        assert!(ok("https://a.test/1").same_origin(&ok("https://a.test/2#b")));
        assert!(!ok("https://a.test/").same_origin(&ok("http://a.test/")));
        assert!(!WebAddress::blank().same_origin(&WebAddress::blank()));
    }
}

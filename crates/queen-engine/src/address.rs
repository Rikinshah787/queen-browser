// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Addresses that the browser may load.

use std::fmt;
use std::net::Ipv4Addr;

use url::{Host, Url};

use crate::Reach;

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

    /// Where this address leads, as far as its text tells.
    pub fn reach(&self) -> Reach {
        match self.0.host() {
            Some(Host::Ipv4(ip)) => reach_v4(ip),
            Some(Host::Ipv6(ip)) => match ip.to_ipv4_mapped() {
                Some(ip) => reach_v4(ip),
                None if ip.is_loopback() || ip.is_unspecified() => Reach::ThisComputer,
                None if ip.is_unique_local() || ip.is_unicast_link_local() => Reach::LocalNetwork,
                None => Reach::Public,
            },
            Some(Host::Domain(name)) => {
                let name = name.trim_end_matches('.');
                let ends = |end: &str| name.strip_suffix(end).is_some_and(|n| n.ends_with('.'));
                if name == "localhost" || ends("localhost") {
                    Reach::ThisComputer
                } else if !name.contains('.')
                    || ["local", "internal", "home.arpa"].iter().any(|end| ends(end))
                {
                    // Names like `router` exist only in a local network.
                    Reach::LocalNetwork
                } else {
                    Reach::Public
                }
            }
            None => Reach::Public,
        }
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

    /// True if the host is one of these names, or a subdomain of one. See
    /// [`crate::Exceptions`].
    pub fn is_covered_by(&self, names: &[String]) -> bool {
        let host = self.0.host_str().unwrap_or_default();
        let ends = |name: &str| host.strip_suffix(name).is_some_and(|rest| rest.ends_with('.'));
        names.iter().any(|name| host == name || ends(name))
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

fn reach_v4(ip: Ipv4Addr) -> Reach {
    let [a, b, ..] = ip.octets();
    // `0.x` means this computer. `100.64` to `100.127` is used by providers and VPNs.
    if ip.is_loopback() || a == 0 {
        Reach::ThisComputer
    } else if ip.is_private() || ip.is_link_local() || (a == 100 && (64..128).contains(&b)) {
        Reach::LocalNetwork
    } else {
        Reach::Public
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
    fn names_cover_their_subdomains_only() {
        let names = ["shop.test".to_owned(), "a.b.test".to_owned()];
        for text in ["https://shop.test/", "http://shop.test:81/x", "https://x.y.shop.test/"] {
            assert!(ok(text).is_covered_by(&names), "{text}");
        }
        for text in
            ["https://myshop.test/", "https://b.test/", "https://shop.test.evil/", "about:blank"]
        {
            assert!(!ok(text).is_covered_by(&names), "{text}");
        }
    }

    #[test]
    fn reach_sees_through_other_spellings() {
        for (text, reach) in [
            ("http://127.0.0.1/", Reach::ThisComputer),
            ("http://127.9.9.9/", Reach::ThisComputer),
            ("http://2130706433/", Reach::ThisComputer),
            ("http://0x7f.1/", Reach::ThisComputer),
            ("http://0.0.0.0/", Reach::ThisComputer),
            ("http://[::1]/", Reach::ThisComputer),
            ("http://[::ffff:127.0.0.1]/", Reach::ThisComputer),
            ("http://LOCALHOST./", Reach::ThisComputer),
            ("http://a.localhost/", Reach::ThisComputer),
            ("http://10.1.2.3/", Reach::LocalNetwork),
            ("http://172.31.0.1/", Reach::LocalNetwork),
            ("http://192.168.0.1/", Reach::LocalNetwork),
            ("http://169.254.169.254/", Reach::LocalNetwork),
            ("http://100.64.0.1/", Reach::LocalNetwork),
            ("http://[fe80::1]/", Reach::LocalNetwork),
            ("http://[fd00::1]/", Reach::LocalNetwork),
            ("http://[::ffff:10.0.0.1]/", Reach::LocalNetwork),
            ("http://printer.local/", Reach::LocalNetwork),
            ("http://router/", Reach::LocalNetwork),
            ("http://172.32.0.1/", Reach::Public),
            ("http://1.1.1.1/", Reach::Public),
            ("http://[2606:4700::1]/", Reach::Public),
            ("http://notlocalhost.test/", Reach::Public),
            ("http://local.test/", Reach::Public),
        ] {
            assert_eq!(ok(text).reach(), reach, "{text}");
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

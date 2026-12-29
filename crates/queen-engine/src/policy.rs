// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Rules about which navigations may happen.

use crate::{AddressRefused, PageId, Untrusted, WebAddress};

/// What started a navigation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NavigationCause {
    Link,
    FormSubmit,
    FormResubmit,
    BackForward,
    Reload,
    /// Scripts, redirects, and addresses opened by the browser.
    Other,
}

/// A navigation that is about to happen. Nothing has been sent yet.
#[derive(Clone, Debug)]
pub struct NavigationRequest {
    pub page: PageId,
    pub address: Untrusted<String>,
    pub method: String,
    pub main_frame: bool,
    pub cause: NavigationCause,
    /// Who wants it, as an address without a path. `None` if it is the browser itself,
    /// or if it is not known.
    pub from: Option<WebAddress>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NavigationDecision {
    Allow,
    Block(BlockReason),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BlockReason {
    /// The address is not one that the browser loads.
    Address(AddressRefused),
    /// A public site wanted to open an address on this Mac or in the local network.
    LocalNetwork,
    /// The host application said no. The text is for our own interface.
    Policy(String),
}

/// The rule that always applies, before any other policy. An engine must refuse
/// a navigation that this function refuses, in every frame.
pub fn check_address(address: &str) -> NavigationDecision {
    match WebAddress::parse(address) {
        Ok(_) => NavigationDecision::Allow,
        Err(reason) => NavigationDecision::Block(BlockReason::Address(reason)),
    }
}

/// Where an address leads. A later one is closer to the user.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Reach {
    /// Anything that is not one of the others. A public name can still lead to a
    /// private address, which only the network layer could see.
    Public,
    /// A device in the local network, like a router or a printer.
    LocalNetwork,
    /// A program on this computer.
    ThisComputer,
}

/// Programs and devices close to the user often have no password. So a site may only
/// open addresses that are as far away as the site itself, or further. The user may
/// open every address.
pub fn check_reach(from: Reach, to: &WebAddress) -> NavigationDecision {
    if to.reach() > from {
        NavigationDecision::Block(BlockReason::LocalNetwork)
    } else {
        NavigationDecision::Allow
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sites_cannot_come_closer() {
        let allowed = |from: Reach, to: &str| {
            let to = WebAddress::parse(to).expect(to);
            check_reach(from, &to) == NavigationDecision::Allow
        };
        let (router, here) = ("http://192.168.1.1/", "http://localhost:3000/");
        assert!(allowed(Reach::Public, "https://a.test/"));
        assert!(!allowed(Reach::Public, router) && !allowed(Reach::Public, here));
        assert!(allowed(Reach::LocalNetwork, router) && !allowed(Reach::LocalNetwork, here));
        assert!(allowed(Reach::ThisComputer, here) && allowed(Reach::ThisComputer, router));
    }

    #[test]
    fn base_rule() {
        assert_eq!(check_address("https://a.test/"), NavigationDecision::Allow);
        assert_eq!(check_address("about:blank"), NavigationDecision::Allow);
        for text in ["file:///", "data:,x", "tel:1", "about:config", "", "::"] {
            assert!(matches!(check_address(text), NavigationDecision::Block(_)), "{text}");
        }
    }
}

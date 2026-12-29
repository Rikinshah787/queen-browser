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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base_rule() {
        assert_eq!(check_address("https://a.test/"), NavigationDecision::Allow);
        assert_eq!(check_address("about:blank"), NavigationDecision::Allow);
        for text in ["file:///", "data:,x", "tel:1", "about:config", "", "::"] {
            assert!(matches!(check_address(text), NavigationDecision::Block(_)), "{text}");
        }
    }
}

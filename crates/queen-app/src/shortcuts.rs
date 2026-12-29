// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Keyboard shortcuts. The window checks these before the page sees the key, so
//! a page cannot take them over.

use crate::shell::Command;

/// The command for a key that is pressed with Command and maybe Shift.
pub fn command_for(key: &str, shift: bool) -> Option<Command> {
    Some(match (key.to_ascii_lowercase().as_str(), shift) {
        ("t", false) => Command::NewTab,
        ("w", false) => Command::CloseActiveTab,
        ("l", false) => Command::FocusAddress,
        ("r", false) => Command::Reload,
        (".", false) => Command::Stop,
        ("[", false) => Command::Back,
        ("]", false) => Command::Forward,
        ("[" | "{", true) => Command::PreviousTab,
        ("]" | "}", true) => Command::NextTab,
        ("q", false) => Command::Quit,
        (digit @ ("1" | "2" | "3" | "4" | "5" | "6" | "7" | "8"), false) => {
            Command::SelectNumber(usize::from(digit.as_bytes()[0] - b'1'))
        }
        ("9", false) => Command::SelectLast,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn standard_shortcuts() {
        assert_eq!(command_for("t", false), Some(Command::NewTab));
        assert_eq!(command_for("W", false), Some(Command::CloseActiveTab));
        assert_eq!(command_for("[", false), Some(Command::Back));
        assert_eq!(command_for("{", true), Some(Command::PreviousTab));
        assert_eq!(command_for("1", false), Some(Command::SelectNumber(0)));
        assert_eq!(command_for("8", false), Some(Command::SelectNumber(7)));
    }

    #[test]
    fn other_keys_belong_to_the_page() {
        for (key, shift) in [("c", false), ("v", false), ("t", true), ("", false), ("é", false)] {
            assert_eq!(command_for(key, shift), None, "{key}");
        }
    }
}

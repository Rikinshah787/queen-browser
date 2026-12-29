// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Text that a web page controls.

/// A value that came from a web page. Code must choose how to use it: it is
/// never an instruction and never shown without cleaning.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Untrusted<T>(T);

impl<T> Untrusted<T> {
    pub fn new(value: T) -> Self {
        Self(value)
    }

    /// The raw value. Do not put it in the browser's own interface.
    pub fn raw(&self) -> &T {
        &self.0
    }

    pub fn into_raw(self) -> T {
        self.0
    }
}

impl<T: AsRef<str>> Untrusted<T> {
    /// One line that is safe to show in our own interface. Control characters,
    /// line breaks and invisible characters that reorder text are removed, and
    /// the length is limited to `max_chars`.
    pub fn display_line(&self, max_chars: usize) -> String {
        clean(self.0.as_ref(), max_chars, false)
    }

    /// Like [`Self::display_line`], but keeps line breaks.
    pub fn display_text(&self, max_chars: usize) -> String {
        clean(self.0.as_ref(), max_chars, true)
    }
}

fn clean(text: &str, max_chars: usize, keep_lines: bool) -> String {
    let mut out = String::new();
    let mut count = 0;
    let mut last_was_space = true;
    for c in text.chars() {
        if is_hidden(c) {
            continue;
        }
        let c = match c {
            '\n' if keep_lines => '\n',
            // The last one is a blank character that does not count as a space.
            c if c.is_whitespace() || c.is_control() || c == '\u{2800}' => ' ',
            c => c,
        };
        if c == ' ' && last_was_space {
            continue;
        }
        if count == max_chars {
            out.push('…');
            return out;
        }
        last_was_space = c == ' ' || c == '\n';
        out.push(c);
        count += 1;
    }
    out.truncate(out.trim_end().len());
    out
}

/// Characters that show nothing but can change how nearby text reads.
fn is_hidden(c: char) -> bool {
    matches!(c,
        '\u{00AD}' | '\u{034F}' | '\u{061C}' | '\u{115F}'..='\u{1160}' | '\u{180E}'
        | '\u{200B}'..='\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2060}'..='\u{206F}'
        | '\u{3164}' | '\u{FEFF}' | '\u{FFA0}' | '\u{FFF9}'..='\u{FFFB}'
        | '\u{E0000}'..='\u{E0FFF}')
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(text: &str) -> String {
        Untrusted::new(text).display_line(20)
    }

    #[test]
    fn removes_line_breaks_and_control_characters() {
        assert_eq!(line("a\n\n b\u{7}\tc \u{2800}\u{2800} d"), "a b c d");
    }

    #[test]
    fn removes_characters_that_reverse_text() {
        assert_eq!(line("evil\u{202E}moc.knab"), "evilmoc.knab");
        assert_eq!(line("a\u{200B}b\u{2066}c"), "abc");
    }

    #[test]
    fn limits_length() {
        assert_eq!(line(&"x".repeat(1000)), format!("{}…", "x".repeat(20)));
    }

    #[test]
    fn keeps_other_languages() {
        assert_eq!(line("日本語 العربية"), "日本語 العربية");
    }

    #[test]
    fn display_text_keeps_lines() {
        assert_eq!(Untrusted::new("a\r\nb").display_text(9), "a \nb");
    }
}

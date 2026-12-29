// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Compares texts by their words.

/// The words of a text in small letters, without accents. Chinese and Japanese do not put
/// spaces between words, so there each character counts as one.
pub fn words(text: &str) -> Vec<String> {
    let mut all = Vec::new();
    let mut word = String::new();
    for c in text.chars().flat_map(char::to_lowercase).filter_map(plain).chain([' ']) {
        let alone = matches!(c, '\u{3040}'..='\u{30FF}' | '\u{3400}'..='\u{9FFF}');
        if c.is_alphanumeric() && !alone {
            word.push(c);
            continue;
        }
        if !word.is_empty() {
            all.push(std::mem::take(&mut word));
        }
        if alone {
            all.push(c.into());
        }
    }
    all
}

/// How many different words of `wanted` are in `text`. Small words say little.
pub fn shared(wanted: &[String], text: &str) -> usize {
    let text = words(text);
    wanted.iter().filter(|word| !is_small(word) && has(&text, word)).count()
}

/// True for words like `the`, which are everywhere.
pub fn is_small(word: &str) -> bool {
    const SMALL: &str = "only just show with and the for all any are how what which where when who
        why this that one from you your have has does can not page about article
        nur mit und alle fur zeigen der die das den dem ein eine wie was wer wo wann ist sind von
        diese dieser hier seite worum geht artikel
        seulement avec les des une est sont dans pour que qui quel quelle cette
        solo con los las una del por para como cual ser per che gli della sono pagina articulo articolo
        alleen met een van het voor wat welke";
    (word.is_ascii() && word.len() < 3) || SMALL.split_whitespace().any(|small| small == word)
}

/// True if one of the words in `known` is there.
pub fn has_one_of(text: &[String], known: &str) -> bool {
    words(known).iter().any(|word| text.contains(word))
}

/// If a word is there, also with another short ending: `flight` and `flights`.
pub fn has(text: &[String], word: &str) -> bool {
    text.iter().any(|other| {
        let other = other.as_str();
        let (short, long) = if word.len() < other.len() { (word, other) } else { (other, word) };
        let ending = long.strip_prefix(short).map(str::len);
        ending == Some(0) || (short.len() > 3 && ending.is_some_and(|ending| ending < 3))
    })
}

/// The letter without its accent. Nothing for an accent that stands alone.
fn plain(c: char) -> Option<char> {
    Some(match c {
        '\u{300}'..='\u{36F}' => return None,
        'à'..='å' | 'ā' | 'ă' | 'ą' => 'a',
        'ç' | 'ć' | 'č' => 'c',
        'è'..='ë' | 'ē' | 'ę' | 'ě' => 'e',
        'ğ' => 'g',
        'ì'..='ï' | 'ī' | 'ı' => 'i',
        'ł' => 'l',
        'ñ' | 'ń' | 'ň' => 'n',
        'ò'..='ö' | 'ø' | 'ő' | 'ō' => 'o',
        'ś' | 'ş' | 'š' | 'ș' => 's',
        'ù'..='ü' | 'ū' | 'ů' | 'ű' => 'u',
        'ý' | 'ÿ' => 'y',
        'ź' | 'ż' | 'ž' => 'z',
        'ё' => 'е',
        _ => c,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_of_many_languages() {
        assert_eq!(words("Löschen, bitte! (jetzt)"), ["loschen", "bitte", "jetzt"]);
        assert_eq!(words("İPTAL ET"), ["iptal", "et"]);
        assert_eq!(words("re\u{301}server"), ["reserver"]);
        assert_eq!(words("今すぐ buy"), ["今", "す", "ぐ", "buy"]);
        assert_eq!(words("Удалить $412"), ["удалить", "412"]);
        assert!(words(" ×…→ ").is_empty());
    }

    #[test]
    fn short_words_do_not_count_as_shared() {
        let wanted = words("the price of a flight to Tokyo");
        assert_eq!(shared(&wanted, "Flight to TOKYO"), 2);
        assert_eq!(shared(&wanted, "to of a"), 0);
        assert_eq!(shared(&words("東京"), "東京行き"), 2);
        assert_eq!(shared(&words("lamps and recipes"), "One lamp, one recipe"), 2);
        assert!(!has(&words("book the port"), "booking") && !has(&words("port"), "portable"));
    }
}

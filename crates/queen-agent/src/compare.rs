// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Finds the cheapest, the shortest or the earliest one in a list. Small models cannot
//! compare numbers well, and code can.

use std::collections::BTreeMap;

use crate::hands::Row;
use crate::words::{has, is_small, shared, words};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum By {
    Price,
    Duration,
    Time,
}

/// Which one of a list the user wants.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Best {
    by: By,
    lowest: bool,
}

/// The beginnings of the words that say it.
const LOWEST_PRICE: &str = "cheap gunstig billig barat goedkoop najtan ucuz дешев economic";
const HIGHEST_PRICE: &str = "expensive priciest teuer caro caros duur";
const SHORTEST: &str =
    "shortest fastest quickest schnell kurzest rapide rapido corto snelst kortst";
const EARLIEST: &str = "earliest fruhest vroegst";
const LATEST: &str = "latest spatest laatst";

impl Best {
    pub fn in_request(request: &str) -> Option<Self> {
        let request = words(request);
        let says = |known: &str| {
            known.split_whitespace().any(|known| request.iter().any(|word| word.starts_with(known)))
        };
        let pair = |a: &str, b: &str| request.windows(2).any(|pair| pair[0] == a && pair[1] == b);
        let is_low = ["lowest price", "least expensive", "moins cher", "moins chere", "meno caro"];
        let is_low = is_low.iter().filter_map(|pair| pair.split_once(' ')).any(|(a, b)| pair(a, b));
        let (by, lowest) = if is_low || says(LOWEST_PRICE) {
            (By::Price, true)
        } else if says(HIGHEST_PRICE) {
            (By::Price, false)
        } else if says(SHORTEST) {
            (By::Duration, true)
        } else if says(EARLIEST) {
            (By::Time, true)
        } else if says(LATEST) {
            (By::Time, false)
        } else {
            return None;
        };
        Some(Self { by, lowest })
    }

    /// In words, for example "the lowest price".
    pub fn name(self) -> &'static str {
        match (self.by, self.lowest) {
            (By::Price, true) => "the lowest price",
            (By::Price, false) => "the highest price",
            (By::Duration, _) => "the shortest time",
            (By::Time, true) => "the earliest time",
            (By::Time, false) => "the latest time",
        }
    }

    fn value(self, text: &str) -> Option<f64> {
        match self.by {
            By::Price => price(text),
            By::Duration => duration(text),
            By::Time => time(text),
        }
    }
}

/// The best row, and what was compared.
#[derive(Debug)]
pub struct Found<'a> {
    pub row: &'a Row,
    pub all: usize,
    pub kept: usize,
    /// The words that made the choice smaller, for example `direct`.
    pub with: Vec<String>,
}

/// Looks for the best row of the longest list with such numbers. `thing` says what the user
/// wants. A word of it that only some rows have is a condition.
pub fn best<'a>(rows: &'a [Row], best: Best, thing: &str) -> Option<Found<'a>> {
    let mut lists: BTreeMap<u64, Vec<(&Row, f64)>> = BTreeMap::new();
    for row in rows {
        if let Some(value) = best.value(row.text.raw()) {
            lists.entry(row.group).or_default().push((row, value));
        }
    }
    // Of two lists with the same length, the first one is the outer one.
    let mut list = lists.into_values().rev().max_by_key(Vec::len).filter(|list| list.len() > 1)?;
    let (all, mut with) = (list.len(), Vec::new());
    for word in words(thing).into_iter().filter(|word| !is_small(word)) {
        let fits = |(row, _): &(&Row, f64)| has(&words(row.text.raw()), &word);
        let count = list.iter().filter(|row| fits(row)).count();
        if count > 0 && count < list.len() {
            list.retain(fits);
            with.push(word);
        }
    }
    let kept = list.len();
    let order = |a: &(&Row, f64), b: &(&Row, f64)| {
        if best.lowest { a.1.total_cmp(&b.1) } else { b.1.total_cmp(&a.1) }
    };
    let (row, _) = list.into_iter().min_by(order)?;
    Some(Found { row, all, kept, with })
}

/// The row that has more words of the request than all others. The same row can also be a part
/// of a longer one.
pub fn only_row<'a>(rows: &'a [Row], request: &str) -> Option<&'a str> {
    let request = words(request);
    let fits = |row: &&Row| shared(&request, row.text.raw());
    let most = rows.iter().map(|row| fits(&row)).max().filter(|most| *most > 0)?;
    let best: Vec<_> = rows.iter().filter(|row| fits(row) == most).map(|r| r.text.raw()).collect();
    let shortest = best.iter().min_by_key(|text| text.len())?.as_str();
    best.iter().all(|text| text.contains(shortest)).then_some(shortest)
}

/// The first price in a text, for example in `$1,412.00`, `412 €` or `CHF 12.50`.
fn price(text: &str) -> Option<f64> {
    const SIGNS: [&str; 16] = [
        "$", "€", "£", "¥", "₹", "₩", "₽", "₺", "zł", "kr", "Kč", "CHF", "USD", "EUR", "GBP", "Fr.",
    ];
    numbers(text).into_iter().find_map(|(before, value, after)| {
        // In `1 299 €`, the space is a part of the number. In `10:20 299 €`, it is not.
        let head = before.strip_suffix(' ').unwrap_or_default();
        let (rest, thousands) =
            head.split_at(head.trim_end_matches(|c: char| c.is_ascii_digit()).len());
        let is_group = (100.0..1000.0).contains(&value) && (1..4).contains(&thousands.len());
        let is_group = is_group && !rest.ends_with([':', '.', ',', '-']);
        let (before, after) = (before.trim_end(), after.trim_start());
        if is_group && SIGNS.iter().any(|sign| after.starts_with(sign)) {
            return Some(thousands.parse::<f64>().ok()? * 1000.0 + value);
        }
        SIGNS.iter().any(|sign| before.ends_with(sign) || after.starts_with(sign)).then_some(value)
    })
}

/// Minutes, for example from `14 h 5 min` or `2 hours`.
fn duration(text: &str) -> Option<f64> {
    let mut minutes = None;
    for (_, value, after) in numbers(text) {
        let unit: String = after.trim_start().chars().take_while(|c| c.is_alphabetic()).collect();
        let factor = match unit.to_lowercase().as_str() {
            "h" | "hr" | "hrs" | "hour" | "hours" | "std" | "stunde" | "stunden" | "heure"
            | "heures" | "hora" | "horas" | "ora" | "ore" | "uur" => 60.0,
            "m" | "min" | "mins" | "minute" | "minutes" | "minuten" | "minutos" | "minuti" => 1.0,
            _ => continue,
        };
        *minutes.get_or_insert(0.0) += value * factor;
        if factor < 60.0 {
            break;
        }
    }
    minutes
}

/// The first time of the day, for example `10:20`, in minutes.
fn time(text: &str) -> Option<f64> {
    text.split(|c: char| !c.is_ascii_digit() && c != ':').find_map(|word| {
        let (hours, minutes) = word.split_once(':')?;
        let (hours, minutes) = (hours.parse::<u32>().ok()?, minutes.parse::<u32>().ok()?);
        (hours < 25 && minutes < 60).then(|| f64::from(hours * 60 + minutes))
    })
}

/// All numbers in a text, with what stands before and after each.
fn numbers(text: &str) -> Vec<(&str, f64, &str)> {
    let (mut all, mut start) = (Vec::new(), 0);
    while let Some(from) = text[start..].find(|c: char| c.is_ascii_digit()).map(|at| start + at) {
        // A separator belongs to the number only if a digit follows.
        let mut end = from;
        let rest: Vec<(usize, char)> = text[from..].char_indices().collect();
        for (i, (at, c)) in rest.iter().enumerate() {
            let next_is_digit = rest.get(i + 1).is_some_and(|(_, c)| c.is_ascii_digit());
            let is_part = c.is_ascii_digit()
                || (matches!(c, '.' | ',' | '\'' | '’' | '\u{a0}' | '\u{202f}') && next_is_digit);
            if !is_part {
                break;
            }
            end = from + at + c.len_utf8();
        }
        let number = &text[from..end];
        // Two digits or one after the last point or comma are cents. Three are thousands.
        let cents = number.rfind(['.', ',']).filter(|at| number.len() - at < 4);
        let digits = |text: &str| text.chars().filter(char::is_ascii_digit).collect::<String>();
        let plain = match cents {
            Some(at) => format!("{}.{}", digits(&number[..at]), digits(&number[at..])),
            None => digits(number),
        };
        if let Ok(value) = plain.parse() {
            all.push((&text[..from], value, &text[end..]));
        }
        start = end;
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;
    use queen_engine::Untrusted;

    #[test]
    fn reads_prices_times_and_durations() {
        for (text, value) in [
            ("$412", 412.0),
            ("From 1.299,00 € per month", 1299.0),
            ("CHF 12.50", 12.5),
            ("2 stops, 1,040 kr", 1040.0),
            ("1'200.5 USD", 1200.5),
            ("PP 305, 14 h, £3.5", 3.5),
            ("12 500 ₽ or 9 500 ₽", 12500.0),
            ("1\u{202f}299 €", 1299.0),
            ("10:20 412 €", 412.0),
        ] {
            assert_eq!(price(text), Some(value), "{text}");
        }
        assert_eq!(price("Room 12, 40 people, 10:20"), None);
        assert_eq!(duration("10:20, 14 h 5 min, $412"), Some(845.0));
        assert_eq!(duration("45 min, 2 h with bags"), Some(45.0));
        assert_eq!(duration("1.5 hours"), Some(90.0));
        assert_eq!(duration("14:05"), None);
        assert_eq!(time("$412, 10:20 – 14:25"), Some(620.0));
        assert_eq!(time("10.20"), None);
    }

    #[test]
    fn finds_the_wish_in_the_request() {
        let name = |request| Best::in_request(request).map(Best::name);
        assert_eq!(name("Find the cheapest direct flight"), Some("the lowest price"));
        assert_eq!(name("Buche den günstigsten Flug"), Some("the lowest price"));
        assert_eq!(name("Which is the least expensive lamp?"), Some("the lowest price"));
        assert_eq!(name("the most expensive one"), Some("the highest price"));
        assert_eq!(name("the fastest train to Rome"), Some("the shortest time"));
        assert_eq!(name("the earliest train"), Some("the earliest time"));
        assert_eq!(name("What does the teapot cost?"), None);
    }

    #[test]
    fn finds_the_row_that_a_question_is_about() {
        let rows = rows(&["PP 118, 24 h", "PP 640, 18 h", "Friday: PP 640, 18 h. PP 7, 2 h"]);
        assert_eq!(only_row(&rows, "How long does flight PP 640 take?"), Some("PP 640, 18 h"));
        assert_eq!(only_row(&rows, "How long does flight PP 99 take?"), None);
        assert_eq!(only_row(&rows[..2], "Which flight takes 18 h or 24 h?"), None);
    }

    fn rows(texts: &[&str]) -> Vec<Row> {
        let row = |text: &&str| Row {
            group: 1,
            text: Untrusted::new((*text).to_owned()),
            uses: Vec::new(),
        };
        texts.iter().map(row).collect()
    }

    fn cheapest(rows: &[Row], thing: &str) -> Option<String> {
        let wish = Best::in_request("cheapest").expect("a wish");
        best(rows, wish, thing).map(|found| found.row.text.raw().clone())
    }

    #[test]
    fn takes_the_best_row_that_fits() {
        let flights = rows(&[
            "06:30 2 stops $329",
            "08:40 Direct $498",
            "10:20 Direct $412",
            "11:00 Direct $2,940 First class",
            "No price yet",
        ]);
        let found = |thing| cheapest(&flights, thing).unwrap_or_default();
        assert_eq!(found("direct flight to Tokyo"), "10:20 Direct $412");
        // Nothing in the list says anything about Tokyo, so this is no condition.
        assert_eq!(found("flight to Tokyo"), "06:30 2 stops $329");
        assert_eq!(cheapest(&flights[..1], ""), None, "one row is not a list");

        // The longest list counts, and not the prices in the page footer.
        let mut mixed = rows(&["Shipping $6", "Gift box $2"]);
        mixed.extend(flights.iter().cloned().map(|row| Row { group: 2, ..row }));
        assert_eq!(cheapest(&mixed, "").as_deref(), Some("06:30 2 stops $329"));
    }
}

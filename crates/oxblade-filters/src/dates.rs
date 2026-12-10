//! `strtotime` for the date formats the fixtures prove, on the engine's date parser.

use oxblade::value::{Arg, Value};

/// The date `date` formats when `strtotime` returns `false`, or when it reads a date the port does not.
const EPOCH: &str = "1970-01-01T00:00:00";

const MONTHS: [&str; 12] = [
    "january",
    "february",
    "march",
    "april",
    "may",
    "june",
    "july",
    "august",
    "september",
    "october",
    "november",
    "december",
];

/// Formats a date the way PHP's `date($format, strtotime($input))` does, in the engine's timezone.
///
/// [`normalize`] rewrites the formats the port reads into ISO 8601, and the engine's parser reads that. A
/// value neither reads, a date that is not in the calendar, or one the engine rejects gives the epoch, as
/// `strtotime` returning `false` does. An error is the engine's message.
pub(crate) fn format(input: &str, format: &str) -> Result<String, String> {
    let iso = normalize(input).unwrap_or_else(|| EPOCH.to_owned());
    let date = parsed(&iso).or_else(|| parsed(EPOCH)).ok_or_else(unavailable)?;
    // `strtotime` resolves an offset and `date` formats in the default timezone, which is UTC here.
    let date =
        match oxblade::formatting::method("set_timezone", &date, vec![Arg::Value(Value::string("UTC"))]) {
            Some(Ok(utc)) => utc,
            Some(Err(error)) => return Err(error.to_string()),
            None => date,
        };
    let formatted = oxblade::formatting::method(
        "format",
        &date,
        vec![Arg::Value(Value::string(format.to_owned()))],
    );
    match formatted {
        Some(Ok(Value::Str(text))) | Some(Ok(Value::Html(text))) => Ok(text.into_owned()),
        Some(Ok(value)) => value
            .display()
            .map(|text| text.to_string())
            .map_err(|error| error.to_string()),
        Some(Err(error)) => Err(error.to_string()),
        None => Err(unavailable()),
    }
}

/// Parses an ISO date or date-time with the engine.
fn parsed(iso: &str) -> Option<Value<'static>> {
    oxblade::formatting::function("date", vec![Arg::Value(Value::string(iso.to_owned()))])
        .and_then(Result::ok)
}

fn unavailable() -> String {
    "the engine has no date formatter".to_owned()
}

/// Rewrites the dates the port reads into ISO 8601: `1999-12-31` and `1999/12/31`, `31-12-1999`,
/// `31.12.1999` and `12/31/1999`, `31 December 1999` and `December 31, 1999`, a bare `19991231`, and a
/// time, with its offset, after any of them. `None` for anything else.
fn normalize(input: &str) -> Option<String> {
    let input = input.trim();
    let date = |text: &str| numeric(text).or_else(|| named(text));
    // A time after a date: `1999-12-31T23:59:59`, `1999-12-31 23:59:59` or `31 December 1999 23:59:59`.
    for (head, tail) in input
        .split_once([' ', 'T'])
        .into_iter()
        .chain(input.rsplit_once(' '))
    {
        if let (Some(date), Some(time)) = (date(head), clock(tail)) {
            return Some(format!("{date}T{time}"));
        }
    }
    date(input)
}

/// `HH:MM` or `HH:MM:SS`, with `Z` or an offset of `±HH:MM`, `±HHMM` or `±HH` after it, written `±HH:MM`.
fn clock(time: &str) -> Option<String> {
    let bytes = time.as_bytes();
    let digits = |from: usize, count: usize| {
        bytes
            .get(from..from + count)
            .is_some_and(|part| part.iter().all(u8::is_ascii_digit))
    };
    if !digits(0, 2) || bytes.get(2) != Some(&b':') || !digits(3, 2) {
        return None;
    }
    let mut end = 5;
    if bytes.get(5) == Some(&b':') {
        if !digits(6, 2) {
            return None;
        }
        end = 8;
    }
    let offset = offset(&time[end..])?;
    Some(format!("{}{offset}", &time[..end]))
}

/// `Z`, or an offset of `±HH:MM`, `±HHMM` or `±HH`, written `Z` or `±HH:MM`.
fn offset(text: &str) -> Option<String> {
    if text.is_empty() || text == "Z" {
        return Some(text.to_owned());
    }
    let (sign, digits) = match text.as_bytes().first() {
        Some(b'+') => ("+", &text[1..]),
        Some(b'-') => ("-", &text[1..]),
        _ => return None,
    };
    let digits: Vec<u8> = digits.bytes().filter(|byte| *byte != b':').collect();
    if !matches!(digits.len(), 2 | 4) || !digits.iter().all(u8::is_ascii_digit) {
        return None;
    }
    let hours = &digits[..2];
    let minutes = if digits.len() == 4 { &digits[2..] } else { b"00" };
    Some(format!(
        "{sign}{}:{}",
        String::from_utf8_lossy(hours),
        String::from_utf8_lossy(minutes)
    ))
}

/// A date written with numbers: year first, or day first with `-` and `.`, or month first with `/`, as PHP
/// reads them. A bare `YYYYMMDD` too.
fn numeric(date: &str) -> Option<String> {
    if date.len() == 8 && date.bytes().all(|byte| byte.is_ascii_digit()) {
        return Some(format!("{}-{}-{}", &date[..4], &date[4..6], &date[6..]));
    }
    let separator = date.bytes().find(|byte| !byte.is_ascii_digit())?;
    if !matches!(separator, b'/' | b'-' | b'.') {
        return None;
    }
    let parts: Vec<&str> = date.split(separator as char).collect();
    if parts.len() != 3
        || parts
            .iter()
            .any(|part| part.is_empty() || part.len() > 4 || !part.bytes().all(|byte| byte.is_ascii_digit()))
    {
        return None;
    }
    let [first, second, third] = [parts[0], parts[1], parts[2]].map(|part| part.parse::<u32>());
    let (first, second, third) = (first.ok()?, second.ok()?, third.ok()?);
    // PHP reads a year of one or two digits as 1970 to 2069; one written with more digits is itself.
    let year = |text: &str, number: u32| full_year(number, text.len() <= 2);
    let (year, month, day) = if parts[0].len() == 4 {
        (year(parts[0], first), second, third)
    } else if separator == b'/' {
        (year(parts[2], third), first, second)
    } else {
        (year(parts[2], third), second, first)
    };
    (1..=12)
        .contains(&month)
        .then(|| format!("{year:04}-{month:02}-{day:02}"))
}

/// A date with the month's name, full or three letters: `31 December 1999` or `December 31, 1999`.
fn named(date: &str) -> Option<String> {
    // The year's digits, and whether it was written with two of them.
    let mut year: Option<(u32, bool)> = None;
    let mut month = None;
    let mut day = None;
    for word in date.split([',', ' ']).filter(|word| !word.is_empty()) {
        if let Ok(number) = word.parse::<u32>() {
            if year.is_none() && (word.len() == 4 || number > 31) {
                year = Some((number, word.len() <= 2));
            } else if day.is_none() {
                day = Some(number);
            } else {
                return None;
            }
        } else if month.is_none() {
            let word = word.to_ascii_lowercase();
            let prefix = (word.len() >= 3)
                .then(|| MONTHS.iter().position(|name| name.starts_with(&word)))
                .flatten();
            month = Some(prefix?);
        } else {
            return None;
        }
    }
    let (number, short) = year?;
    Some(format!(
        "{:04}-{:02}-{:02}",
        full_year(number, short),
        month? + 1,
        day?
    ))
}

/// A year as PHP reads it: 0 to 69 are 2000 to 2069 and 70 to 99 are 1970 to 1999 when they are written
/// with two digits; written with more, the year is itself.
fn full_year(number: u32, short: bool) -> u32 {
    match number {
        number @ 0..=69 if short => number + 2000,
        number @ 70..=99 if short => number + 1900,
        number => number,
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn rewrites_the_formats_the_port_reads() {
        use super::normalize as n;
        assert_eq!(n("1999-12-31").as_deref(), Some("1999-12-31"));
        assert_eq!(n("1999/12/31").as_deref(), Some("1999-12-31"));
        assert_eq!(n("1999.12.31").as_deref(), Some("1999-12-31"));
        assert_eq!(n("31-12-1999").as_deref(), Some("1999-12-31"));
        assert_eq!(n("31.12.1999").as_deref(), Some("1999-12-31"));
        assert_eq!(n("12/31/1999").as_deref(), Some("1999-12-31"));
        assert_eq!(n("31 December 1999").as_deref(), Some("1999-12-31"));
        assert_eq!(n("December 31, 1999").as_deref(), Some("1999-12-31"));
        assert_eq!(n("Dec 31 99").as_deref(), Some("1999-12-31"));
        assert_eq!(n("19991231").as_deref(), Some("1999-12-31"));
        assert_eq!(n("0099-01-01").as_deref(), Some("0099-01-01"));
        assert_eq!(n("31-12-0099").as_deref(), Some("0099-12-31"));
        assert_eq!(
            n("31 December 1999 12:34:56").as_deref(),
            Some("1999-12-31T12:34:56")
        );
        assert_eq!(n("Dec 31 99 10:00").as_deref(), Some("1999-12-31T10:00"));
        assert_eq!(n(" 1999/12/31 23:59:59 ").as_deref(), Some("1999-12-31T23:59:59"));
        assert_eq!(
            n("1999-12-31T23:59:59+02:00").as_deref(),
            Some("1999-12-31T23:59:59+02:00")
        );
        assert_eq!(n("1999-12-31T23:59Z").as_deref(), Some("1999-12-31T23:59Z"));
        assert_eq!(
            n("1999-12-31T23:59:59+0200").as_deref(),
            Some("1999-12-31T23:59:59+02:00")
        );
        assert_eq!(
            n("1999/12/31 23:59:59-05").as_deref(),
            Some("1999-12-31T23:59:59-05:00")
        );
        assert_eq!(n("1999-12-31T23:59:59+2:00"), None);
        assert_eq!(n("1999-12-31 23:59:59.500").as_deref(), None);
    }

    #[test]
    fn leaves_the_rest() {
        use super::normalize as n;
        for input in [
            "",
            "not a date",
            "tomorrow",
            "1999-12-31 +1 day",
            "13/13/1999",
            "31-31-1999",
            "De 31 1999",
            "1999-12",
            "10:00",
            "2024-01-01 10:00é",
            "1999-12-31T23:59:59+é",
            "1999-12-31é",
        ] {
            assert_eq!(n(input), None, "{input:?}");
        }
    }

    #[test]
    fn formats_a_time_and_its_offset_as_php_does() {
        use super::format as f;
        assert_eq!(f("1999-12-31 23:59:59", "H:i:s").unwrap(), "23:59:59");
        assert_eq!(f("1999-12-31T23:59Z", "H:i").unwrap(), "23:59");
        assert_eq!(f("1999-12-31T23:59:59+02:00", "H:i:s").unwrap(), "21:59:59");
        assert_eq!(f("1999/12/31 23:59:59-05", "H:i:s").unwrap(), "04:59:59");
        assert_eq!(f("31 December 1999", "l j F").unwrap(), "Friday 31 December");
        assert_eq!(f("2024-01-01 10:00é", "Y-m-d").unwrap(), "1970-01-01");
        assert_eq!(
            f("31 December 1999 12:34:56", "Y-m-d H:i:s").unwrap(),
            "1999-12-31 12:34:56"
        );
        assert_eq!(f("0099-01-01", "Y-m-d").unwrap(), "0099-01-01");
    }
}

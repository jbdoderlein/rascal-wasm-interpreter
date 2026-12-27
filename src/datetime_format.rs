//! `printDate`, `printTime`, and `printDateTime` with a format string.
//!
//! Reference: Prelude.printDateTime and its siblings use ICU `SimpleDateFormat` with the JVM
//! default locale. The JVM comparison sets the locale to en-US, so names are English.
//! This module implements the pattern letters `y M d E a H k K h m s S Z X z` and quoted text.
//! Other letters, and weekday names before the Gregorian calendar of ICU (1583), report
//! UnsupportedOperation instead of an approximate result.

#[derive(Debug)]
pub(crate) enum FormatError {
    /// The pattern uses a feature outside this implementation.
    Unsupported(String),
    /// The pattern needs a date or time field that the value does not have.
    Missing(&'static str),
}

const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];
const DAYS: [&str; 7] = [
    "Sunday",
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
];

/// The fields of a datetime value. `time` is hour, minute, second, millisecond, and the
/// offset hours and minutes.
pub(crate) struct Fields {
    pub date: Option<[i32; 3]>,
    pub time: Option<[i32; 6]>,
}

fn padded(value: i64, width: usize) -> String {
    let digits = value.abs().to_string();
    let sign = if value < 0 { "-" } else { "" };
    if digits.len() >= width {
        format!("{sign}{digits}")
    } else {
        format!("{sign}{}{digits}", "0".repeat(width - digits.len()))
    }
}

/// Day of the week in the proleptic Gregorian calendar, 0 for Sunday.
fn weekday(year: i32, month: i32, day: i32) -> usize {
    let (y, m) = if month < 3 {
        (year - 1, month + 12)
    } else {
        (year, month)
    };
    let k = y.rem_euclid(100);
    let j = y.div_euclid(100);
    // Zeller's congruence: 0 is Saturday.
    let h = (day + (13 * (m + 1)) / 5 + k + k / 4 + j / 4 + 5 * j).rem_euclid(7);
    ((h + 6) % 7) as usize
}

fn offset(time: &[i32; 6]) -> (i32, i32) {
    (time[4], time[5])
}

fn rfc822(time: &[i32; 6]) -> String {
    let (h, m) = offset(time);
    let sign = if h < 0 || m < 0 { '-' } else { '+' };
    format!("{sign}{:02}{:02}", h.abs(), m.abs())
}

/// ICU localized GMT format. The short form omits zero minutes and does not pad the hour.
fn localized_gmt(time: &[i32; 6], long: bool) -> String {
    let (h, m) = offset(time);
    if h == 0 && m == 0 {
        return "GMT".into();
    }
    let sign = if h < 0 || m < 0 { '-' } else { '+' };
    if long {
        format!("GMT{sign}{:02}:{:02}", h.abs(), m.abs())
    } else if m == 0 {
        format!("GMT{sign}{}", h.abs())
    } else {
        format!("GMT{sign}{}:{:02}", h.abs(), m.abs())
    }
}

/// ICU ISO 8601 zone: `Z` for UTC. X omits zero minutes, XX has no colon, XXX has a colon.
fn iso8601(time: &[i32; 6], count: usize) -> Result<String, FormatError> {
    let (h, m) = offset(time);
    if h == 0 && m == 0 {
        return Ok("Z".into());
    }
    let sign = if h < 0 || m < 0 { '-' } else { '+' };
    Ok(match count {
        1 if m == 0 => format!("{sign}{:02}", h.abs()),
        1 | 2 => format!("{sign}{:02}{:02}", h.abs(), m.abs()),
        3 => format!("{sign}{:02}:{:02}", h.abs(), m.abs()),
        _ => return Err(FormatError::Unsupported(format!("{} X letters", count))),
    })
}

fn field(letter: char, count: usize, fields: &Fields) -> Result<String, FormatError> {
    let date = || fields.date.ok_or(FormatError::Missing("date"));
    let time = || fields.time.ok_or(FormatError::Missing("time"));
    Ok(match letter {
        'y' => {
            let year = date()?[0] as i64;
            if count == 2 {
                padded(year.rem_euclid(100), 2)
            } else {
                padded(year, count)
            }
        }
        'M' => {
            let month = date()?[1];
            match count {
                1 | 2 => padded(month as i64, count),
                3 => MONTHS[(month - 1) as usize][..3].into(),
                4 => MONTHS[(month - 1) as usize].into(),
                _ => return Err(FormatError::Unsupported(format!("{count} M letters"))),
            }
        }
        'd' => padded(date()?[2] as i64, count),
        'E' => {
            let [year, month, day] = date()?;
            if year < 1583 {
                return Err(FormatError::Unsupported(
                    "weekday names before 1583 use the Julian calendar in ICU".into(),
                ));
            }
            let name = DAYS[weekday(year, month, day)];
            match count {
                1..=3 => name[..3].into(),
                4 => name.into(),
                _ => return Err(FormatError::Unsupported(format!("{count} E letters"))),
            }
        }
        'a' => if time()?[0] < 12 { "AM" } else { "PM" }.into(),
        'H' => padded(time()?[0] as i64, count),
        'k' => {
            let hour = time()?[0];
            padded(if hour == 0 { 24 } else { hour } as i64, count)
        }
        'K' => padded((time()?[0] % 12) as i64, count),
        'h' => {
            let hour = time()?[0] % 12;
            padded(if hour == 0 { 12 } else { hour } as i64, count)
        }
        'm' => padded(time()?[1] as i64, count),
        's' => padded(time()?[2] as i64, count),
        // ICU formats S as a fraction of a second: S is tenths and SSS is milliseconds.
        'S' => {
            let millis = format!("{:03}", time()?[3]);
            if count <= 3 {
                millis[..count].into()
            } else {
                format!("{millis}{}", "0".repeat(count - 3))
            }
        }
        'Z' => match count {
            1..=3 => rfc822(&time()?),
            4 => localized_gmt(&time()?, true),
            _ => return Err(FormatError::Unsupported(format!("{count} Z letters"))),
        },
        'X' => iso8601(&time()?, count)?,
        'z' => match count {
            1..=3 => localized_gmt(&time()?, false),
            4 => localized_gmt(&time()?, true),
            _ => return Err(FormatError::Unsupported(format!("{count} z letters"))),
        },
        other => {
            return Err(FormatError::Unsupported(format!(
                "the pattern letter {other:?}"
            )))
        }
    })
}

pub(crate) fn format(pattern: &str, fields: &Fields) -> Result<String, FormatError> {
    let chars: Vec<char> = pattern.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c == '\'' {
            // '' is a quote. Text between quotes is literal; a doubled quote inside is a quote.
            if chars.get(i + 1) == Some(&'\'') {
                out.push('\'');
                i += 2;
                continue;
            }
            i += 1;
            while i < chars.len() {
                if chars[i] == '\'' {
                    if chars.get(i + 1) == Some(&'\'') {
                        out.push('\'');
                        i += 2;
                        continue;
                    }
                    break;
                }
                out.push(chars[i]);
                i += 1;
            }
            i += 1;
        } else if c.is_ascii_alphabetic() {
            let mut count = 1;
            while chars.get(i + count) == Some(&c) {
                count += 1;
            }
            out.push_str(&field(c, count, fields)?);
            i += count;
        } else {
            out.push(c);
            i += 1;
        }
    }
    Ok(out)
}

/// One element of a pattern: literal text or a letter with its count.
enum Element {
    Text(String),
    Letter(char, usize),
}

fn elements(pattern: &str) -> Vec<Element> {
    let chars: Vec<char> = pattern.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    let mut text = String::new();
    while i < chars.len() {
        let c = chars[i];
        if c == '\'' {
            if chars.get(i + 1) == Some(&'\'') {
                text.push('\'');
                i += 2;
                continue;
            }
            i += 1;
            while i < chars.len() {
                if chars[i] == '\'' {
                    if chars.get(i + 1) == Some(&'\'') {
                        text.push('\'');
                        i += 2;
                        continue;
                    }
                    break;
                }
                text.push(chars[i]);
                i += 1;
            }
            i += 1;
        } else if c.is_ascii_alphabetic() {
            let mut count = 1;
            while chars.get(i + count) == Some(&c) {
                count += 1;
            }
            if !text.is_empty() {
                out.push(Element::Text(std::mem::take(&mut text)));
            }
            out.push(Element::Letter(c, count));
            i += count;
        } else {
            text.push(c);
            i += 1;
        }
    }
    if !text.is_empty() {
        out.push(Element::Text(text));
    }
    out
}

#[derive(Debug)]
pub(crate) enum ParseFailure {
    /// The pattern uses a letter that this parser does not implement.
    Unsupported(String),
    /// The text does not match the pattern.
    Mismatch,
}

/// SimpleDateFormat.parse for the numeric letters `y M d H k h m s S` and the zone
/// letters `Z X`. Missing fields take the 1970-01-01T00:00:00.000 defaults.
/// A pattern without a zone uses UTC; the JVM uses the default time zone of the host.
/// The result is the date and time fields with the parsed offset.
pub(crate) fn parse(pattern: &str, text: &str) -> Result<([i32; 3], [i32; 6]), ParseFailure> {
    let elements = elements(pattern);
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0;
    let mut date = [1970, 1, 1];
    let mut time = [0, 0, 0, 0, 0, 0];
    for (index, element) in elements.iter().enumerate() {
        match element {
            Element::Text(literal) => {
                for expected in literal.chars() {
                    if chars.get(i) != Some(&expected) {
                        return Err(ParseFailure::Mismatch);
                    }
                    i += 1;
                }
            }
            Element::Letter(letter @ ('Z' | 'X'), _) => {
                if *letter == 'X' && chars.get(i) == Some(&'Z') {
                    i += 1;
                    continue;
                }
                let sign = match chars.get(i) {
                    Some('+') => 1,
                    Some('-') => -1,
                    _ => return Err(ParseFailure::Mismatch),
                };
                i += 1;
                let digits = |i: &mut usize, n: usize| -> Result<i32, ParseFailure> {
                    let part: String = chars
                        .get(*i..*i + n)
                        .ok_or(ParseFailure::Mismatch)?
                        .iter()
                        .collect();
                    let value = part.parse().map_err(|_| ParseFailure::Mismatch)?;
                    *i += n;
                    Ok(value)
                };
                let hours = digits(&mut i, 2)?;
                if chars.get(i) == Some(&':') {
                    i += 1;
                }
                let minutes = if chars.get(i).is_some_and(char::is_ascii_digit) {
                    digits(&mut i, 2)?
                } else {
                    0
                };
                time[4] = sign * hours;
                time[5] = sign * minutes;
            }
            Element::Letter(letter, count) => {
                let slot = match letter {
                    'y' => &mut date[0],
                    'M' if *count <= 2 => &mut date[1],
                    'd' => &mut date[2],
                    'H' | 'k' | 'h' => &mut time[0],
                    'm' => &mut time[1],
                    's' => &mut time[2],
                    'S' => &mut time[3],
                    other => {
                        return Err(ParseFailure::Unsupported(format!(
                            "{count} {other} letters"
                        )))
                    }
                };
                // An adjacent numeric field limits this field to its letter count.
                let adjacent = matches!(elements.get(index + 1), Some(Element::Letter(next, _)) if !matches!(next, 'Z' | 'X'));
                let start = i;
                while chars.get(i).is_some_and(char::is_ascii_digit)
                    && (!adjacent || i - start < *count)
                {
                    i += 1;
                }
                let digits: String = chars[start..i].iter().collect();
                let mut value: i32 = digits.parse().map_err(|_| ParseFailure::Mismatch)?;
                if *letter == 'k' && value == 24 || *letter == 'h' && value == 12 {
                    value = 0;
                }
                *slot = value;
            }
        }
    }
    Ok((date, time))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn weekday_matches_known_dates() {
        assert_eq!(DAYS[weekday(2024, 2, 29)], "Thursday");
        assert_eq!(DAYS[weekday(2023, 12, 3)], "Sunday");
        assert_eq!(DAYS[weekday(2000, 1, 1)], "Saturday");
    }
}

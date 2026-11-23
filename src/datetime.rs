//! Date and explicit-offset datetime values. Reference: DateTimeResult and vallang 1.1.1.
use crate::{command::Type, value::Value};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct DateTimeValue {
    date: Option<[i32; 3]>,
    time: Option<[i32; 6]>,
}
#[derive(Debug)]
pub(crate) struct DateError {
    pub kind: &'static str,
    pub message: String,
}
fn error(kind: &'static str, message: &str) -> DateError {
    DateError {
        kind,
        message: message.into(),
    }
}
impl DateTimeValue {
    pub(crate) fn parse(text: &str, literal: bool) -> Result<Self, DateError> {
        let invalid = || error("DateTimeSyntax", "The datetime text is invalid.");
        let text = text
            .strip_prefix('$')
            .and_then(|s| s.strip_suffix('$'))
            .ok_or_else(invalid)?;
        let (date, time) = if let Some(time) = text.strip_prefix('T') {
            if literal {
                return Err(invalid());
            }
            (None, Some(time))
        } else if let Some((date, time)) = text.split_once('T') {
            (Some(date), Some(time))
        } else {
            (Some(text), None)
        };
        let number = |s: &str| {
            if s.is_empty() || !s.bytes().all(|c| c.is_ascii_digit()) {
                return Err(invalid());
            }
            s.parse::<i32>().map_err(|_| invalid())
        };
        let date = date
            .map(|date| {
                let parts: Vec<_> = date.split('-').collect();
                if parts.len() != 3
                    || parts[0].len() != 4
                    || parts[1].len() != 2
                    || parts[2].len() != 2
                {
                    return Err(invalid());
                }
                let (year, month, day) = (number(parts[0])?, number(parts[1])?, number(parts[2])?);
                let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
                let maximum = match month {
                    1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
                    4 | 6 | 9 | 11 => 30,
                    2 => {
                        if leap {
                            29
                        } else {
                            28
                        }
                    }
                    _ => return Err(invalid()),
                };
                if !(0..=9999).contains(&year) || day < 1 || day > maximum {
                    return Err(invalid());
                }
                Ok([year, month, day])
            })
            .transpose()?;
        let time = time.map(|time| {
            let zone = time.char_indices().find_map(|(i,c)| matches!(c,'+'|'-').then_some(i));
            let zone = match zone {
                Some(zone) => zone,
                None if time.ends_with('Z') => return Err(invalid()),
                None => return Err(error("UnsupportedOperation", "Datetime values without an explicit numeric timezone offset are not supported.")),
            };
            let (clock,offset) = time.split_at(zone);
            let sign = if offset.starts_with('-') { -1 } else { 1 };
            let offset: Vec<_> = offset[1..].split(':').collect();
            if offset.len()!=2 || offset[0].len()!=2 || offset[1].len()!=2 { return Err(invalid()); }
            let (hours,minutes) = (number(offset[0])?, number(offset[1])?);
            if hours>18 || minutes>59 || hours==18 && minutes!=0 { return Err(invalid()); }
            let (clock,millis) = if let Some((clock,millis)) = clock.split_once('.') {
                if millis.len()!=3 { return Err(invalid()); }
                (clock,number(millis)?)
            } else { return Err(invalid()); };
            let clock: Vec<_> = clock.split(':').collect();
            if clock.len()!=3 || clock.iter().any(|s| s.len()!=2) { return Err(invalid()); }
            let (h,m,s) = (number(clock[0])?,number(clock[1])?,number(clock[2])?);
            if h>23 || m>59 || s>59 { return Err(invalid()); }
            Ok([h,m,s,millis,sign*hours,sign*minutes])
        }).transpose()?;
        Ok(Self { date, time })
    }
    pub(crate) fn display(&self) -> String {
        let mut text = String::from("$");
        if let Some([y, m, d]) = self.date {
            text.push_str(&format!("{y:04}-{m:02}-{d:02}"));
        }
        if let Some([h, m, s, ms, oh, om]) = self.time {
            let sign = if oh < 0 || om < 0 { '-' } else { '+' };
            text.push_str(&format!(
                "T{h:02}:{m:02}:{s:02}.{ms:03}{sign}{:02}:{:02}",
                oh.abs(),
                om.abs()
            ));
        }
        text.push('$');
        text
    }
    fn instant(&self) -> i64 {
        let days = if let Some([year, month, day]) = self.date {
            let year = i64::from(year) - i64::from(month <= 2);
            let era = year.div_euclid(400);
            let y = year - era * 400;
            let m = i64::from(month) + if month > 2 { -3 } else { 9 };
            era * 146097 + y * 365 + y / 4 - y / 100 + (153 * m + 2) / 5 + i64::from(day)
                - 1
                - 719468
        } else {
            0
        };
        let time = if let Some([h, m, s, ms, oh, om]) = self.time {
            ((i64::from(h) * 60 + i64::from(m)) * 60 + i64::from(s)) * 1000 + i64::from(ms)
                - (i64::from(oh) * 60 + i64::from(om)) * 60000
        } else {
            0
        };
        days * 86400000 + time
    }
    pub(crate) fn compare(&self, other: &Self) -> Result<std::cmp::Ordering, DateError> {
        if self.date.is_some() != other.date.is_some()
            || self.time.is_some() != other.time.is_some()
        {
            return Err(error(
                "InvalidDateTimeComparison",
                "Dates, times, and datetimes cannot be compared across kinds.",
            ));
        }
        Ok(self.instant().cmp(&other.instant()))
    }
    pub(crate) fn field(&self, name: &str) -> Result<(Value, Type), DateError> {
        let no_component = || {
            error(
                "UnsupportedOperation",
                "The requested field does not exist on this datetime kind.",
            )
        };
        let n = match name {
            "year" => self.date.ok_or_else(no_component)?[0],
            "month" => self.date.ok_or_else(no_component)?[1],
            "day" => self.date.ok_or_else(no_component)?[2],
            "century" => self.date.ok_or_else(no_component)?[0] / 100,
            "hour" => self.time.ok_or_else(no_component)?[0],
            "minute" => self.time.ok_or_else(no_component)?[1],
            "second" => self.time.ok_or_else(no_component)?[2],
            "millisecond" => self.time.ok_or_else(no_component)?[3],
            "timezoneOffsetHours" => self.time.ok_or_else(no_component)?[4],
            "timezoneOffsetMinutes" => self.time.ok_or_else(no_component)?[5],
            "isDate" | "isTime" | "isDateTime" => {
                return Ok((
                    Value::Boolean(match name {
                        "isDate" => self.time.is_none(),
                        "isTime" => self.date.is_none(),
                        _ => self.date.is_some() && self.time.is_some(),
                    }),
                    Type::Bool,
                ))
            }
            "justDate" => {
                return Ok((
                    Value::DateTime(Box::new(Self {
                        date: Some(self.date.ok_or_else(no_component)?),
                        time: None,
                    })),
                    Type::DateTime,
                ))
            }
            "justTime" => {
                return Ok((
                    Value::DateTime(Box::new(Self {
                        date: None,
                        time: Some(self.time.ok_or_else(no_component)?),
                    })),
                    Type::DateTime,
                ))
            }
            _ => {
                return Err(error(
                    "UndeclaredField",
                    "The datetime field is not declared.",
                ))
            }
        };
        Ok((Value::Integer(n.into()), Type::Int))
    }
}

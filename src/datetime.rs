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
    pub(crate) fn binary_parts(&self) -> (Option<[i32; 3]>, Option<[i32; 6]>) {
        (self.date, self.time)
    }

    pub(crate) fn from_parts(
        date: Option<[i32; 3]>,
        time: Option<[i32; 6]>,
    ) -> Result<Self, DateError> {
        let invalid = || {
            error(
                "InvalidDateTime",
                "Cannot create a datetime with the provided values.",
            )
        };
        if let Some([year, month, day]) = date {
            if !(0..=9999).contains(&year) {
                return Err(error(
                    "UnsupportedOperation",
                    "Datetime years outside 0 through 9999 are unavailable.",
                ));
            }
            let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
            let max = match month {
                1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
                4 | 6 | 9 | 11 => 30,
                2 if leap => 29,
                2 => 28,
                _ => return Err(invalid()),
            };
            if !(1..=max).contains(&day) {
                return Err(invalid());
            }
        }
        if let Some([h, m, s, ms, oh, om]) = time {
            if !(0..=23).contains(&h)
                || !(0..=59).contains(&m)
                || !(0..=59).contains(&s)
                || !(0..=999).contains(&ms)
                || !(-18..=18).contains(&oh)
                || !(-59..=59).contains(&om)
                || (oh.abs() == 18 && om != 0)
                || (oh != 0 && om != 0 && oh.signum() != om.signum())
            {
                return Err(invalid());
            }
        }
        Ok(Self { date, time })
    }

    pub(crate) fn from_epoch_millis(millis: i128) -> Result<Self, DateError> {
        // Convert a UTC day index to a Gregorian date.
        let days = i64::try_from(millis.div_euclid(86_400_000))
            .ok()
            .filter(|days| (-719_528..=2_932_896).contains(days))
            .ok_or_else(|| {
                error(
                    "UnsupportedOperation",
                    "The wall clock is outside the supported datetime range.",
                )
            })?;
        let day = days + 719_468;
        let era = day.div_euclid(146_097);
        let day_of_era = day.rem_euclid(146_097);
        let year_of_era =
            (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
        let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
        let month_from_march = (5 * day_of_year + 2) / 153;
        let month = if month_from_march < 10 {
            month_from_march + 3
        } else {
            month_from_march - 9
        };
        let year = year_of_era + era * 400 + i64::from(month <= 2);
        let day = day_of_year - (153 * month_from_march + 2) / 5 + 1;
        let time = millis.rem_euclid(86_400_000) as i32;
        Self::from_parts(
            Some([year as i32, month as i32, day as i32]),
            Some([
                time / 3_600_000,
                time / 60_000 % 60,
                time / 1000 % 60,
                time % 1000,
                0,
                0,
            ]),
        )
    }

    pub(crate) fn join(&self, clock: &Self) -> Result<Self, DateError> {
        let date = self
            .date
            .ok_or_else(|| error("InvalidUseOfTime", "A time has no date components."))?;
        let time = clock
            .time
            .ok_or_else(|| error("InvalidUseOfDate", "A date has no time components."))?;
        Ok(Self {
            date: Some(date),
            time: Some(time),
        })
    }

    pub(crate) fn split(&self) -> Result<(Self, Self), DateError> {
        let joined = self.join(self)?;
        Ok((
            Self {
                date: joined.date,
                time: None,
            },
            Self {
                date: None,
                time: joined.time,
            },
        ))
    }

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
            let (clock,millis) = if let Some((clock,millis)) = clock.split_once('.') {
                if millis.len()!=3 { return Err(invalid()); }
                (clock,number(millis)?)
            } else { return Err(invalid()); };
            let clock: Vec<_> = clock.split(':').collect();
            if clock.len()!=3 || clock.iter().any(|s| s.len()!=2) { return Err(invalid()); }
            let (h,m,s) = (number(clock[0])?,number(clock[1])?,number(clock[2])?);
            Ok([h,m,s,millis,sign*hours,sign*minutes])
        }).transpose()?;
        Self::from_parts(date, time).map_err(|_| invalid())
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
    /// Milliseconds since the epoch, as `IDateTime.getInstant`.
    pub(crate) fn instant(&self) -> i64 {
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

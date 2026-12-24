//! Fixed signatures for the pinned DateTime module.
use crate::command::Type;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) enum DateTimeNative {
    Now,
    Date,
    Time,
    DateTime,
    Join,
    Split,
    Shift,
    Duration,
    DaysDiff,
    Parse,
    ParseLocale,
    Print,
    PrintLocale,
    Random,
}

impl DateTimeNative {
    pub fn lookup(name: &str) -> Option<Self> {
        Some(match name {
            "now" => Self::Now,
            "createDate" => Self::Date,
            "createTime" => Self::Time,
            "createDateTime" => Self::DateTime,
            "joinDateAndTime" => Self::Join,
            "splitDateTime" => Self::Split,
            "incrementYears"
            | "incrementMonths"
            | "incrementDays"
            | "incrementHours"
            | "incrementMinutes"
            | "incrementSeconds"
            | "incrementMilliseconds"
            | "decrementYears"
            | "decrementMonths"
            | "decrementDays"
            | "decrementHours"
            | "decrementMinutes"
            | "decrementSeconds"
            | "decrementMilliseconds" => Self::Shift,
            "createDurationInternal" => Self::Duration,
            "daysDiff" => Self::DaysDiff,
            "parseDate" | "parseTime" | "parseDateTime" => Self::Parse,
            "parseDateInLocale" | "parseTimeInLocale" | "parseDateTimeInLocale" => {
                Self::ParseLocale
            }
            "printDate" | "printTime" | "printDateTime" => Self::Print,
            "printDateInLocale" | "printTimeInLocale" | "printDateTimeInLocale" => {
                Self::PrintLocale
            }
            "arbDateTime" => Self::Random,
            _ => return None,
        })
    }

    pub fn accepts(self, result: &Type, parameters: &[Type]) -> bool {
        use Type::{DateTime, Int, Str};
        let result = result.unlabel();
        let ints =
            |arity| parameters.len() == arity && parameters.iter().all(|ty| ty.unlabel() == &Int);
        let tuple = |arity, field| matches!(result, Type::Tuple(fields) if fields.len() == arity && fields.iter().all(|ty| ty.unlabel() == &field));
        match self {
            Self::Now | Self::Random => result == &DateTime && parameters.is_empty(),
            Self::Date => result == &DateTime && ints(3),
            Self::Time => result == &DateTime && (ints(4) || ints(6)),
            Self::DateTime => result == &DateTime && (ints(7) || ints(9)),
            Self::Join => result == &DateTime && parameters == [DateTime, DateTime],
            Self::Split => tuple(2, DateTime) && parameters == [DateTime],
            Self::Shift => result == &DateTime && parameters == [DateTime, Int],
            Self::Duration => tuple(7, Int) && parameters == [DateTime, DateTime],
            Self::DaysDiff => result == &Int && parameters == [DateTime, DateTime],
            Self::Parse => result == &DateTime && parameters == [Str, Str],
            Self::ParseLocale => result == &DateTime && parameters == [Str, Str, Str],
            Self::Print => result == &Str && matches!(parameters, [DateTime] | [DateTime, Str]),
            Self::PrintLocale => {
                result == &Str && matches!(parameters, [DateTime, Str] | [DateTime, Str, Str])
            }
        }
    }
}

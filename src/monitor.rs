//! Headless progress behavior follows the pinned NullRascalMonitor.
use crate::command::{KeywordParameter, Type};

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) enum Monitor {
    Start,
    Step,
    End,
    Todo,
    IsCancelled,
    Warning,
}

impl Monitor {
    pub(crate) fn lookup(name: &str) -> Option<Self> {
        Some(match name {
            "jobStart" => Self::Start,
            "jobStep" => Self::Step,
            "jobEnd" => Self::End,
            "jobTodo" => Self::Todo,
            "jobIsCancelled" => Self::IsCancelled,
            "jobWarning" => Self::Warning,
            _ => return None,
        })
    }

    pub(crate) fn accepts(self, result: &Type, parameters: &[Type]) -> bool {
        let expected = if self == Self::End {
            Type::Int
        } else {
            Type::Void
        };
        result.unlabel() == &expected
            && match self {
                Self::Step => parameters == [Type::Str, Type::Str],
                Self::Warning => parameters == [Type::Str, Type::Loc],
                _ => parameters == [Type::Str],
            }
    }

    pub(crate) fn accepts_keywords(self, parameters: &[KeywordParameter]) -> bool {
        let expected: &[(&str, Type)] = match self {
            Self::Start => &[("work", Type::Int), ("totalWork", Type::Int)],
            Self::Step | Self::Todo => &[("work", Type::Int)],
            Self::End => &[("success", Type::Bool)],
            _ => &[],
        };
        parameters.len() == expected.len()
            && parameters
                .iter()
                .zip(expected)
                .all(|(parameter, (name, ty))| {
                    parameter.name == *name && parameter.ty.unlabel() == ty
                })
    }
}

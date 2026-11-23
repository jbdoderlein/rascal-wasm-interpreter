//! Fixed bindings for the pinned util::Reflective declarations.
use crate::command::{KeywordParameter, Type};
use crate::grammar_values::SyntaxType;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Reflective {
    LineSeparator,
    CompiledMode,
    ParseModule,
    EvalCommands,
    ResolveProject,
    ResolveModule,
    ProjectConfig,
    Diff,
    Fingerprint,
    FingerprintNode,
    HashCode,
    NullPointer,
    Version,
}

impl Reflective {
    pub(crate) fn lookup(name: &str) -> Option<Self> {
        Some(match name {
            "getLineSeparator" => Self::LineSeparator,
            "inCompiledMode" => Self::CompiledMode,
            "parseModuleWithSpaces" => Self::ParseModule,
            "evalCommands" => Self::EvalCommands,
            "resolveProjectOnClasspath" => Self::ResolveProject,
            "resolveModuleOnCurrentInterpreterSearchPath" => Self::ResolveModule,
            "getProjectPathConfig" => Self::ProjectConfig,
            "diff" => Self::Diff,
            "getFingerprint" => Self::Fingerprint,
            "getFingerprintNode" => Self::FingerprintNode,
            "getHashCode" => Self::HashCode,
            "throwNullPointerException" => Self::NullPointer,
            "getRascalVersion" => Self::Version,
            _ => return None,
        })
    }
    pub(crate) fn accepts_keywords(self, keywords: &[KeywordParameter]) -> bool {
        if self == Self::ProjectConfig {
            matches!(keywords,[parameter] if parameter.name == "mode" && parameter.ty.unlabel() == &Type::Named("RascalConfigMode".into()))
        } else {
            keywords.is_empty()
        }
    }
    pub(crate) fn accepts(self, result: &Type, parameters: &[Type]) -> bool {
        let result = result.unlabel();
        match self {
            Self::LineSeparator | Self::Version => result == &Type::Str && parameters.is_empty(),
            Self::CompiledMode => result == &Type::Bool && parameters.is_empty(),
            Self::ParseModule => {
                result
                    == &Type::Syntax(SyntaxType::Start(Box::new(SyntaxType::Sort(
                        "Module".into(),
                    ))))
                    && parameters == [Type::Loc]
            }
            Self::EvalCommands => {
                matches!(result,Type::List(row) if matches!(row.unlabel(), Type::Tuple(fields) if fields.len()==3 && fields.iter().all(|t|t.unlabel()==&Type::Str)))
                    && parameters == [Type::List(Box::new(Type::Str)), Type::Loc]
            }
            Self::ResolveProject | Self::ResolveModule => {
                result == &Type::Loc && parameters == [Type::Str]
            }
            Self::ProjectConfig => {
                result == &Type::Named("PathConfig".into()) && parameters == [Type::Loc]
            }
            Self::Diff => result == &Type::Str && parameters == [Type::Value, Type::Value],
            Self::Fingerprint => {
                result == &Type::Int
                    && (parameters == [Type::Value, Type::Bool]
                        || parameters == [Type::Value, Type::Int, Type::Bool])
            }
            Self::FingerprintNode => result == &Type::Int && parameters == [Type::Node],
            Self::HashCode => result == &Type::Int && parameters == [Type::Value],
            Self::NullPointer => result == &Type::Void && parameters.is_empty(),
        }
    }
}

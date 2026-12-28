//! Fixed Rust bindings for selected native declarations in source modules.
//! D20 keeps ordinary source functions, scopes, and typed function calls.
use crate::benchmark::Benchmark;
use crate::command::{KeywordParameter, Type};
use crate::datetime_native::DateTimeNative;
use crate::ide_services::IdeService;
use crate::location::LocationNative;
use crate::monitor::Monitor;
use crate::reflective::Reflective;
use crate::semver::SemVerNative;
use crate::shared::Shared;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) enum HtmlIo {
    ReadFile,
    ReadString,
    WriteString,
    WriteFile,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) enum ParseErrorRecovery {
    HasErrors,
    FindErrors,
    Disambiguate,
    Prune,
}

impl ParseErrorRecovery {
    fn lookup(name: &str) -> Option<Self> {
        Some(match name {
            "hasParseErrors" => Self::HasErrors,
            "findAllParseErrors" => Self::FindErrors,
            "disambiguateParseErrors" => Self::Disambiguate,
            "pruneAmbiguities" => Self::Prune,
            _ => return None,
        })
    }

    fn accepts(self, result: &Type, parameters: &[Type]) -> bool {
        let tree = Type::Named("Tree".into());
        match self {
            Self::HasErrors => result == &Type::Bool && parameters == [tree],
            Self::FindErrors => {
                parameters == [tree.clone()] && result == &Type::List(Shared::from(tree))
            }
            Self::Disambiguate | Self::Prune => {
                matches!(result, Type::Parameter(_, bound) if bound.as_ref() == &tree)
                    && matches!(parameters, [parameter] if parameter == result)
            }
        }
    }

    fn accepts_keywords(self, keywords: &[KeywordParameter]) -> bool {
        match self {
            Self::HasErrors | Self::FindErrors => keywords.is_empty(),
            Self::Disambiguate => matches!(keywords, [parameter]
                if parameter.name == "allowAmbiguity" && parameter.ty == Type::Bool),
            Self::Prune => matches!(keywords, [parameter]
                if parameter.name == "maxDepth" && parameter.ty == Type::Int),
        }
    }
}

impl HtmlIo {
    fn lookup(name: &str) -> Option<Self> {
        Some(match name {
            "readHTMLFile" => Self::ReadFile,
            "readHTMLString" => Self::ReadString,
            "writeHTMLString" => Self::WriteString,
            "writeHTMLFile" => Self::WriteFile,
            _ => return None,
        })
    }

    fn accepts(self, result: &Type, parameters: &[Type]) -> bool {
        use Type::{Loc, Named, Str, Void};
        let element = || Named("HTMLElement".into());
        match self {
            Self::ReadFile => result == &element() && parameters == [Loc],
            Self::ReadString => result == &element() && parameters == [Str],
            Self::WriteString => result == &Str && parameters == [element()],
            Self::WriteFile => result == &Void && parameters == [Loc, element()],
        }
    }

    fn accepts_keywords(self, keywords: &[KeywordParameter]) -> bool {
        use Type::{Bool, Int, Loc, Named, Str};
        let read = [
            ("base", Loc),
            ("trackOrigins", Bool),
            ("includeEndTags", Bool),
            ("src", Loc),
        ];
        let write = [
            ("charset", Str),
            ("escapeMode", Named("HTMLEscapeMode".into())),
            ("outline", Bool),
            ("prettyPrint", Bool),
            ("indentAmount", Int),
            ("maxPaddingWidth", Int),
            ("syntax", Named("HTMLSyntax".into())),
            ("dropOrigins", Bool),
            ("normalise", Bool),
        ];
        let expected = match self {
            Self::ReadFile => &read[..3],
            Self::ReadString => &read[..],
            Self::WriteString | Self::WriteFile => &write[..],
        };
        keywords.len() == expected.len()
            && keywords
                .iter()
                .zip(expected)
                .all(|(actual, (name, ty))| actual.name == *name && actual.ty.unlabel() == ty)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) enum NativeBinding {
    GraphShortestPathPair,
    Uuid,
    UuidInteger,
    MessageWrite,
    ReadManifest,
    TypeOf,
    IsEmpty,
    MapProjection,
    ListIndex,
    RelationIndex,
    ListRelationIndex,
    CollectionDelete,
    CollectionSplit,
    MathMinMax,
    StructuralEquality,
    Benchmark(Benchmark),
    Monitor(Monitor),
    Reflective(Reflective),
    Location(LocationNative),
    SemVer(SemVerNative),
    IdeService(IdeService),
    DateTime(DateTimeNative),
    HtmlIo(HtmlIo),
    ParseErrorRecovery(ParseErrorRecovery),
}
impl NativeBinding {
    pub(crate) fn accepts_keywords(self, keywords: &[KeywordParameter]) -> bool {
        if let Self::ParseErrorRecovery(operation) = self {
            return operation.accepts_keywords(keywords);
        }
        if let Self::HtmlIo(operation) = self {
            return operation.accepts_keywords(keywords);
        }
        if let Self::IdeService(operation) = self {
            return operation.accepts_keywords(keywords);
        }
        if let Self::Reflective(operation) = self {
            return operation.accepts_keywords(keywords);
        }
        if let Self::Monitor(operation) = self {
            return operation.accepts_keywords(keywords);
        }
        if self == Self::MessageWrite {
            matches!(keywords, [parameter] if parameter.name == "projectRoot" && parameter.ty.unlabel() == &Type::Loc)
        } else if self == Self::Benchmark(Benchmark::HeapDump) {
            matches!(keywords, [parameter] if parameter.name == "live" && parameter.ty.unlabel() == &Type::Bool)
        } else {
            keywords.is_empty()
        }
    }
    pub(crate) fn lookup(module: &str, name: &str, class: Option<&str>) -> Option<Self> {
        match (module, name, class) {
            (
                "util::ParseErrorRecovery",
                name,
                Some("org.rascalmpl.library.util.ParseErrorRecovery"),
            ) => ParseErrorRecovery::lookup(name).map(Self::ParseErrorRecovery),
            ("lang::html::IO", name, Some("org.rascalmpl.library.lang.html.IO")) => {
                HtmlIo::lookup(name).map(Self::HtmlIo)
            }
            ("lang::rascalcore::check::AType", "eq", Some("org.rascalmpl.library.Type")) => {
                Some(Self::StructuralEquality)
            }
            ("Relation", "index", Some("org.rascalmpl.library.Prelude")) => {
                Some(Self::RelationIndex)
            }
            ("ListRelation", "index", Some("org.rascalmpl.library.Prelude")) => {
                Some(Self::ListRelationIndex)
            }
            ("DateTime", name, Some("org.rascalmpl.library.Prelude")) => {
                DateTimeNative::lookup(name).map(Self::DateTime)
            }
            ("util::IDEServices", name, Some("org.rascalmpl.library.util.IDEServicesLibrary")) => {
                IdeService::lookup(name).map(Self::IdeService)
            }
            ("util::SemVer", name, Some("org.rascalmpl.library.util.SemVerLib")) => {
                SemVerNative::lookup(name).map(Self::SemVer)
            }
            (
                "lang::manifest::IO",
                "readManifest",
                Some("org.rascalmpl.library.lang.manifest.IO"),
            ) => Some(Self::ReadManifest),
            ("Location", name, Some("org.rascalmpl.library.Prelude")) => {
                LocationNative::lookup(name).map(Self::Location)
            }
            ("util::Reflective", name, Some("org.rascalmpl.library.util.Reflective")) => {
                Reflective::lookup(name).map(Self::Reflective)
            }
            ("util::Monitor", name, Some("org.rascalmpl.library.util.Monitor")) => {
                Monitor::lookup(name).map(Self::Monitor)
            }
            ("util::Benchmark", name, Some("org.rascalmpl.library.util.Benchmark")) => {
                Benchmark::lookup(name).map(Self::Benchmark)
            }
            ("Message", "write", Some("org.rascalmpl.library.Messages")) => {
                Some(Self::MessageWrite)
            }
            ("util::UUID", "uuid", Some("org.rascalmpl.library.Prelude")) => Some(Self::Uuid),
            ("util::UUID", "uuidi", Some("org.rascalmpl.library.Prelude")) => {
                Some(Self::UuidInteger)
            }
            (
                "analysis::graphs::Graph",
                "shortestPathPair",
                Some("org.rascalmpl.library.Prelude"),
            ) => Some(Self::GraphShortestPathPair),
            _ => None,
        }
    }
    pub(crate) fn accepts(self, result: &Type, parameters: &[Type]) -> bool {
        match self {
            Self::ParseErrorRecovery(operation) => operation.accepts(result, parameters),
            Self::MathMinMax => {
                matches!(result, Type::Parameter(_, bound) if bound.as_ref() == &Type::Num)
                    && matches!(parameters, [left, right] if left == result && right == result)
            }
            Self::HtmlIo(operation) => operation.accepts(result, parameters),
            Self::DateTime(operation) => operation.accepts(result, parameters),
            Self::IdeService(operation) => operation.accepts(result, parameters),
            Self::SemVer(operation) => operation.accepts(result, parameters),
            Self::Location(operation) => operation.accepts(result, parameters),
            Self::Reflective(operation) => operation.accepts(result, parameters),
            Self::Monitor(operation) => operation.accepts(result, parameters),
            Self::Benchmark(operation) => operation.accepts(result, parameters),
            Self::TypeOf => {
                result.unlabel() == &Type::Named("Symbol".into()) && parameters == [Type::Value]
            }
            Self::IsEmpty => {
                result.unlabel() == &Type::Bool
                    && matches!(
                        parameters,
                        [Type::List(_) | Type::Set(_) | Type::Map(..) | Type::Str]
                    )
            }
            Self::MapProjection => match parameters {
                [Type::Map(key, value)] => {
                    result == &Type::Set(key.clone())
                        || result == &Type::Set(value.clone())
                        || result == &Type::Map(value.clone(), Shared::from(Type::Set(key.clone())))
                }
                _ => false,
            },
            Self::ListIndex => {
                matches!(parameters, [Type::List(_)])
                    && result == &Type::List(Shared::from(Type::Int))
            }
            Self::RelationIndex | Self::ListRelationIndex => {
                let ([input], Type::Map(key, values)) = (parameters, result) else {
                    return false;
                };
                let row = match (self, input.unlabel()) {
                    (Self::RelationIndex, Type::Set(row))
                    | (Self::ListRelationIndex, Type::List(row)) => row,
                    _ => return false,
                };
                matches!((row.unlabel(), values.unlabel()), (Type::Tuple(fields), Type::Set(value))
                    if matches!(fields.as_slice(), [left, right]
                        if left.unlabel() == key.unlabel()
                            && right.unlabel() == value.unlabel()
                            && matches!(key.unlabel(), Type::Parameter(_, _))
                            && matches!(value.unlabel(), Type::Parameter(_, _))))
            }
            Self::CollectionDelete => match parameters {
                [Type::List(_), Type::Int] => result == &parameters[0],
                [Type::Map(key, _), arg_key] => result == &parameters[0] && key.as_ref() == arg_key,
                _ => false,
            },
            Self::CollectionSplit => match parameters {
                [Type::Str, Type::Str] => result == &Type::List(Shared::from(Type::Str)),
                [list @ Type::List(_)] => {
                    result == &Type::Tuple(vec![list.clone(), list.clone()].into())
                }
                _ => false,
            },
            Self::StructuralEquality => {
                result.unlabel() == &Type::Bool && parameters == [Type::Value, Type::Value]
            }
            Self::ReadManifest => {
                parameters == [Type::Loc]
                    && matches!(result.unlabel(), Type::Map(key, val) if key.unlabel() == &Type::Str && val.unlabel() == &Type::Str)
            }
            Self::MessageWrite => {
                result.unlabel() == &Type::Str
                    && matches!(parameters, [Type::List(element)] if element.unlabel() == &Type::Named("Message".into()))
            }
            Self::Uuid => result.unlabel() == &Type::Loc && parameters.is_empty(),
            Self::UuidInteger => result.unlabel() == &Type::Int && parameters.is_empty(),
            Self::GraphShortestPathPair => {
                let Type::List(element) = result.unlabel() else {
                    return false;
                };
                if !matches!(element.unlabel(),Type::Parameter(_,bound) if bound.unlabel()==&Type::Value)
                {
                    return false;
                }
                let [graph, from, to] = parameters else {
                    return false;
                };
                let Type::Set(row) = graph.unlabel() else {
                    return false;
                };
                let Type::Tuple(fields) = row.unlabel() else {
                    return false;
                };
                fields.len() == 2
                    && fields.iter().all(|t| t.unlabel() == element.unlabel())
                    && from.unlabel() == element.unlabel()
                    && to.unlabel() == element.unlabel()
            }
        }
    }
}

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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum HtmlIo {
    ReadFile,
    ReadString,
    WriteString,
    WriteFile,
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum NativeBinding {
    GraphShortestPathPair,
    Uuid,
    UuidInteger,
    MessageWrite,
    ReadManifest,
    TypeOf,
    IsEmpty,
    MapRange,
    RelationRange,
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
}
impl NativeBinding {
    pub(crate) fn accepts_keywords(self, keywords: &[KeywordParameter]) -> bool {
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
            ("lang::html::IO", name, Some("org.rascalmpl.library.lang.html.IO")) => {
                HtmlIo::lookup(name).map(Self::HtmlIo)
            }
            ("lang::rascalcore::check::AType", "eq", Some("org.rascalmpl.library.Type")) => {
                Some(Self::StructuralEquality)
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
            Self::MapRange => match parameters {
                [Type::Map(_, value)] => result == &Type::Set(value.clone()),
                _ => false,
            },
            Self::RelationRange => match parameters {
                [Type::Set(element)] => match element.as_ref() {
                    Type::Tuple(fields) if (2..=5).contains(&fields.len()) => {
                        let output = if fields.len() == 2 {
                            fields[1].clone()
                        } else {
                            Type::Tuple(fields[1..].to_vec())
                        };
                        result == &Type::Set(Box::new(output))
                    }
                    _ => false,
                },
                _ => false,
            },
            Self::CollectionDelete => match parameters {
                [Type::List(_), Type::Int] => result == &parameters[0],
                [Type::Map(key, _), arg_key] => result == &parameters[0] && key.as_ref() == arg_key,
                _ => false,
            },
            Self::CollectionSplit => match parameters {
                [Type::Str, Type::Str] => result == &Type::List(Box::new(Type::Str)),
                [list @ Type::List(_)] => result == &Type::Tuple(vec![list.clone(), list.clone()]),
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

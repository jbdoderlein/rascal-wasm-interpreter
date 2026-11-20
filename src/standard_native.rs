//! Fixed Rust bindings for selected native declarations in source modules.
//! D20 keeps ordinary source functions, scopes, and typed function calls.
use crate::command::{KeywordParameter, Type};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum NativeBinding {
    GraphShortestPathPair,
    Uuid,
    UuidInteger,
    MessageWrite,
    TypeOf,
}
impl NativeBinding {
    pub(crate) fn accepts_keywords(self, keywords: &[KeywordParameter]) -> bool {
        if self == Self::MessageWrite {
            matches!(keywords, [parameter] if parameter.name == "projectRoot" && parameter.ty.unlabel() == &Type::Loc)
        } else {
            keywords.is_empty()
        }
    }
    pub(crate) fn lookup(module: &str, name: &str, class: Option<&str>) -> Option<Self> {
        match (module, name, class) {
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
            Self::TypeOf => {
                result.unlabel() == &Type::Named("Symbol".into()) && parameters == [Type::Value]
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

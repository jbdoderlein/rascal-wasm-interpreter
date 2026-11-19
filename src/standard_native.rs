//! Fixed Rust bindings for selected native declarations in source modules.
//! D20 keeps ordinary source functions, scopes, and typed function calls.
use crate::command::Type;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum NativeBinding {
    GraphShortestPathPair,
}
impl NativeBinding {
    pub(crate) fn lookup(module: &str, name: &str, class: Option<&str>) -> Option<Self> {
        match (module, name, class) {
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

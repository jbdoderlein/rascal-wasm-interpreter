//! Fixed signatures for the headless IDE services.
use crate::command::{KeywordParameter, Type};

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) enum IdeService {
    Browse,
    Edit,
    ApplyEdits,
    InteractiveContent,
    Message,
    RegisterDiagnostics,
    UnregisterDiagnostics,
}

impl IdeService {
    pub fn lookup(name: &str) -> Option<Self> {
        Some(match name {
            "browse" => Self::Browse,
            "edit" => Self::Edit,
            "applyDocumentsEdits" => Self::ApplyEdits,
            "showInteractiveContent" => Self::InteractiveContent,
            "showMessage" | "logMessage" => Self::Message,
            "registerDiagnostics" => Self::RegisterDiagnostics,
            "unregisterDiagnostics" => Self::UnregisterDiagnostics,
            _ => return None,
        })
    }

    pub fn accepts(self, result: &Type, parameters: &[Type]) -> bool {
        if result.unlabel() != &Type::Void {
            return false;
        }
        let named = |ty: &Type, name: &str| matches!(ty.unlabel(), Type::Named(n) if n == name);
        match (self, parameters) {
            (Self::Browse | Self::Edit, [Type::Loc]) => true,
            (Self::InteractiveContent, [ty]) => named(ty, "Content"),
            (Self::Message, [ty]) => named(ty, "Message"),
            (Self::RegisterDiagnostics, [Type::List(ty)]) => named(ty, "Message"),
            (Self::ApplyEdits, [Type::List(ty)]) => named(ty, "FileSystemChange"),
            (Self::UnregisterDiagnostics, [Type::List(ty)]) => ty.unlabel() == &Type::Loc,
            _ => false,
        }
    }

    pub fn accepts_keywords(self, keywords: &[KeywordParameter]) -> bool {
        let column = |parameter: &KeywordParameter| {
            parameter.name == "viewColumn"
                && matches!(parameter.ty.unlabel(), Type::Named(name) if name == "ViewColumn")
        };
        match self {
            Self::Browse | Self::InteractiveContent => {
                matches!(keywords, [title, view] if title.name == "title" && title.ty.unlabel() == &Type::Str && column(view))
            }
            Self::Edit => matches!(keywords, [view] if column(view)),
            _ => keywords.is_empty(),
        }
    }
}

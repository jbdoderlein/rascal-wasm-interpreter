//! Prepare a restricted Rascal grammar module through the shared parser engine.

use std::collections::BTreeMap;
use std::fmt;

use crate::{
    Associativity, Condition, Grammar, GrammarBuilder, GrammarError, Location, NodeId, Nonterminal,
    ParseError, ParseErrorKind, ParseForest, Span, Symbol,
};

pub(crate) const RASCAL_KEYWORDS: &[&str] = &[
    "alias",
    "all",
    "anno",
    "any",
    "append",
    "assert",
    "assoc",
    "bag",
    "bool",
    "bracket",
    "break",
    "case",
    "catch",
    "continue",
    "data",
    "datetime",
    "default",
    "dynamic",
    "else",
    "extend",
    "fail",
    "false",
    "filter",
    "finally",
    "for",
    "if",
    "import",
    "in",
    "insert",
    "int",
    "it",
    "join",
    "keyword",
    "layout",
    "lexical",
    "list",
    "loc",
    "lrel",
    "map",
    "mod",
    "module",
    "node",
    "non-assoc",
    "notin",
    "num",
    "o",
    "one",
    "private",
    "public",
    "rat",
    "real",
    "rel",
    "return",
    "set",
    "solve",
    "start",
    "str",
    "switch",
    "syntax",
    "tag",
    "test",
    "throw",
    "throws",
    "true",
    "try",
    "tuple",
    "type",
    "value",
    "visit",
    "void",
    "while",
];

#[derive(Debug)]
pub enum GrammarModuleError {
    Parse(ParseError),
    AmbiguousSource(Location),
    Definition { message: String, location: Location },
    InvalidGrammar(GrammarError),
    UnknownNonterminal(String),
}

impl fmt::Display for GrammarModuleError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Parse(error) => error.fmt(f),
            Self::AmbiguousSource(location) => write!(
                f,
                "Ambiguous grammar source at {}:{}.",
                location.source, location.offset
            ),
            Self::Definition { message, location } => {
                write!(f, "{message} At {}:{}.", location.source, location.offset)
            }
            Self::InvalidGrammar(error) => error.fmt(f),
            Self::UnknownNonterminal(name) => {
                write!(f, "Nonterminal {name:?} is not defined in this module.")
            }
        }
    }
}

impl std::error::Error for GrammarModuleError {}

/// A prepared grammar module. This is not an executable Rascal module.
#[derive(Debug)]
pub struct GrammarModule {
    name: String,
    grammar: Grammar,
    symbols: BTreeMap<String, Nonterminal>,
}

#[derive(Debug)]
pub(crate) struct GrammarDefinitions {
    pub name: String,
    pub symbols: BTreeMap<String, Nonterminal>,
    pub declarations: Vec<Declaration>,
    pub kinds: BTreeMap<String, String>,
}

impl GrammarDefinitions {
    pub(crate) fn symbol_name(&self, nt: Nonterminal) -> &str {
        self.symbols
            .iter()
            .find(|(_, value)| **value == nt)
            .map(|(name, _)| name.as_str())
            .unwrap()
    }
}

impl GrammarModule {
    pub fn name(&self) -> &str {
        &self.name
    }
    pub fn grammar(&self) -> &Grammar {
        &self.grammar
    }

    /// Parse text with a declared nonterminal. Retain the internal ambiguity forest.
    pub fn parse(
        &self,
        nonterminal: &str,
        source: impl Into<String>,
        input: impl Into<String>,
    ) -> Result<ParseForest, GrammarModuleError> {
        self.parse_with_interrupt(nonterminal, source, input, &|| false)
    }

    /// Stop at a parser checkpoint when the host requests interruption.
    pub fn parse_with_interrupt(
        &self,
        nonterminal: &str,
        source: impl Into<String>,
        input: impl Into<String>,
        interrupt: &dyn Fn() -> bool,
    ) -> Result<ParseForest, GrammarModuleError> {
        let symbol = self
            .symbols
            .get(nonterminal)
            .copied()
            .ok_or_else(|| GrammarModuleError::UnknownNonterminal(nonterminal.into()))?;
        self.grammar
            .parse_start(symbol, source, input, interrupt)
            .map_err(GrammarModuleError::Parse)
    }
}

/// Prepare syntax, lexical, layout, and keyword declarations through public grammar values.
/// At least one closed nonterminal is required. Imports and executable declarations are not accepted.
pub fn prepare_grammar_module(
    source: impl Into<String>,
    text: impl Into<String>,
) -> Result<GrammarModule, GrammarModuleError> {
    prepare_grammar_module_with_interrupt(source, text, &|| false)
}

/// Stop at source parser and lowering checkpoints when the host requests interruption.
pub fn prepare_grammar_module_with_interrupt(
    source: impl Into<String>,
    text: impl Into<String>,
    interrupt: &dyn Fn() -> bool,
) -> Result<GrammarModule, GrammarModuleError> {
    prepare_grammar_module_with_contexts(source.into(), text.into(), &[], interrupt)
}

/// Retain the defining module and its visible layout dependencies during grammar preparation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct GrammarContext {
    pub module: String,
    pub dependencies: Vec<String>,
    pub span: Span,
}

pub(crate) fn prepare_grammar_module_with_contexts(
    source: String,
    text: String,
    contexts: &[GrammarContext],
    interrupt: &dyn Fn() -> bool,
) -> Result<GrammarModule, GrammarModuleError> {
    let definitions = read_grammar_definitions_with_contexts(source, text, contexts, interrupt)?;
    let location = definitions.declarations[0].location.clone();
    let (grammar, symbols) = crate::grammar_values::compile_module(&definitions, interrupt)
        .map_err(|message| {
            if message == "Interrupted" {
                let mut location = location;
                location.length = 0;
                location.end = location.begin.clone();
                GrammarModuleError::Parse(ParseError {
                    kind: ParseErrorKind::Interrupted,
                    location,
                    expected: vec![],
                })
            } else {
                GrammarModuleError::Definition { message, location }
            }
        })?;
    Ok(GrammarModule {
        name: definitions.name,
        grammar,
        symbols,
    })
}

pub(crate) fn read_grammar_definitions_with_contexts(
    source: String,
    text: String,
    contexts: &[GrammarContext],
    interrupt: &dyn Fn() -> bool,
) -> Result<GrammarDefinitions, GrammarModuleError> {
    let meta = declaration_grammar();
    let forest = meta
        .parse_with_interrupt(source, text, interrupt)
        .map_err(GrammarModuleError::Parse)?;
    if forest.has_ambiguity() {
        return Err(GrammarModuleError::AmbiguousSource(
            forest
                .source()
                .location(forest.node(forest.root()).span)
                .unwrap(),
        ));
    }
    Reader {
        grammar: &meta,
        forest: &forest,
        contexts,
        interrupt,
    }
    .read()
}

// All declaration syntax uses this engine. There is no separate hand-written recognizer.
fn declaration_grammar() -> Grammar {
    let mut b = GrammarBuilder::new();
    let (_, module) = add_declaration_syntax(&mut b);
    b.build(module)
        .expect("The fixed declaration grammar is valid.")
}

/// Add declaration syntax. Return the declaration and module nonterminals, in that order.
pub(crate) fn add_declaration_syntax(b: &mut GrammarBuilder) -> (Nonterminal, Nonterminal) {
    let names = [
        "Module",
        "QName",
        "Decls",
        "Decl",
        "Head",
        "Formals",
        "Formal",
        "Actuals",
        "Levels",
        "Alts",
        "Prod",
        "Mod",
        "Label",
        "Seq",
        "Sequence",
        "Alternatives",
        "Atom",
        "Primary",
        "Repeat",
        "Conditions",
        "Excepts",
        "Condition",
        "NonterminalToken",
        "Nonterminal",
        "FieldToken",
        "FieldWord",
        "Assoc",
        "GrammarTags",
        "GrammarTag",
        "GrammarTagValue",
        "GrammarTagChars",
        "NameToken",
        "EscapedNameTail",
        "StringToken",
        "InsensitiveToken",
        "ColumnToken",
        "ClassToken",
        "Name",
        "Word",
        "Tail",
        "String",
        "StringChars",
        "Insensitive",
        "InsensitiveChars",
        "ColumnNumber",
        "ColumnDigits",
        "ColumnHexDigits",
        "ClassDifference",
        "ClassUnion",
        "ClassUnionOperand",
        "Class",
        "ClassChars",
        "W",
        "Layout",
        "Comment",
        "Line",
        "BlockCommentBody",
    ];
    let nt: BTreeMap<_, _> = names
        .iter()
        .map(|name| (*name, b.nonterminal(format!("$grammarModule{name}"))))
        .collect();
    let n = |name| Symbol::Nonterminal(nt[name]);
    let l = |text: &str| Symbol::literal(text);
    let letters = vec![('a', 'z'), ('A', 'Z'), ('_', '_')];
    let name_chars = vec![('a', 'z'), ('A', 'Z'), ('0', '9'), ('_', '_')];
    b.production(
        nt["Word"],
        "word",
        vec![Symbol::CharClass(letters.clone()), n("Tail")],
    );
    b.production(nt["Tail"], "empty", vec![]);
    b.production(
        nt["Tail"],
        "tail",
        vec![n("Tail"), Symbol::CharClass(name_chars.clone())],
    );
    let nonterminal = b.production(
        nt["Nonterminal"],
        "nonterminal",
        vec![Symbol::CharClass(vec![('A', 'Z')]), n("Tail")],
    );
    b.condition(nonterminal, 1, Condition::NotFollow(name_chars.clone()));
    let field = b.production(
        nt["FieldWord"],
        "field",
        vec![Symbol::CharClass(vec![('a', 'z')]), n("Tail")],
    );
    b.condition(field, 1, Condition::NotFollow(name_chars.clone()));
    let plain_nonterminal = b.production(
        nt["NonterminalToken"],
        "token",
        vec![n("Nonterminal"), n("W")],
    );
    b.condition(plain_nonterminal, 0, Condition::NotFollow(vec![('[', '[')]));
    b.production(nt["FieldToken"], "token", vec![n("FieldWord"), n("W")]);
    let name = b.production(nt["Name"], "name", vec![n("Word")]);
    b.condition(name, 0, Condition::NotFollow(name_chars.clone()));
    // Keyword spellings follow Rascal.rsc. Associativity words remain valid names.
    for word in RASCAL_KEYWORDS.iter().copied() {
        b.condition(name, 0, Condition::Exclude(word.into()));
    }
    // Escaped Name permits keywords and hyphens. NonterminalLabel does not.
    let mut escaped_chars = name_chars.clone();
    escaped_chars.push(('-', '-'));
    b.production(nt["EscapedNameTail"], "empty", vec![]);
    b.production(
        nt["EscapedNameTail"],
        "tail",
        vec![
            n("EscapedNameTail"),
            Symbol::CharClass(escaped_chars.clone()),
        ],
    );
    let escaped_name = b.production(
        nt["Name"],
        "escaped",
        vec![l("\\"), Symbol::CharClass(letters), n("EscapedNameTail")],
    );
    b.condition(escaped_name, 2, Condition::NotFollow(escaped_chars));
    for (token, raw) in [
        ("NameToken", "Name"),
        ("StringToken", "String"),
        ("InsensitiveToken", "Insensitive"),
        ("ColumnToken", "ColumnNumber"),
        ("ClassToken", "Class"),
    ] {
        b.production(nt[token], "token", vec![n(raw), n("W")]);
    }
    // Layout takes all spaces and comments. Lists use left recursion, so that
    // the parser makes one result for each item and not one for each suffix.
    let spaces = vec![(' ', ' '), ('\t', '\n'), ('\r', '\r')];
    let layout = b.production(nt["W"], "layout", vec![n("Layout")]);
    b.condition(layout, 0, Condition::NotFollow(spaces.clone()));
    b.condition(layout, 0, Condition::NotFollowText("//".into()));
    b.condition(layout, 0, Condition::NotFollowText("/*".into()));
    b.production(nt["Layout"], "empty", vec![]);
    b.production(
        nt["Layout"],
        "space",
        vec![n("Layout"), Symbol::CharClass(spaces)],
    );
    b.production(nt["Layout"], "comment", vec![n("Layout"), n("Comment")]);
    b.production(nt["Line"], "empty", vec![]);
    let line_chars = vec![('\0', '\t'), ('\u{b}', '\u{c}'), ('\u{e}', '\u{10ffff}')];
    b.production(
        nt["Line"],
        "line",
        vec![n("Line"), Symbol::CharClass(line_chars.clone())],
    );
    let comment = b.production(nt["Comment"], "comment", vec![l("//"), n("Line")]);
    b.condition(comment, 1, Condition::NotFollow(line_chars));
    // Rascal.rsc Comment: close at the first */. Comments do not nest.
    b.production(
        nt["Comment"],
        "block",
        vec![l("/*"), n("BlockCommentBody"), l("*/")],
    );
    b.production(nt["BlockCommentBody"], "empty", vec![]);
    b.production(
        nt["BlockCommentBody"],
        "char",
        vec![
            n("BlockCommentBody"),
            Symbol::CharClass(vec![('\u{1}', ')'), ('+', '\u{10ffff}')]),
        ],
    );
    let star = b.production(
        nt["BlockCommentBody"],
        "star",
        vec![n("BlockCommentBody"), l("*")],
    );
    b.condition(star, 1, Condition::NotFollow(vec![('/', '/')]));
    b.production(
        nt["String"],
        "string",
        vec![l("\""), n("StringChars"), l("\"")],
    );
    b.production(nt["StringChars"], "empty", vec![]);
    b.production(
        nt["StringChars"],
        "plain",
        vec![
            n("StringChars"),
            Symbol::CharClass(vec![
                ('\0', '\t'),
                ('\u{b}', '\u{c}'),
                ('\u{e}', '!'),
                ('#', '['),
                (']', '\u{10ffff}'),
            ]),
        ],
    );
    b.production(
        nt["StringChars"],
        "escape",
        vec![
            n("StringChars"),
            l("\\"),
            Symbol::CharClass(vec![('\0', '\u{10ffff}')]),
        ],
    );
    b.production(
        nt["Insensitive"],
        "insensitive",
        vec![l("'"), n("InsensitiveChars"), l("'")],
    );
    b.production(nt["InsensitiveChars"], "empty", vec![]);
    b.production(
        nt["InsensitiveChars"],
        "plain",
        vec![
            n("InsensitiveChars"),
            Symbol::CharClass(vec![
                ('\0', '\t'),
                ('\u{b}', '\u{c}'),
                ('\u{e}', '!'),
                ('#', '&'),
                ('(', '['),
                (']', '\u{10ffff}'),
            ]),
        ],
    );
    b.production(
        nt["InsensitiveChars"],
        "escape",
        vec![
            n("InsensitiveChars"),
            l("\\"),
            Symbol::CharClass(vec![('\0', '\u{10ffff}')]),
        ],
    );
    let digit = Symbol::CharClass(vec![('0', '9')]);
    let hex_digit = Symbol::CharClass(vec![('0', '9'), ('a', 'f'), ('A', 'F')]);
    for (digits, character) in [
        ("ColumnDigits", digit.clone()),
        ("ColumnHexDigits", hex_digit.clone()),
    ] {
        b.production(nt[digits], "empty", vec![]);
        b.production(nt[digits], "more", vec![n(digits), character]);
    }
    let number = b.production(
        nt["ColumnNumber"],
        "decimal",
        vec![digit, n("ColumnDigits")],
    );
    b.condition(number, 1, Condition::NotFollow(name_chars.clone()));
    let hex = b.production(
        nt["ColumnNumber"],
        "hex",
        vec![
            l("0"),
            Symbol::CharClass(vec![('x', 'x'), ('X', 'X')]),
            hex_digit,
            n("ColumnHexDigits"),
        ],
    );
    b.condition(hex, 3, Condition::NotFollow(name_chars.clone()));
    b.production(
        nt["ClassDifference"],
        "difference",
        vec![n("ClassToken"), l("-"), n("W"), n("ClassToken")],
    );
    b.production(
        nt["ClassDifference"],
        "difference",
        vec![n("ClassDifference"), l("-"), n("W"), n("ClassToken")],
    );
    for operand in ["ClassToken", "ClassDifference"] {
        b.production(nt["ClassUnionOperand"], "operand", vec![n(operand)]);
    }
    for first in ["ClassUnionOperand", "ClassUnion"] {
        b.production(
            nt["ClassUnion"],
            "union",
            vec![n(first), l("||"), n("W"), n("ClassUnionOperand")],
        );
    }
    b.production(nt["Class"], "class", vec![l("["), n("ClassChars"), l("]")]);
    b.production(nt["ClassChars"], "empty", vec![]);
    b.production(
        nt["ClassChars"],
        "plain",
        vec![
            n("ClassChars"),
            Symbol::CharClass(vec![('\0', '['), ('^', '\u{10ffff}')]),
        ],
    );
    b.production(
        nt["ClassChars"],
        "escape",
        vec![
            n("ClassChars"),
            l("\\"),
            Symbol::CharClass(vec![('\0', '\u{10ffff}')]),
        ],
    );
    let module = b.production(
        nt["Module"],
        "module",
        vec![n("W"), l("module"), n("W"), n("QName"), n("Decls")],
    );
    b.condition(module, 1, Condition::NotFollow(name_chars.clone()));
    b.production(nt["QName"], "single", vec![n("NameToken")]);
    b.production(
        nt["QName"],
        "qualified",
        vec![n("QName"), l("::"), n("W"), n("NameToken")],
    );
    b.production(nt["Decls"], "empty", vec![]);
    b.production(nt["Decls"], "declarations", vec![n("Decls"), n("Decl")]);
    b.production(nt["Head"], "plain", vec![n("NameToken")]);
    b.production(
        nt["Head"],
        "generic",
        vec![
            n("Nonterminal"),
            l("["),
            n("W"),
            n("Formals"),
            l("]"),
            n("W"),
        ],
    );
    b.production(
        nt["Formal"],
        "formal",
        vec![l("&"), n("W"), n("NonterminalToken")],
    );
    b.production(nt["Formals"], "one", vec![n("Formal")]);
    b.production(
        nt["Formals"],
        "more",
        vec![n("Formal"), l(","), n("W"), n("Formals")],
    );
    b.production(nt["Actuals"], "one", vec![n("Atom")]);
    b.production(
        nt["Actuals"],
        "more",
        vec![n("Atom"), l(","), n("W"), n("Actuals")],
    );
    for kind in ["syntax", "lexical", "layout", "keyword"] {
        let id = b.production(
            nt["Decl"],
            kind,
            vec![
                l(kind),
                n("W"),
                n("Head"),
                l("="),
                n("W"),
                n("Levels"),
                l(";"),
                n("W"),
            ],
        );
        b.condition(id, 0, Condition::NotFollow(name_chars.clone()));
    }
    let start = b.production(
        nt["Decl"],
        "start",
        vec![
            l("start"),
            n("W"),
            l("syntax"),
            n("W"),
            n("Head"),
            l("="),
            n("W"),
            n("Levels"),
            l(";"),
            n("W"),
        ],
    );
    b.condition(start, 0, Condition::NotFollow(name_chars.clone()));
    b.condition(start, 2, Condition::NotFollow(name_chars.clone()));
    b.production(nt["Levels"], "one", vec![n("Alts")]);
    let priority = b.production(
        nt["Levels"],
        "levels",
        vec![n("Levels"), l(">"), n("W"), n("Alts")],
    );
    b.condition(priority, 1, Condition::NotFollow(vec![('>', '>')]));
    b.production(nt["Alts"], "one", vec![n("Prod")]);
    b.production(
        nt["Alts"],
        "alternatives",
        vec![n("Alts"), l("|"), n("W"), n("Prod")],
    );
    b.production(
        nt["Prod"],
        "production",
        vec![n("GrammarTags"), n("Mod"), n("Label"), n("Seq")],
    );
    b.production(nt["GrammarTags"], "empty", vec![]);
    b.production(
        nt["GrammarTags"],
        "tags",
        vec![n("GrammarTag"), n("GrammarTags")],
    );
    b.production(
        nt["GrammarTag"],
        "tag",
        vec![l("@"), n("NameToken"), n("GrammarTagValue")],
    );
    b.production(nt["GrammarTagValue"], "empty", vec![]);
    b.production(
        nt["GrammarTagValue"],
        "string",
        vec![l("="), n("W"), n("StringToken")],
    );
    b.production(
        nt["GrammarTagValue"],
        "contents",
        vec![l("{"), n("GrammarTagChars"), l("}"), n("W")],
    );
    b.production(nt["GrammarTagChars"], "empty", vec![]);
    b.production(
        nt["GrammarTagChars"],
        "chars",
        vec![
            n("GrammarTagChars"),
            Symbol::CharClass(vec![('\0', 'z'), ('|', '|'), ('~', '\u{10ffff}')]),
        ],
    );
    b.production(
        nt["GrammarTagChars"],
        "nested",
        vec![n("GrammarTagChars"), l("{"), n("GrammarTagChars"), l("}")],
    );
    b.production(nt["Mod"], "empty", vec![]);
    b.production(
        nt["Prod"],
        "group",
        vec![n("Assoc"), l("("), n("W"), n("Levels"), l(")"), n("W")],
    );
    for modifier in ["left", "right", "non-assoc", "assoc", "bracket"] {
        let id = b.production(nt["Mod"], modifier, vec![l(modifier), n("W")]);
        b.condition(id, 0, Condition::NotFollow(name_chars.clone()));
        if modifier != "bracket" {
            let assoc = b.production(nt["Assoc"], modifier, vec![l(modifier), n("W")]);
            b.condition(assoc, 0, Condition::NotFollow(name_chars.clone()));
        }
    }
    b.production(nt["Label"], "empty", vec![]);
    b.production(nt["Label"], "label", vec![n("NameToken"), l(":"), n("W")]);
    let empty_sequence = b.production(nt["Seq"], "empty", vec![]);
    let sequence = b.production(nt["Sequence"], "sequence", vec![n("Seq"), n("Atom")]);
    b.disallow_child(sequence, 0, empty_sequence);
    b.production(nt["Seq"], "sequence", vec![n("Seq"), n("Atom")]);
    b.production(
        nt["Atom"],
        "atom",
        vec![
            n("Primary"),
            n("Repeat"),
            n("Excepts"),
            n("FieldToken"),
            n("Conditions"),
        ],
    );
    b.production(
        nt["Atom"],
        "unlabeled",
        vec![n("Primary"), n("Repeat"), n("Conditions")],
    );
    b.production(
        nt["Primary"],
        "parameter",
        vec![l("&"), n("W"), n("NonterminalToken")],
    );
    b.production(
        nt["Primary"],
        "application",
        vec![
            n("Nonterminal"),
            l("["),
            n("W"),
            n("Actuals"),
            l("]"),
            n("W"),
        ],
    );
    for raw in [
        "NameToken",
        "StringToken",
        "InsensitiveToken",
        "ClassToken",
        "ClassDifference",
        "ClassUnion",
    ] {
        b.production(
            nt["Primary"],
            raw,
            vec![n(if raw == "NameToken" {
                "NonterminalToken"
            } else {
                raw
            })],
        );
    }
    b.production(
        nt["Primary"],
        "complement",
        vec![l("!"), n("W"), n("ClassToken")],
    );
    b.production(
        nt["Primary"],
        "sequence",
        vec![l("("), n("W"), n("Sequence"), l(")"), n("W")],
    );
    b.production(
        nt["Primary"],
        "alternative",
        vec![l("("), n("W"), n("Atom"), n("Alternatives"), l(")"), n("W")],
    );
    b.production(nt["Alternatives"], "last", vec![l("|"), n("W"), n("Atom")]);
    b.production(
        nt["Alternatives"],
        "more",
        vec![l("|"), n("W"), n("Atom"), n("Alternatives")],
    );
    b.production(
        nt["Primary"],
        "separated",
        vec![l("{"), n("W"), n("Atom"), n("Atom"), l("}"), n("W")],
    );
    b.production(nt["Primary"], "empty", vec![l("("), n("W"), l(")"), n("W")]);
    b.production(nt["Atom"], "begin-line", vec![l("^"), n("W"), n("Atom")]);
    for (operator, label) in [("<<", "precede"), ("!<<", "not-precede")] {
        b.production(
            nt["Atom"],
            label,
            vec![n("ClassToken"), l(operator), n("W"), n("Atom")],
        );
        b.production(
            nt["Atom"],
            format!("{label}-text"),
            vec![n("StringToken"), l(operator), n("W"), n("Atom")],
        );
        b.production(
            nt["Atom"],
            format!("{label}-insensitive"),
            vec![n("InsensitiveToken"), l(operator), n("W"), n("Atom")],
        );
        b.production(
            nt["Atom"],
            format!("{label}-complement"),
            vec![
                l("!"),
                n("W"),
                n("ClassToken"),
                l(operator),
                n("W"),
                n("Atom"),
            ],
        );
    }
    b.production(nt["Repeat"], "empty", vec![]);
    for op in ["*", "+", "?"] {
        b.production(nt["Repeat"], op, vec![l(op), n("W")]);
    }
    b.production(nt["Conditions"], "empty", vec![]);
    b.production(
        nt["Conditions"],
        "conditions",
        vec![n("Condition"), n("Conditions")],
    );
    for op in ["!>>", ">>"] {
        b.production(nt["Condition"], op, vec![l(op), n("W"), n("ClassToken")]);
        b.production(
            nt["Condition"],
            format!("{op}complement"),
            vec![l(op), n("W"), l("!"), n("W"), n("ClassToken")],
        );
        b.production(
            nt["Condition"],
            format!("{op}text"),
            vec![l(op), n("W"), n("StringToken")],
        );
        b.production(
            nt["Condition"],
            format!("{op}insensitive"),
            vec![l(op), n("W"), n("InsensitiveToken")],
        );
    }
    b.production(nt["Excepts"], "empty", vec![]);
    b.production(
        nt["Excepts"],
        "except",
        vec![l("!"), n("W"), n("FieldToken"), n("Excepts")],
    );
    b.production(
        nt["Condition"],
        "except",
        vec![l("!"), n("W"), n("FieldToken")],
    );
    b.production(nt["Condition"], "endline", vec![l("$"), n("W")]);
    b.production(
        nt["Condition"],
        "column",
        vec![l("@"), n("W"), n("ColumnToken")],
    );
    b.production(
        nt["Condition"],
        "exclude",
        vec![l("\\"), n("W"), n("StringToken")],
    );
    b.production(
        nt["Condition"],
        "exclude-insensitive",
        vec![l("\\"), n("W"), n("InsensitiveToken")],
    );
    b.production(
        nt["Condition"],
        "exclude-keywords",
        vec![l("\\"), n("W"), n("NonterminalToken")],
    );
    (nt["Decl"], nt["Module"])
}

struct Reader<'a> {
    grammar: &'a Grammar,
    forest: &'a ParseForest,
    interrupt: &'a dyn Fn() -> bool,
    contexts: &'a [GrammarContext],
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Atom {
    pub(crate) symbol: Symbol,
    pub(crate) empty: bool,
    pub(crate) case_insensitive: bool,
    pub(crate) parameter: Option<String>,
    pub(crate) application: Option<(String, Vec<Atom>)>,
    pub(crate) sequence: Option<Vec<Atom>>,
    pub(crate) alternatives: Option<Vec<Atom>>,
    pub(crate) separated: Option<(Box<Atom>, Box<Atom>)>,
    pub(crate) repeat: String,
    pub(crate) field: String,
    pub(crate) conditions: Vec<Condition>,
    pub(crate) before_field: Vec<Condition>,
}

impl Atom {
    pub(crate) fn unmodified(&self) -> bool {
        self.repeat.is_empty() && self.field.is_empty() && self.conditions.is_empty()
    }
}
#[derive(Clone, Debug)]
pub(crate) struct Rule {
    pub(crate) label: String,
    pub(crate) tags: Vec<(String, Option<String>)>,
    pub(crate) modifier: String,
    pub(crate) group: Option<(usize, Associativity)>,
    pub(crate) atoms: Vec<Atom>,
}
#[derive(Clone, Debug)]
pub(crate) struct Declaration {
    pub(crate) kind: String,
    pub(crate) name: String,
    pub(crate) parameters: Vec<String>,
    pub(crate) levels: Vec<Vec<Rule>>,
    pub(crate) location: Location,
    pub(crate) layout: Option<Nonterminal>,
}

impl Reader<'_> {
    fn label(&self, node: NodeId) -> &str {
        &self
            .grammar
            .production(self.forest.node(node).alternatives()[0].production)
            .label
    }
    fn children(&self, node: NodeId) -> &[NodeId] {
        &self.forest.node(node).alternatives()[0].children
    }
    /// Read a left-recursive list in source order.
    fn items(&self, mut node: NodeId) -> Vec<NodeId> {
        let mut items = Vec::new();
        while let [rest, item] = *self.children(node) {
            items.push(item);
            node = rest;
        }
        items.reverse();
        items
    }
    fn text(&self, node: NodeId) -> &str {
        self.forest
            .source()
            .slice(self.forest.node(node).span)
            .unwrap()
    }
    fn token(&self, node: NodeId) -> &str {
        let raw = self.children(node)[0];
        let text = self.text(raw);
        if self.label(raw) == "escaped" {
            &text[1..]
        } else {
            text
        }
    }
    fn error(&self, node: NodeId, message: impl Into<String>) -> GrammarModuleError {
        GrammarModuleError::Definition {
            message: message.into(),
            location: self
                .forest
                .source()
                .location(self.forest.node(node).span)
                .unwrap(),
        }
    }

    fn check_interrupt(&self, node: NodeId) -> Result<(), GrammarModuleError> {
        if !(self.interrupt)() {
            return Ok(());
        }
        let offset = self.forest.node(node).span.start;
        Err(GrammarModuleError::Parse(ParseError {
            kind: ParseErrorKind::Interrupted,
            location: self
                .forest
                .source()
                .location(Span {
                    start: offset,
                    end: offset,
                })
                .unwrap(),
            expected: Vec::new(),
        }))
    }

    fn read(&self) -> Result<GrammarDefinitions, GrammarModuleError> {
        self.check_interrupt(self.forest.root())?;
        let root = self.children(self.forest.root());
        let name = self.qualified_name(root[3])?;
        let mut builder = GrammarBuilder::new();
        let mut symbols = BTreeMap::new();
        let mut definitions = Vec::new();
        let mut kinds = BTreeMap::new();
        let mut formal_names = BTreeMap::new();
        for declaration in self.items(root[4]) {
            self.check_interrupt(declaration)?;
            let children = self.children(declaration);
            let kind = self.label(declaration).to_owned();
            let name_node = if kind == "start" {
                children[4]
            } else {
                children[2]
            };
            let (name, parameters) = self.head(name_node)?;
            if !parameters.is_empty() && !matches!(kind.as_str(), "syntax" | "lexical") {
                return Err(self.error(
                    declaration,
                    "Only syntax and lexical templates are supported.",
                ));
            }
            if parameters
                .iter()
                .enumerate()
                .any(|(i, p)| parameters[..i].contains(p))
            {
                return Err(self.error(
                    declaration,
                    "A grammar parameter is declared more than once.",
                ));
            }
            if formal_names
                .insert(name.clone(), parameters.clone())
                .is_some_and(|old| old != parameters)
            {
                return Err(self.error(
                    declaration,
                    "A grammar name has incompatible formal parameters.",
                ));
            }
            let symbol = builder.nonterminal(&name);
            let normalized_kind = if kind == "start" { "syntax" } else { &kind };
            if let Some(previous) = kinds.insert(name.clone(), normalized_kind.to_owned()) {
                if previous != normalized_kind {
                    return Err(self.error(
                        declaration,
                        "A nonterminal has incompatible declaration kinds.",
                    ));
                }
            }
            symbols.insert(name, symbol);
            definitions.push((kind, declaration));
        }
        if definitions.is_empty() {
            return Err(self.error(
                self.forest.root(),
                "The module has no grammar declarations.",
            ));
        }
        let mut declarations = Vec::new();
        for (kind, node) in definitions {
            self.check_interrupt(node)?;
            let children = self.children(node);
            let ((name, parameters), levels) = if kind == "start" {
                (self.head(children[4])?, children[7])
            } else {
                (self.head(children[2])?, children[5])
            };
            let mut levels_nodes = Vec::new();
            self.collect(levels, "levels", 0, 3, &mut levels_nodes)?;
            let mut levels = Vec::new();
            for level in levels_nodes {
                self.check_interrupt(level)?;
                let mut production_nodes = Vec::new();
                self.collect(level, "alternatives", 0, 3, &mut production_nodes)?;
                let mut rules = Vec::new();
                for production in production_nodes {
                    self.check_interrupt(production)?;
                    self.rules(production, &symbols, &mut rules)?;
                }
                levels.push(rules);
            }
            declarations.push(Declaration {
                kind,
                name,
                parameters,
                levels,
                location: self
                    .forest
                    .source()
                    .location(self.forest.node(node).span)
                    .unwrap(),
                layout: None,
            });
        }
        let owner = |declaration: &Declaration| {
            self.contexts.iter().find(|context| {
                context.span.start <= declaration.location.offset
                    && declaration.location.offset < context.span.end
            })
        };
        // Layout.rsc: a local nonmanual layout overrides layouts from dependencies.
        // Multiple active layouts have an arbitrary selection in the reference generator.
        let selected: Vec<_> = declarations
            .iter()
            .map(|declaration| {
                let context = owner(declaration);
                let same_module = |candidate: &Declaration| {
                    owner(candidate).map(|c| &c.module) == context.map(|c| &c.module)
                };
                let active = |candidate: &&Declaration| {
                    candidate.kind == "layout"
                        && candidate.levels.iter().flatten().any(|rule| {
                            !rule
                                .tags
                                .iter()
                                .any(|(name, value)| name == "manual" && value.is_none())
                        })
                };
                declarations
                    .iter()
                    .filter(active)
                    .find(|candidate| same_module(candidate))
                    .or_else(|| {
                        declarations.iter().filter(active).find(|candidate| {
                            context.is_some_and(|context| {
                                owner(candidate)
                                    .is_some_and(|c| context.dependencies.contains(&c.module))
                            })
                        })
                    })
                    .map(|candidate| symbols[&candidate.name])
            })
            .collect();
        for (declaration, layout) in declarations.iter_mut().zip(selected) {
            declaration.layout = layout;
        }
        Ok(GrammarDefinitions {
            name,
            symbols,
            declarations,
            kinds,
        })
    }

    fn head(&self, node: NodeId) -> Result<(String, Vec<String>), GrammarModuleError> {
        self.check_interrupt(node)?;
        let children = self.children(node);
        if self.label(node) == "plain" {
            return Ok((self.token(children[0]).to_owned(), vec![]));
        }
        let name = self.text(children[0]).to_owned();
        let mut formals = children[3];
        let mut parameters = Vec::new();
        loop {
            self.check_interrupt(formals)?;
            let parts = self.children(formals);
            parameters.push(self.token(self.children(parts[0])[2]).to_owned());
            if self.label(formals) == "one" {
                break;
            }
            formals = parts[3];
        }
        Ok((name, parameters))
    }

    fn qualified_name(&self, node: NodeId) -> Result<String, GrammarModuleError> {
        self.check_interrupt(node)?;
        let children = self.children(node);
        if self.label(node) == "qualified" {
            Ok(format!(
                "{}::{}",
                self.qualified_name(children[0])?,
                self.token(children[3])
            ))
        } else {
            Ok(self.token(children[0]).to_owned())
        }
    }

    fn collect(
        &self,
        node: NodeId,
        recursive: &str,
        left: usize,
        right: usize,
        result: &mut Vec<NodeId>,
    ) -> Result<(), GrammarModuleError> {
        self.check_interrupt(node)?;
        let children = self.children(node);
        if self.label(node) == recursive {
            self.collect(children[left], recursive, left, right, result)?;
            result.push(children[right]);
        } else {
            result.push(children[0]);
        }
        Ok(())
    }

    fn rules(
        &self,
        node: NodeId,
        symbols: &BTreeMap<String, Nonterminal>,
        result: &mut Vec<Rule>,
    ) -> Result<(), GrammarModuleError> {
        let mut pending = vec![(node, None)];
        while let Some((node, outer)) = pending.pop() {
            self.check_interrupt(node)?;
            if self.label(node) != "group" {
                let mut rule = self.rule(node, symbols)?;
                rule.group = outer;
                result.push(rule);
                continue;
            }
            let children = self.children(node);
            let associativity = match self.label(children[0]) {
                "left" | "assoc" => Associativity::Left,
                "right" => Associativity::Right,
                "non-assoc" => Associativity::NonAssoc,
                _ => unreachable!(),
            };
            // ParseTree.associativity flattens nested groups and priorities.
            // The outer direction replaces inner directions. Leaf attributes remain.
            let group = outer.or(Some((node.0, associativity)));
            let mut levels = vec![];
            self.collect(children[3], "levels", 0, 3, &mut levels)?;
            let mut nodes = vec![];
            for level in levels {
                self.collect(level, "alternatives", 0, 3, &mut nodes)?;
            }
            pending.extend(nodes.into_iter().rev().map(|node| (node, group)));
        }
        Ok(())
    }

    fn rule(
        &self,
        node: NodeId,
        symbols: &BTreeMap<String, Nonterminal>,
    ) -> Result<Rule, GrammarModuleError> {
        let children = self.children(node);
        let mut tags = Vec::new();
        let mut cursor = children[0];
        while self.label(cursor) != "empty" {
            let tag = self.children(self.children(cursor)[0]);
            let name = self.token(tag[1]).to_owned();
            let value = tag[2];
            let value = match self.label(value) {
                "empty" => None,
                "string" => Some(
                    self.decode(self.children(value)[2])?
                        .into_iter()
                        .map(|(c, _)| c)
                        .collect(),
                ),
                "contents" => Some(format!("{{{}}}", self.text(self.children(value)[1]))),
                _ => unreachable!(),
            };
            tags.push((name, value));
            cursor = self.children(cursor)[1];
        }
        let modifier = self.label(children[1]);
        let label = if self.label(children[2]) == "empty" {
            String::new()
        } else {
            self.token(self.children(children[2])[0]).into()
        };
        let atoms = self.atoms(children[3], symbols)?;
        Ok(Rule {
            label,
            tags,
            group: None,
            modifier: if modifier == "empty" {
                String::new()
            } else {
                modifier.into()
            },
            atoms,
        })
    }

    fn atoms(
        &self,
        sequence: NodeId,
        symbols: &BTreeMap<String, Nonterminal>,
    ) -> Result<Vec<Atom>, GrammarModuleError> {
        self.items(sequence)
            .into_iter()
            .map(|atom| self.atom(atom, symbols))
            .collect()
    }

    fn atom(
        &self,
        mut atom: NodeId,
        symbols: &BTreeMap<String, Nonterminal>,
    ) -> Result<Atom, GrammarModuleError> {
        self.check_interrupt(atom)?;
        let mut prefix_conditions = Vec::new();
        while matches!(
            self.label(atom),
            "begin-line"
                | "precede"
                | "not-precede"
                | "precede-complement"
                | "not-precede-complement"
                | "precede-text"
                | "not-precede-text"
                | "precede-insensitive"
                | "not-precede-insensitive"
        ) {
            self.check_interrupt(atom)?;
            let children = self.children(atom);
            if self.label(atom) == "begin-line" {
                let subject = children[2];
                if matches!(self.label(subject), "atom" | "unlabeled") {
                    let parts = self.children(subject);
                    let mut checks = parts[if self.label(subject) == "atom" { 4 } else { 2 }];
                    let mut high_priority_condition = false;
                    while self.label(checks) != "empty" {
                        self.check_interrupt(checks)?;
                        high_priority_condition |= matches!(
                            self.label(self.children(checks)[0]),
                            "except" | "endline" | "column"
                        );
                        checks = self.children(checks)[1];
                    }
                    // Rascal treats these line-start scopes as ambiguous source.
                    // Reject them instead of selecting one interpretation.
                    if self.label(subject) == "atom"
                        || self.label(parts[1]) != "empty"
                        || high_priority_condition
                    {
                        return Err(self.error(subject, "Line-start scope with repetition, a field label, or a postfix symbol modifier is not supported."));
                    }
                }
                prefix_conditions.push(Condition::BeginLine);
                atom = subject;
                continue;
            }
            let label = self.label(atom);
            if label.ends_with("-text") || label.ends_with("-insensitive") {
                let text = self
                    .decode(children[0])?
                    .into_iter()
                    .map(|(c, _)| c)
                    .collect();
                prefix_conditions.push(match label {
                    "precede-text" => Condition::PrecedeText(text),
                    "not-precede-text" => Condition::NotPrecedeText(text),
                    "precede-insensitive" => Condition::PrecedeInsensitive(text),
                    "not-precede-insensitive" => Condition::NotPrecedeInsensitive(text),
                    _ => unreachable!(),
                });
                atom = children[3];
                continue;
            }
            let complement = self.label(atom).ends_with("-complement");
            let operand = children[if complement { 2 } else { 0 }];
            let ranges = self.class(operand)?;
            let ranges = if complement {
                complement_class(ranges).map_err(|message| self.error(operand, message))?
            } else {
                ranges
            };
            prefix_conditions.push(if self.label(atom).starts_with("not-") {
                Condition::NotPrecede(ranges)
            } else {
                Condition::Precede(ranges)
            });
            atom = children[if complement { 5 } else { 3 }];
        }
        let children = self.children(atom);
        let primary = self.children(children[0])[0];
        let separated = if self.label(children[0]) == "separated" {
            let parts = self.children(children[0]);
            Some((
                Box::new(self.atom(parts[2], symbols)?),
                Box::new(self.atom(parts[3], symbols)?),
            ))
        } else {
            None
        };
        let nested = if self.label(children[0]) == "sequence" {
            let atoms = self.atoms(self.children(children[0])[2], symbols)?;
            let mut flattened = Vec::new();
            for mut atom in atoms {
                let nested = if atom.unmodified() {
                    atom.sequence.take()
                } else {
                    None
                };
                flattened.extend(nested.unwrap_or_else(|| vec![atom]));
            }
            Some(flattened)
        } else {
            None
        };
        let alternatives = if self.label(children[0]) == "alternative" {
            let parts = self.children(children[0]);
            let mut branches = vec![self.atom(parts[2], symbols)?];
            let mut cursor = parts[3];
            loop {
                self.check_interrupt(cursor)?;
                let parts = self.children(cursor);
                branches.push(self.atom(parts[2], symbols)?);
                if self.label(cursor) == "last" {
                    break;
                }
                cursor = parts[3];
            }
            let mut normalized = Vec::new();
            for mut branch in branches {
                let flattened = if branch.unmodified() {
                    branch.alternatives.take()
                } else {
                    None
                };
                for branch in flattened.unwrap_or_else(|| vec![branch]) {
                    if !normalized.contains(&branch) {
                        normalized.push(branch);
                    }
                }
            }
            normalized.sort();
            Some(normalized)
        } else {
            None
        };
        let parameter = if self.label(children[0]) == "parameter" {
            Some(self.token(self.children(children[0])[2]).to_owned())
        } else {
            None
        };
        let application = if self.label(children[0]) == "application" {
            let parts = self.children(children[0]);
            let name = self.text(parts[0]).to_owned();
            if !symbols.contains_key(&name) {
                return Err(self.error(
                    children[0],
                    format!("Nonterminal {name:?} is not declared."),
                ));
            }
            let mut cursor = parts[3];
            let mut actuals = Vec::new();
            loop {
                self.check_interrupt(cursor)?;
                let nodes = self.children(cursor);
                actuals.push(self.atom(nodes[0], symbols)?);
                if self.label(cursor) == "one" {
                    break;
                }
                cursor = nodes[3];
            }
            Some((name, actuals))
        } else {
            None
        };
        let symbol = match self.label(children[0]) {
            "NameToken" => {
                let name = self.token(primary);
                symbols
                    .get(name)
                    .copied()
                    .map(Symbol::from)
                    .ok_or_else(|| {
                        self.error(primary, format!("Nonterminal {name:?} is not declared."))
                    })?
            }
            "StringToken" | "InsensitiveToken" => Symbol::Literal(
                self.decode(primary)?
                    .into_iter()
                    .map(|(character, _)| character)
                    .collect(),
            ),
            "ClassToken" | "ClassDifference" => Symbol::CharClass(self.class(primary)?),
            "ClassUnion" => Symbol::CharClass(self.class_union(primary)?),
            "complement" => Symbol::CharClass(
                complement_class(self.class(self.children(children[0])[2])?)
                    .map_err(|message| self.error(primary, message))?,
            ),
            "separated" | "sequence" | "alternative" | "empty" | "parameter" | "application" => {
                Symbol::Literal(String::new())
            }
            _ => unreachable!(),
        };
        let repeat = match self.label(children[1]) {
            "empty" => "",
            value => value,
        }
        .to_owned();
        if separated.is_some() && !matches!(repeat.as_str(), "*" | "+") {
            return Err(self.error(atom, "A separated symbol requires * or +."));
        }
        let mut conditions = prefix_conditions;
        let mut before_field = Vec::new();
        let labeled = self.label(atom) == "atom";
        let field = if labeled {
            let mut excepts = children[2];
            while self.label(excepts) != "empty" {
                self.check_interrupt(excepts)?;
                let parts = self.children(excepts);
                before_field.push(Condition::Except(self.token(parts[2]).to_owned()));
                excepts = parts[3];
            }
            self.token(children[3]).to_owned()
        } else {
            String::new()
        };
        let mut cursor = children[if labeled { 4 } else { 2 }];
        while self.label(cursor) != "empty" {
            self.check_interrupt(cursor)?;
            let condition = self.children(cursor)[0];
            if self.label(condition) == "endline" {
                conditions.push(Condition::EndLine);
                cursor = self.children(cursor)[1];
                continue;
            }
            let operand = self.children(condition)[2];
            conditions.push(match self.label(condition) {
                "except" => Condition::Except(self.token(operand).to_owned()),
                "column" => {
                    let text = self.token(operand);
                    let (digits, radix) = if let Some(hex) =
                        text.strip_prefix("0x").or_else(|| text.strip_prefix("0X"))
                    {
                        (hex, 16)
                    } else if text.starts_with('0') && text.len() > 1 {
                        (text, 8)
                    } else {
                        (text, 10)
                    };
                    let column = i32::from_str_radix(digits, radix).map_err(|_| {
                        self.error(operand, "The column must be a nonnegative 32-bit integer.")
                    })?;
                    Condition::AtColumn(column as usize)
                }
                "!>>" => Condition::NotFollow(self.class(operand)?),
                "!>>complement" | ">>complement" => {
                    let operand = self.children(condition)[4];
                    let ranges = complement_class(self.class(operand)?)
                        .map_err(|message| self.error(operand, message))?;
                    if self.label(condition) == "!>>complement" {
                        Condition::NotFollow(ranges)
                    } else {
                        Condition::Follow(ranges)
                    }
                }
                "!>>text" => Condition::NotFollowText(
                    self.decode(operand)?
                        .into_iter()
                        .map(|(c, _)| c)
                        .collect(),
                ),
                ">>text" => Condition::FollowText(
                    self.decode(operand)?
                        .into_iter()
                        .map(|(c, _)| c)
                        .collect(),
                ),
                ">>insensitive" | "!>>insensitive" | "exclude-insensitive" => {
                    let text = self
                        .decode(operand)?
                        .into_iter()
                        .map(|(c, _)| c)
                        .collect();
                    match self.label(condition) {
                        ">>insensitive" => Condition::FollowInsensitive(text),
                        "!>>insensitive" => Condition::NotFollowInsensitive(text),
                        _ => Condition::ExcludeInsensitive(text),
                    }
                }
                ">>" => Condition::Follow(self.class(operand)?),
                "exclude-keywords" => Condition::ExcludeKeywords {
                    name: self.token(operand).to_owned(),
                    words: vec![],
                },
                "exclude" => Condition::Exclude(
                    self.decode(operand)?
                        .into_iter()
                        .map(|(character, _)| character)
                        .collect(),
                ),
                _ => unreachable!(),
            });
            cursor = self.children(cursor)[1];
        }
        before_field.sort();
        before_field.dedup();
        conditions.sort();
        conditions.dedup();
        Ok(Atom {
            empty: self.label(children[0]) == "empty",
            case_insensitive: self.label(children[0]) == "InsensitiveToken",
            parameter,
            application,
            symbol,
            sequence: nested,
            alternatives,
            separated,
            repeat,
            field,
            conditions,
            before_field,
        })
    }

    fn decode(&self, token: NodeId) -> Result<Vec<(char, bool)>, GrammarModuleError> {
        decode_token(
            self.token(token),
            false,
            || self.check_interrupt(token),
            |message| self.error(token, message),
        )
    }

    fn class_union(&self, mut node: NodeId) -> Result<Vec<(char, char)>, GrammarModuleError> {
        let mut ranges = Vec::new();
        while self.label(node) == "union" {
            self.check_interrupt(node)?;
            let children = self.children(node);
            ranges.extend(self.class(self.children(children[3])[0])?);
            node = children[0];
        }
        ranges.extend(self.class(self.children(node)[0])?);
        Ok(normalize_class(ranges))
    }

    fn class(&self, token: NodeId) -> Result<Vec<(char, char)>, GrammarModuleError> {
        let mut operations = Vec::new();
        let mut first = token;
        while self.label(first) == "difference" {
            self.check_interrupt(first)?;
            let children = self.children(first);
            operations.push(children[3]);
            first = children[0];
        }
        let mut ranges = self.class_token(first)?;
        for right in operations.into_iter().rev() {
            let excluded = self.class_token(right)?;
            ranges = subtract_classes(&ranges, &excluded)
                .map_err(|message| self.error(token, message))?;
        }
        Ok(ranges)
    }

    fn class_token(&self, token: NodeId) -> Result<Vec<(char, char)>, GrammarModuleError> {
        class_ranges(
            self.token(token),
            false,
            || self.check_interrupt(token),
            |message| self.error(token, message),
        )
    }
}

fn decode_token<E>(
    text: &str,
    class: bool,
    check: impl Fn() -> Result<(), E>,
    error: impl Fn(String) -> E,
) -> Result<Vec<(char, bool)>, E> {
    let text = &text[1..text.len() - 1];
    let mut characters = text.chars();
    let mut result = Vec::new();
    while let Some(character) = characters.next() {
        check()?;
        if character != '\\' {
            if !class && matches!(character, '\'' | '"' | '<' | '>') {
                return Err(error("Escape the quote or angle bracket in the string.".into()));
            }
            if !class || !character.is_whitespace() {
                result.push((character, false));
            }
            continue;
        }
        let Some(escape) = characters.next() else {
            return Err(error("Incomplete escape.".into()));
        };
        let decoded = match escape {
            'n' => '\n',
            'r' => '\r',
            't' => '\t',
            'b' => '\u{8}',
            'f' => '\u{c}',
            '\'' => '\'',
            '\\' => '\\',
            '"' => '"',
            '<' | '>' => escape,
            ' ' | '[' | ']' | '-' if class => escape,
            'a' | 'u' | 'U' => {
                let count = match escape {
                    'a' => 2,
                    'u' => 4,
                    _ => 6,
                };
                let digits: String = characters.by_ref().take(count).collect();
                if digits.len() != count
                    || !digits
                        .chars()
                        .all(|character| character.is_ascii_hexdigit())
                {
                    return Err(error("Invalid Unicode escape.".into()));
                }
                let value = u32::from_str_radix(&digits, 16).unwrap();
                if escape == 'a' && value > 127 {
                    return Err(error("ASCII escape exceeds 127.".into()));
                }
                char::from_u32(value).ok_or_else(|| {
                    error("The escape is not a Unicode scalar value.".into())
                })?
            }
            _ => return Err(error(format!("Unsupported escape \\{escape}."))),
        };
        result.push((decoded, true));
    }
    Ok(result)
}

pub(crate) fn class_ranges<E>(
    text: &str,
    complemented: bool,
    check: impl Fn() -> Result<(), E>,
    error: impl Fn(String) -> E,
) -> Result<Vec<(char, char)>, E> {
    let characters = decode_token(text, true, &check, &error)?;
    if characters.contains(&('[', false)) {
        return Err(error("Nested character classes are not supported.".into()));
    }
    let mut ranges = Vec::new();
    let mut index = 0;
    while index < characters.len() {
        check()?;
        let check = |value: (char, bool)| {
            if !value.1 && matches!(value.0, '-' | '"' | '\'' | '<' | '>') {
                Err(error("Escape the special character in the character class.".into()))
            } else {
                Ok(())
            }
        };
        check(characters[index])?;
        if index + 2 < characters.len() && characters[index + 1] == ('-', false) {
            check(characters[index + 2])?;
            ranges.push((characters[index].0, characters[index + 2].0));
            index += 3;
        } else {
            ranges.push((characters[index].0, characters[index].0));
            index += 1;
        }
    }
    let ranges = normalize_class(ranges);
    if complemented {
        complement_class(ranges).map_err(|message| error(message.into()))
    } else {
        Ok(ranges)
    }
}

pub(crate) fn normalize_class(mut ranges: Vec<(char, char)>) -> Vec<(char, char)> {
    if ranges.iter().any(|(a, b)| a > b) {
        return ranges;
    }
    ranges.sort_unstable();
    let mut normalized: Vec<(char, char)> = Vec::new();
    for (a, b) in ranges {
        if let Some(last) = normalized.last_mut() {
            if a as u32 <= (last.1 as u32).saturating_add(1) {
                last.1 = last.1.max(b);
                continue;
            }
        }
        normalized.push((a, b));
    }
    normalized
}

fn complement_class(mut ranges: Vec<(char, char)>) -> Result<Vec<(char, char)>, &'static str> {
    ranges.sort_unstable();
    let mut result = Vec::new();
    // Characters.rsc defines complement over 1..=0x10ffff. NUL is excluded.
    let mut cursor = 1u32;
    let scalar = |n| {
        char::from_u32(n)
            .ok_or("Complement boundaries at UTF-16 surrogate code points are not supported.")
    };
    for (a, b) in ranges {
        let a = a as u32;
        let b = b as u32;
        if b < cursor {
            continue;
        }
        if cursor < a {
            result.push((scalar(cursor)?, scalar(a - 1)?));
        }
        cursor = cursor.max(b.saturating_add(1));
    }
    if cursor <= 0x10ffff {
        result.push((scalar(cursor)?, scalar(0x10ffff)?));
    }
    Ok(result)
}

fn subtract_classes(
    left: &[(char, char)],
    right: &[(char, char)],
) -> Result<Vec<(char, char)>, &'static str> {
    if left.iter().chain(right).any(|(first, last)| first > last) {
        return Err("A character range must start at or before its end.");
    }
    let mut result = Vec::new();
    let mut exclusions = right.iter().peekable();
    for &(first, last) in left {
        let mut cursor = first as u32;
        let end = last as u32;
        while let Some(&&(first, last)) = exclusions.peek() {
            let first = first as u32;
            let last = last as u32;
            if first > end {
                break;
            }
            if first > cursor {
                add_scalar_range(&mut result, cursor, first - 1);
            }
            cursor = cursor.max(last + 1);
            if last > end {
                break;
            }
            exclusions.next();
        }
        if cursor <= end {
            add_scalar_range(&mut result, cursor, end);
        }
    }
    Ok(result)
}

fn add_scalar_range(result: &mut Vec<(char, char)>, first: u32, last: u32) {
    // Keep the same single range when it crosses the surrogate interval.
    let first = char::from_u32(first).unwrap_or('\u{e000}');
    let last = char::from_u32(last).unwrap_or('\u{d7ff}');
    if first <= last {
        result.push((first, last));
    }
}

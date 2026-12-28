//! Runtime grammar declarations and retained ParseTree callables.
use super::*;
use crate::grammar_values::{RecoveryOptions, SyntaxType};
use crate::standard_library::require;
use crate::value::ParserValue;

#[derive(Clone, Debug, Default)]
pub(super) struct GrammarEnvironment {
    pub types: BTreeMap<String, SyntaxType>,
    pub declarations: Vec<GrammarEntry>,
    pub definitions: crate::shared::Shared<crate::entries::Entries>,
}

impl crate::image::Stored for GrammarEnvironment {
    /// Only a new declaration uses the text of the other declarations.
    fn write(&self, w: &mut crate::image::Writer) {
        self.types.write(w);
        self.definitions.write(w);
    }
    fn read(r: &mut crate::image::Reader) -> Self {
        Self {
            types: BTreeMap::read(r),
            declarations: Vec::new(),
            definitions: Shared::read(r),
        }
    }
}

/// Keep each declaration in its defining module when grammars are combined.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(super) struct GrammarEntry {
    pub code: String,
    pub module: String,
    pub dependencies: Vec<String>,
}

pub(super) fn grammar_source(
    entries: &[GrammarEntry],
) -> (String, Vec<crate::grammar_module::GrammarContext>) {
    let mut code = String::from("module RuntimeGrammar\n");
    let mut contexts = Vec::new();
    let mut offset = code.chars().count();
    for entry in entries {
        let end = offset + entry.code.chars().count();
        contexts.push(crate::grammar_module::GrammarContext {
            module: entry.module.clone(),
            dependencies: entry.dependencies.clone(),
            span: Span { start: offset, end },
        });
        code.push_str(&entry.code);
        code.push('\n');
        offset = end + 1;
    }
    (code, contexts)
}

impl GrammarEnvironment {
    pub(super) fn merge(&mut self, other: &Self) {
        self.types.extend(other.types.clone());
        for declaration in &other.declarations {
            if !self.declarations.contains(declaration) {
                self.declarations.push(declaration.clone());
            }
        }
        for (symbol, production) in &other.definitions {
            if let Some((_, existing)) = self
                .definitions
                .iter_mut()
                .find(|(key, _)| key.equal(symbol).unwrap_or(false))
            {
                if let (
                    Value::Data {
                        constructor: a,
                        fields: af,
                        ..
                    },
                    Value::Data {
                        constructor: b,
                        fields: bf,
                        ..
                    },
                ) = (existing, production)
                {
                    if a == "choice" && b == "choice" {
                        if let (Some(Value::Set(alternatives)), Some(Value::Set(added))) =
                            (af.get_mut(1), bf.get(1))
                        {
                            for production in added {
                                if !alternatives
                                    .iter()
                                    .any(|old| old.equal(production).unwrap_or(false))
                                {
                                    alternatives.push(production.clone());
                                }
                            }
                        }
                    }
                }
            } else {
                self.definitions.push((symbol.clone(), production.clone()));
            }
        }
    }
}

impl Evaluator<'_> {
    /// The compiled grammar for a start symbol and a map of definitions.
    pub(super) fn prepared_grammar(
        &self,
        symbol: &Value,
        definitions: &Value,
        span: Span,
    ) -> Result<Arc<crate::grammar_values::PreparedGrammar>, ExecutionError> {
        let patterns = &self.session.concrete_patterns;
        if let Value::Map(definitions) = definitions {
            if let Some(known) = patterns.borrow().parser(symbol, definitions) {
                self.check(span)?;
                return Ok(known);
            }
        }
        let grammar = crate::grammar_values::prepare(symbol, definitions, self.interrupt)
            .map_err(|message| self.grammar_error(message, span))?;
        let grammar = Arc::new(grammar);
        if let Value::Map(definitions) = definitions {
            patterns
                .borrow_mut()
                .keep_parser(symbol, definitions, grammar.clone());
        }
        Ok(grammar)
    }
    pub(super) fn inline_parse(
        &mut self,
        ty: &Type,
        input: TypedValue,
        span: Span,
    ) -> Result<TypedValue, ExecutionError> {
        require!(self, "runtime", "parser", span);
        let expected = self.resolve_type(ty, span)?;
        let Type::Syntax(symbol) = &expected else {
            return Err(self.error(
                self.trim_span(span),
                "UnsupportedOperation",
                "Inline parsing requires a syntax type.",
            ));
        };
        if !input.ty.is_subtype_of(&Type::Str) && !input.ty.is_subtype_of(&Type::Loc) {
            return Err(self.error(
                self.trim_span(span),
                "UnsupportedOperation",
                "Inline parsing requires a string or resource location type.",
            ));
        }
        let environment = self.concrete_grammar(span)?;
        fn canonical(symbol: &SyntaxType, types: &BTreeMap<String, SyntaxType>) -> SyntaxType {
            match symbol {
                SyntaxType::Sort(name) => {
                    types.get(name).cloned().unwrap_or_else(|| symbol.clone())
                }
                SyntaxType::Start(inner) => SyntaxType::Start(Box::new(canonical(inner, types))),
                _ => symbol.clone(),
            }
        }
        let root = canonical(symbol, &environment.types);
        if !matches!(
            &root,
            SyntaxType::Sort(_) | SyntaxType::Lex(_) | SyntaxType::Layouts(_)
        ) && !matches!(&root, SyntaxType::Start(inner) if matches!(inner.as_ref(),SyntaxType::Sort(_)))
        {
            return Err(self.error(
                self.trim_span(span),
                "UnsupportedOperation",
                "This syntax symbol cannot be used for inline parsing.",
            ));
        }
        let (text, origin) = match &input.value {
            Value::String(text) => (text.clone(), self.source.name().to_owned()),
            Value::Location(location) => (
                self.resource_text(location, span, true, None)?,
                location.uri(),
            ),
            _ => unreachable!("The operand has a string or resource location type."),
        };
        let definitions = Value::Map(environment.definitions.clone());
        let grammar = self.prepared_grammar(&root.symbol(), &definitions, span)?;
        let value = grammar
            // Expression.AsType parses with allowAmbiguity=true and an unlimited ambiguity depth.
            .parse(
                &origin,
                &text,
                crate::grammar_values::ParseOptions {
                    allow_ambiguity: true,
                    max_amb_depth: i64::MAX,
                    ..Default::default()
                },
                self.interrupt,
            )
            .map_err(|failure| self.parse_exception(failure))?;
        Ok(TypedValue {
            value,
            ty: expected,
        })
    }

    pub(super) fn declare_grammar(
        &mut self,
        code: &str,
        span: Span,
    ) -> Result<TypedValue, ExecutionError> {
        let mut declarations = self.session.grammar_environment.declarations.clone();
        declarations.push(GrammarEntry {
            code: code.into(),
            module: "$repl$".into(),
            dependencies: self.session.imports.iter().cloned().collect(),
        });
        let (source, contexts) = grammar_source(&declarations);
        let (types, definitions) = crate::grammar_values::declarations_with_contexts(
            self.source.name(),
            &source,
            &contexts,
            self.interrupt,
        )
        .map_err(|diagnostic| self.error(span, &diagnostic.kind, diagnostic.message))?;
        for name in types.keys() {
            if self.session.datatypes.contains_key(name)
                || self.session.aliases.contains_key(name.as_str())
            {
                return Err(self.error(
                    span,
                    "RedeclaredType",
                    "A grammar type conflicts with an existing type.",
                ));
            }
        }
        let Value::Map(definitions) = definitions else {
            unreachable!("Grammar definitions form a map.")
        };
        self.check(span)?;
        self.session.grammar_environment = GrammarEnvironment {
            types,
            declarations,
            definitions,
        }
        .into();
        Ok(TypedValue::plain(Value::Void))
    }

    pub(super) fn reify_with_grammar(&self, ty: &Type) -> Result<Value, &'static str> {
        let mut value = crate::reification::reify(ty, &self.session.datatypes, self.interrupt)?;
        let Value::Data { fields, .. } = &mut value else {
            unreachable!()
        };
        // Definitions are ordinary immutable values. A later declaration cannot change this map.
        let grammar = &self.session.grammar_environment.definitions;
        // Expression.ReifyType: `#N` for a nonterminal N has the whole grammar of the environment.
        if matches!(ty.unlabel(), Type::Syntax(_)) {
            let Value::Map(definitions) = &mut fields[1] else {
                unreachable!()
            };
            definitions.extend(grammar.clone());
            return Ok(value);
        }
        // TypeReifier: each nonterminal in the type, also in a reached ADT, adds the rules
        // that NonTerminalType.addRulesForSort reaches from it.
        let mut starts = Vec::new();
        syntax_symbols(&fields[0], &mut starts);
        syntax_symbols(&fields[1], &mut starts);
        let mut rules: Vec<(Value, Vec<Value>)> = Vec::new();
        for start in &starts {
            if (self.interrupt)() {
                return Err("Interrupted");
            }
            add_rules_for_sort(start, grammar, &mut rules, &mut Vec::new());
        }
        let Value::Map(definitions) = &mut fields[1] else {
            unreachable!()
        };
        for (sort, alternatives) in rules {
            let choice = super::concrete::data(
                "Production",
                "choice",
                vec![sort.clone(), Value::Set(alternatives.into())],
            );
            definitions.push((sort, choice));
        }
        Ok(value)
    }

    pub(super) fn grammar_call(
        &mut self,
        name: &str,
        args: &[TypedValue],
        keywords: &crate::VecMap<TypedValue>,
        span: Span,
    ) -> Option<Result<TypedValue, ExecutionError>> {
        let member = name.strip_prefix("ParseTree::").unwrap_or(name);
        if !matches!(member, "parse" | "parser" | "firstAmbiguity")
            || (name == member && !self.session.imports.contains("ParseTree"))
        {
            return None;
        }
        Some((|| {
            require!(self, "ParseTree", member, span);
            let first_ambiguity = member == "firstAmbiguity";
            let options = if first_ambiguity {
                if !keywords.is_empty() {
                    return Err(self.error(
                        span,
                        "UndeclaredKeywordParameter",
                        "firstAmbiguity does not declare keyword parameters.",
                    ));
                }
                if args.len() != 2 {
                    return Err(self.error(
                        span,
                        "CallFailed",
                        "firstAmbiguity requires a reified syntax type and input.",
                    ));
                }
                crate::grammar_values::ParseOptions {
                    allow_ambiguity: false,
                    max_amb_depth: i64::MAX,
                    ..Default::default()
                }
            } else {
                self.parse_options(keywords, span)?
            };
            let Some(reified) = args.first() else {
                return Err(self.error(
                    span,
                    "CallFailed",
                    "Parsing requires a reified syntax type.",
                ));
            };
            let Value::Data {
                datatype,
                fields,
                arguments,
                ..
            } = &reified.value
            else {
                return Err(self.error(
                    span,
                    "CallFailed",
                    "Parsing requires a reified syntax type.",
                ));
            };
            if datatype != "type"
                || fields.len() != 2
                || !matches!(arguments.first(), Some(Type::Syntax(_)))
            {
                return Err(self.error(
                    span,
                    "CallFailed",
                    "Parsing requires a reified syntax type.",
                ));
            }
            if member == "parser" {
                require!(self, "runtime", "parser", span);
                if args.len() != 1 {
                    return Err(self.error(
                        span,
                        "CallFailed",
                        "parser requires one type argument.",
                    ));
                }
                self.prepared_grammar(&fields[0], &fields[1], span)?;
                return Ok(TypedValue::plain(Value::Parser(Arc::new(ParserValue {
                    reified: reified.value.clone(),
                    options,
                }))));
            }
            if args.len() == 3 && matches!(args[1].value, Value::Location(_)) {
                return Err(self.error(
                    span,
                    "CallFailed",
                    "parse accepts a resource location without a separate origin.",
                ));
            }
            self.parse_reified(&reified.value, &args[1..], options, first_ambiguity, span)
        })())
    }

    /// Read the keyword parameters shared by `ParseTree::parse` and `ParseTree::parser`.
    fn parse_options(
        &self,
        keywords: &crate::VecMap<TypedValue>,
        span: Span,
    ) -> Result<crate::grammar_values::ParseOptions, ExecutionError> {
        let mut options = crate::grammar_values::ParseOptions::default();
        let mut allow_recovery = false;
        let mut recovery = RecoveryOptions {
            max_attempts: 30,
            max_tokens: 3,
        };
        let int = |number: &crate::integer::Integer| {
            number.to_i32().ok_or_else(|| {
                self.runtime_error(
                    span,
                    "Java",
                    "BigInteger out of int range",
                    vec![
                        Value::String("ArithmeticException".into()),
                        Value::String("BigInteger out of int range".into()),
                    ],
                )
            })
        };
        for (name, argument) in keywords {
            let expected = match name.as_str() {
                "allowAmbiguity" | "hasSideEffects" | "allowRecovery" => Type::Bool,
                "maxAmbDepth" | "maxRecoveryAttempts" | "maxRecoveryTokens" => Type::Int,
                "filters" => {
                    let tree = Type::Named("Tree".into());
                    Type::Set(Shared::from(Type::Function(
                        Shared::from(tree.clone()),
                        vec![tree].into(),
                    )))
                }
                // AbstractFunction.bindKeywordArgs uses only declared keywords.
                _ => continue,
            };
            if !argument.ty.is_subtype_of(&expected) || !argument.value.matches(&expected) {
                return Err(self.error(
                    span,
                    "UnexpectedType",
                    format!(
                        "Expected {}, but got {}.",
                        expected.name(),
                        argument.ty.name()
                    ),
                ));
            }
            match (name.as_str(), &argument.value) {
                ("allowAmbiguity", Value::Boolean(allow)) => options.allow_ambiguity = *allow,
                ("maxAmbDepth", Value::Integer(depth)) => {
                    options.max_amb_depth = match int(depth)? {
                        -1 => i64::MAX,
                        depth => i64::from(depth),
                    };
                }
                ("allowRecovery", Value::Boolean(allow)) => allow_recovery = *allow,
                ("maxRecoveryAttempts", Value::Integer(attempts)) => {
                    recovery.max_attempts = int(attempts)?;
                }
                ("maxRecoveryTokens", Value::Integer(tokens)) => {
                    recovery.max_tokens = int(tokens)?;
                }
                ("hasSideEffects", Value::Boolean(_)) => {}
                ("filters", Value::Set(filters)) if filters.is_empty() => {}
                ("filters", Value::Set(_)) => {
                    return Err(self.error(
                        span,
                        "UnsupportedOperation",
                        "Parse filters are not supported.",
                    ));
                }
                _ => unreachable!("The keyword value has its declared type."),
            }
        }
        options.recovery = allow_recovery.then_some(recovery);
        Ok(options)
    }

    pub(super) fn grammar_error(&self, message: String, span: Span) -> ExecutionError {
        let kind = if (self.interrupt)() {
            "Interrupted"
        } else if message == crate::grammar_values::MISSING_REGULAR_ENTRY {
            "UndeclaredNonTerminal"
        } else {
            "UnsupportedGrammar"
        };
        self.error(span, kind, message)
    }

    /// With `first_ambiguity`, an ambiguity returns its cluster instead of the Ambiguity exception.
    fn parse_reified(
        &self,
        reified: &Value,
        args: &[TypedValue],
        options: crate::grammar_values::ParseOptions,
        first_ambiguity: bool,
        span: Span,
    ) -> Result<TypedValue, ExecutionError> {
        require!(self, "runtime", "parser", span);
        let Value::Data { fields, .. } = reified else {
            unreachable!()
        };
        let owned;
        let (text, origin) = match args {
            [TypedValue {
                value: Value::String(text),
                ..
            }] => (text.as_str(), "unknown:///".into()),
            [TypedValue {
                value: Value::String(text),
                ..
            }, TypedValue {
                value: Value::Location(origin),
                ..
            }] => (text.as_str(), origin.uri()),
            [TypedValue { value: Value::Location(input), .. }] => {
                owned = self.resource_text(input, span, true, None)?;
                (owned.as_str(), input.uri())
            }
            [TypedValue { value: Value::Location(input), .. }, TypedValue { value: Value::Location(origin), .. }] => {
                if input != origin {
                    return Err(self.error(span,"IllegalArgumentException","input and origin should be equal: <input> != <origin>"));
                }
                owned = self.resource_text(input, span, true, None)?;
                (owned.as_str(), origin.uri())
            }
            _ => {
                return Err(self.error(
                    span,
                    "CallFailed",
                    "Parsing requires input text or a resource location, and an optional source location.",
                ))
            }
        };
        let grammar = self.prepared_grammar(&fields[0], &fields[1], span)?;
        let value = match grammar.parse(&origin, text, options, self.interrupt) {
            Ok(value) => value,
            Err(failure) if first_ambiguity && failure.ambiguity.is_some() => {
                failure.ambiguity.unwrap().tree
            }
            Err(failure) => return Err(self.parse_exception(failure)),
        };
        Ok(if first_ambiguity {
            TypedValue {
                value,
                ty: Type::Named("Tree".into()),
            }
        } else {
            TypedValue::plain(value)
        })
    }

    /// Convert a parse failure to the reference ParseError or Ambiguity exception.
    /// RascalFunctionValueFactory.ParseFunction defines both conversions.
    pub(super) fn parse_exception(
        &self,
        failure: crate::grammar_values::ParseFailure,
    ) -> ExecutionError {
        let diagnostic = *failure.diagnostic;
        if let Some(ambiguity) = failure.ambiguity {
            // Ambiguous.computeLocation uses |unknown:///| when the alternatives have no location.
            let location = match ambiguity.location {
                Some(location) => location,
                None => match crate::location::SourceLocationValue::parse("unknown:///") {
                    Ok(location) => Value::Location(location.into()),
                    Err(_) => return ExecutionError::Diagnostic(Box::new(diagnostic)),
                },
            };
            return ExecutionError::Thrown(Box::new(ThrownValue {
                dispatch_mismatch: false,
                value: Value::Data {
                    datatype: "RuntimeException".into(),
                    constructor: "Ambiguity".into(),
                    arguments: Default::default(),
                    fields: vec![
                        location,
                        Value::String(ambiguity.nonterminal),
                        Value::String(ambiguity.sentence),
                    ]
                    .into(),
                    keywords: BTreeMap::new().into(),
                    declaration: None,
                },
                diagnostic,
            }));
        }
        if diagnostic.kind == "ParseError" {
            let position = &diagnostic.location;
            let number = |n: usize| Value::Integer(n.into());
            if let Ok(location) = crate::location::SourceLocationValue::parse(&position.source)
                .and_then(|location| {
                    location.call(&[
                        number(position.offset),
                        number(position.length),
                        Value::Tuple(
                            vec![number(position.begin.line), number(position.begin.column)].into(),
                        ),
                        Value::Tuple(
                            vec![number(position.end.line), number(position.end.column)].into(),
                        ),
                    ])
                })
            {
                return ExecutionError::Thrown(Box::new(ThrownValue {
                    dispatch_mismatch: false,
                    value: Value::Data {
                        datatype: "RuntimeException".into(),
                        constructor: "ParseError".into(),
                        arguments: Default::default(),
                        fields: vec![Value::Location(location.into())].into(),
                        keywords: BTreeMap::new().into(),
                        declaration: None,
                    },
                    diagnostic,
                }));
            }
        }
        ExecutionError::Diagnostic(Box::new(diagnostic))
    }

    pub(super) fn invoke_parser(
        &self,
        parser: &ParserValue,
        args: Vec<TypedValue>,
        span: Span,
    ) -> Result<TypedValue, ExecutionError> {
        if args.len() != 2 {
            return Err(self.error(
                span,
                "CallFailed",
                "A parser requires text and a source location.",
            ));
        }
        self.parse_reified(&parser.reified, &args, parser.options, false, span)
    }
}

/// The constructors of syntax symbols. A Rascal type symbol such as adt(...) or list(...) is not one.
const SYNTAX_SYMBOLS: &[&str] = &[
    "sort",
    "lex",
    "keywords",
    "layouts",
    "parameterized-sort",
    "parameterized-lex",
    "lit",
    "cilit",
    "char-class",
    "empty",
    "opt",
    "iter",
    "iter-star",
    "iter-seps",
    "iter-star-seps",
    "alt",
    "seq",
    "start",
    "conditional",
];

/// The symbols of the nonterminal types in a reified type value: the outermost syntax symbols.
fn syntax_symbols(value: &Value, out: &mut Vec<Value>) {
    match value {
        Value::Data {
            datatype,
            constructor,
            ..
        } if datatype == "Symbol" && SYNTAX_SYMBOLS.contains(&constructor.as_str()) => {
            if !out.iter().any(|known| known.equal(value).unwrap_or(false)) {
                out.push(value.clone());
            }
        }
        Value::Data { fields, .. } => fields.iter().for_each(|f| syntax_symbols(f, out)),
        Value::List(xs) | Value::Set(xs) | Value::Tuple(xs) => {
            xs.iter().for_each(|x| syntax_symbols(x, out))
        }
        Value::Map(entries) => entries.iter().for_each(|(k, v)| {
            syntax_symbols(k, out);
            syntax_symbols(v, out);
        }),
        _ => {}
    }
}

/// NonTerminalType.addRulesForSort. Only default productions (`prod`) add the sorts of their symbols.
fn add_rules_for_sort(
    sort: &Value,
    grammar: &[(Value, Value)],
    rules: &mut Vec<(Value, Vec<Value>)>,
    done: &mut Vec<Value>,
) {
    if done.iter().any(|d| d.equal(sort).unwrap_or(false)) {
        return;
    }
    let Some((_, choice)) = grammar
        .iter()
        .find(|(key, _)| key.equal(sort).unwrap_or(false))
    else {
        return;
    };
    let Some([_, Value::Set(alternatives)]) =
        super::concrete::parts(choice, "Production", "choice")
    else {
        return;
    };
    for rule in alternatives.iter() {
        let index = match rules
            .iter()
            .position(|(key, _)| key.equal(sort).unwrap_or(false))
        {
            Some(index) => index,
            None => {
                rules.push((sort.clone(), Vec::new()));
                rules.len() - 1
            }
        };
        if !rules[index]
            .1
            .iter()
            .any(|r| r.equal(rule).unwrap_or(false))
        {
            rules[index].1.push(rule.clone());
        }
        if !done.iter().any(|d| d.equal(sort).unwrap_or(false)) {
            done.push(sort.clone());
        }
        if let Some([_, Value::List(symbols), _]) =
            super::concrete::parts(rule, "Production", "prod")
        {
            for symbol in symbols.iter() {
                add_rules_for_symbol(symbol, grammar, rules, done);
            }
        }
    }
}

/// NonTerminalType.addRulesForSymbol. A composite symbol is visited bottom-up.
fn add_rules_for_symbol(
    symbol: &Value,
    grammar: &[(Value, Value)],
    rules: &mut Vec<(Value, Vec<Value>)>,
    done: &mut Vec<Value>,
) {
    let Value::Data {
        datatype,
        constructor,
        fields,
        ..
    } = symbol
    else {
        return;
    };
    // SymbolAdapter.isSort removes labels; isLex and isKeyword do not. A labeled sort, such as
    // `GlPri p`, then has no rules under its labeled symbol, as on the JVM.
    let mut unlabeled = symbol;
    while let Some([_, inner]) = super::concrete::parts(unlabeled, "Symbol", "label") {
        unlabeled = inner;
    }
    let is_sort = super::concrete::parts(unlabeled, "Symbol", "sort").is_some();
    if datatype == "Symbol" && (is_sort || matches!(constructor.as_str(), "lex" | "keywords")) {
        add_rules_for_sort(symbol, grammar, rules, done);
    } else {
        for field in fields.iter() {
            visit_symbols(field, grammar, rules, done);
        }
        add_rules_for_sort(symbol, grammar, rules, done);
    }
}

/// The BottomUpVisitor in addRulesForSymbol: children first, then each Symbol constructor.
fn visit_symbols(
    value: &Value,
    grammar: &[(Value, Value)],
    rules: &mut Vec<(Value, Vec<Value>)>,
    done: &mut Vec<Value>,
) {
    match value {
        Value::Data {
            datatype, fields, ..
        } => {
            for field in fields.iter() {
                visit_symbols(field, grammar, rules, done);
            }
            if datatype == "Symbol" {
                add_rules_for_sort(value, grammar, rules, done);
            }
        }
        Value::List(xs) | Value::Set(xs) | Value::Tuple(xs) => xs
            .iter()
            .for_each(|x| visit_symbols(x, grammar, rules, done)),
        _ => {}
    }
}

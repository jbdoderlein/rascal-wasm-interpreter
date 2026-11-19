# Grammar modules and restrictions

Date: 2026-11-06.
Status: a restricted grammar-module syntax is implemented in Rust and Wasm.
This increment does not execute general Rascal modules or REPL commands.

## Run the example

Run this command from the repository root:

```sh
cargo run --locked --example grammar -- examples/Example/Expressions.rsc Expr '1 + 2 * 3'
```

The example prepares [Expressions.rsc](../examples/Example/Expressions.rsc) and parses the supplied expression.
It reports the root production label, ambiguity, and cycles.
The expected root label is `add`, with a `multiply` subtree.
Both the Rust implementation and the pinned JVM parse this same file successfully.

The grammar file contains:

```rascal
module Example::Expressions

layout WS = [\ \t\n\r]*;
lexical Number = [0-9]+ !>> [0-9];
syntax Expr
    = number: Number
    | group: "(" Expr ")"
    > left multiply: Expr "*" Expr
    > left add: Expr "+" Expr
    ;
```

## Use the Rust API

`prepare_grammar_module(source_name, source_text)` prepares the selected source subset.
`GrammarModule::parse(nonterminal, input_name, input_text)` parses text with a declared nonterminal.
Both operations use the same generalized engine.
`prepare_grammar_module_with_interrupt` and `GrammarModule::parse_with_interrupt` accept a host interrupt predicate.
They report `GrammarModuleError::Parse` with `ParseErrorKind::Interrupted` and the current source location.
Preparation checks interruption during source parsing and lowering, and before and after grammar validation.
A prepared grammar remains available after an interrupted parse.
Fixed grammar construction, source indexing, ambiguity inspection, and builder validation still contain operations without internal checkpoints.
There is no separate handwritten source recognizer or remote parser.

The source module declares its own nonterminals.
References resolve after the declaration names become available, so recursive and forward references work.
Repeated declarations of the same kind contribute alternatives to the same nonterminal.
An incompatible declaration kind produces a definition error.

The result remains an internal forest.
It preserves alternatives rather than implementing Rascal's default ambiguity exception.
Typed `Tree` values and `parse(#Nonterminal, text)` inside Rascal programs remain future work.
The [grammar REPL requirements](GRAMMAR_REPL.md) define the next increment: declarations directly in the REPL, followed by parsing.
A module file is not a prerequisite. Internal value storage remains design work.

## Supported source subset

| Source feature | Current behavior |
| --- | --- |
| Module header | Simple or qualified module names |
| Declarations | `syntax`, `lexical`, `layout`, and `start syntax` |
| Alternatives | Sequences, `|`, empty alternatives, and production labels |
| Priorities | Flat `>` levels with transitive priority preparation |
| Associativity | Individual `left`, `right`, and `non-assoc` productions |
| Symbols | Nonterminal references, string literals, and simple character classes |
| Repetition | `?`, `*`, and `+`, lowered to private helper productions |
| Layout | One layout declaration, inserted between context-free symbols and repeated elements |
| Lexical conditions | Character-class `!>>` and `>>`, plus exact string exclusion with `\` |
| Escapes | Selected Rascal string and class escapes, including scalar Unicode escapes |
| Source spacing | Whitespace and line comments |

Lexical productions do not receive implicit layout.
Repetition does not consume layout after its final element.
Explicit layout occurrences do not receive duplicate implicit layout around them.
`start syntax` registers a start declaration. The API still selects a named nonterminal, rather than a `start[T]` type value.

## Low-level restriction API

The runtime builder also supports features that source parsing does not yet accept:

- `condition` adds character-class follow or precede requirements and prohibitions.
- `condition` also supports exact matched-text exclusion.
- `disallow_child` forbids one immediate child production at a specific parent position.
- `priority` declares a relation between productions of the same nonterminal.
- `associativity` declares a flat group, including mixed operators.

Preparation validates references, positions, character ranges, and relation heads.
It closes priority and associativity relations before producing position-specific exclusions.
Priority propagation through an associativity group follows the selected reference cases.

Calls and result stores include their forbidden-production context.
A restricted occurrence therefore cannot receive forbidden alternatives from an unrestricted result for the same symbol and span.
Lexical conditions inspect the relevant input positions or matched text.
Their effect remains local to the symbol occurrence.

The new regression tests cover late results, shared spans, nullable cycles, operator grouping, keyword exclusion, and EOF/BOF boundaries.
Reference sources include [Priorities.rsc](../rascal/src/org/rascalmpl/library/lang/rascal/grammar/definition/Priorities.rsc) and the [stack filters](../rascal/src/org/rascalmpl/parser/gtd/stack/filter).

## Explicit limits

Source parsing does not yet support:

- Imports, extensions, escaped identifiers, or grammar parameters.
- Field labels on symbols, `bracket` metadata, or concrete fragments.
- Parenthesized associativity groups and modular priority references.
- Source `!label` exclusions, although the runtime supports the corresponding immediate nesting restriction.
- Separated lists, character-class algebra, literal lookaround, or precede syntax.
- Multiple layout declarations, block comments, or annotation tags.
- Priority analysis on repeated recursive symbols.

Unsupported forms produce errors. They do not select another parser or omit a restriction.
The subset reserves its modifier words as identifiers.

Contradictory priority cycles and simultaneous left/right relations produce preparation errors.
The reference can warn about some contradictory declarations instead.
The initial subset deliberately rejects these declarations rather than approximate their behavior.

Helper productions are internal. The forest is not yet a normalized UPTR value.
The interpreter and closure memory strategy remain outside this increment.

## Verification

Run native tests, then build and execute the Wasm example:

```sh
cargo test --locked --all-targets
cargo test --locked --release --all-targets
cargo clippy --locked --all-targets -- -D warnings
cargo fmt --check
cargo build --locked --release --target wasm32-unknown-unknown --example parser_probe
node scripts/parser-wasm-smoke.cjs
```

The grammar-only increment initially passed 53 native tests and 25 Wasm example checks.
See [the REPL increment](REPL.md) for the current native, JVM, Wasm, and browser results.
Clippy and Rust formatting checks remain part of validation.

The Node probes prepare grammar source at runtime, including a terminal supplied by the host.
They also inspect restricted result sharing directly.
Node execution does not establish browser REPL or worker behavior.

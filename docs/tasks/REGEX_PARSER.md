# Regex literal parser task

Status: parser implementation reviewed and integrated by the coordinator.

## Changed files

- `src/command.rs`: regex grammar, pattern conversion, expression restriction, and parser tests.
- `docs/tasks/REGEX_PARSER.md`: this report.

No reference source, dependency, or other source file was changed by this task.
Other contributors changed runtime files during this task.

## Interface

`PatternKind::Regex(String)` contains the complete raw `/.../modifiers` literal.
The string excludes trailing layout. It preserves escapes, interpolation names, capture names, and modifier order.
The pattern span follows the existing pattern convention and includes trailing layout.
No `ExprKind` variant was added.
The shared grammar accepts a regex in expression position. `Reader::expr` then returns `SyntaxError` at the literal span.

The grammar uses the existing generalized engine for command and module parsing.
Regex sequences and modifier sequences use left recursion.
`Reader::pattern` copies the literal source slice directly. It does not recursively read literal sequences.

## Reference rules

The pinned [Rascal grammar](../../rascal/src/org/rascalmpl/library/lang/rascal/syntax/Rascal.rsc) defines the lexical forms.
Relevant productions are `Name`, `Backslash`, `NamedBackslash`, `RegExp`, `NamedRegExp`, `RegExpLiteral`, and `RegExpModifier`.
The `standalone-regex` case in the [reference cases](../../experiments/regex/cases.json) records the restriction on standalone regex expressions.

The implementation accepts these forms:

- Raw characters except slash, angle brackets, and backslash.
- Escaped slash, angle brackets, and backslash.
- Other regex escapes through the reference `Backslash` and `NamedBackslash` rules.
- `<Name>` interpolation with lexical names and no layout inside the name.
- `<Name:NamedRegExp*>` capture with inner `<Name>` interpolation.
- Outer modifiers `d`, `i`, `m`, and `s`, including repetitions.

Nested capture definitions are invalid. Escaped names permit keywords and hyphens, as the reference specifies.
The reference distinction between `Backslash` and `NamedBackslash` remains in the grammar.
Regex backend restrictions do not narrow lexical acceptance.

## Executed checks

- `rustfmt --edition 2021 src/command.rs`: completed.
- `cargo test --lib command::tests --no-default-features --no-run`: blocked by missing `Regex` arms in `src/session/functions.rs` and `src/session/matching.rs`.
- Parser-only harness: all 75 command parser tests passed. Four tests cover the new regex slice.

The harness compiled the unchanged parser modules directly with `rustc --test`.
It used `command`, `diagnostic`, `forest`, `grammar`, `grammar_module`, `parser`, `restrictions`, `source`, and `types`.
It used the public parser exports from `src/lib.rs` and existing `serde` and `serde_json` build artifacts.
The harness source entered through standard input. Its executable is `target/regex-parser-tests`.
The executed command was `target/regex-parser-tests command::tests`.
This check excluded session modules. It did not add substitute runtime match arms.

The tests check both App regex forms, constructor arguments, function formals, typed and untyped becomes patterns, match, catch, switch, and modules.
They also check lexical rejection, standalone expression diagnostics, Unicode offsets, incomplete input, integer division, and line/block comments.
Long cases include 4096 raw characters, 1024 interpolations, 1024 inner interpolation sequences, and 1024 modifiers.
An obsolete test that rejected regex patterns was removed. An incomplete regex test replaces its old partial-literal diagnostic expectation.

## Limits and remaining work

Regex compilation, matching, interpolation evaluation, capture bindings, and backend diagnostics belong to the coordinator.
Full Cargo verification requires the coordinator's runtime match arms.
This task does not establish regex runtime behavior, browser behavior, or complete App module support.
No Wasm or JVM test was executed for this parser task.

## Coordinator integration

The coordinator reviewed the grammar and executed the complete Cargo checks after runtime integration.
A reference check established that a leading double slash is a line comment in a command.
The coordinator added that condition and replaced the parser-only acceptance specimen for `//`.
The raw-empty-regex command now reports `IncompleteInput`, corresponding to the pinned parser rejection.
The integrated implementation report is [REGEX.md](../REGEX.md).

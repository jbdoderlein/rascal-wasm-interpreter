# Inline typed parsing

Date: 2026-11-23.
Reference: Rascal `92135ec11c531a9d92697ba4ea158f16a496d119`.

## Supported behavior

The runtime supports `[Type] expression` for selected syntax types:

```rascal
syntax Root = root: "a";
Root tree = [Root] "a";
```

This operator parses input. It is not a general type cast.
The target can be a sort, lexical type, layout type, or start sort. Syntax aliases also work.
The operand must have a static string or location type. A value-typed string is rejected.
The operand executes once before target type resolution.
The operator binds before binary operators, as in the pinned evaluator.

Ordinary functions use the grammar visible in their defining module.
Functions in a module with `@bootstrapParser` use the existing fixed Rascal grammar.
An explicit `parse` call still uses its supplied reified grammar.
Retained functions keep their defining grammar after module reload. Reset discards retained REPL bindings.
The implementation shares the existing concrete grammar selector, parser preparation, and resource reader.
No new host import, scope owner, cache, or library snapshot is introduced.

String input uses the expression source URI. Tree positions start at input offset zero.
Location input uses the existing resource reader, including region slicing.
The resulting tree positions are relative to the sliced text, with the resource URI as origin.
Parse failures produce catchable ParseError values with input-relative locations.
Missing resources produce catchable IO values. Interruption preserves completed effects and permits retry.

## Reference evidence

`semantics/dynamic/Expression.java`, class AsType, defines operand order, static input checks, and grammar selection.
`values/RascalFunctionValueFactory.java` defines URI handling and parser exception conversion.
The reference runner checks the pinned revision and the evaluator class location.
It uses temporary file resources in place of the fixture project root. It does not change upstream sources.

Nineteen recorded JVM observations match native Rust and production Wasm.
The cases cover strings, resources and regions, lexical and start types, aliases, source positions,
operand order, precedence, static type rejection, parse errors, and bootstrap grammar selection.
Native error checks also compare available reference error lengths and source names.
The direct REPL type error checks its source URI and offset.

## Executed checks

```sh
python3 experiments/inline-parsing/reference.py
cargo check --locked
cargo test --locked --release --test inline_parsing --test bootstrap_concrete --test resources --test concrete_syntax
cargo build --locked --release --example checker_probe
cargo build --locked --release --target wasm32-unknown-unknown --lib
node --check experiments/inline-parsing/wasm.cjs
node experiments/inline-parsing/wasm.cjs
cargo fmt --all -- --check
git diff --check
```

Fifteen focused native tests pass. Twenty-nine selected Wasm checks pass.
Additional checks cover cold preparation interruption, recovery, retained functions, reload, Reset, and ambiguous input.
The standalone Wasm runner uses the existing file-backed resource test host.
No full suite, browser, application gallery, deployment, or checker execution ran.

## Limits

Updated 2026-11-27: ambiguous input now returns a forest with `amb` clusters and an unlimited cluster depth.
This follows the pinned `Expression.AsType`. See [the ambiguity record](../ambiguity/README.md).
Complete source ambiguity diagnostics are also outside these checks.
For example, the JVM parser rejects some bare inline statements and parenthesized operands as ambiguous.
The fixture uses assignment contexts and location variables for these cases.
Selected unambiguous parsing support does not establish complete AsType parity.
Other syntax symbol roots remain explicitly unsupported.

## Checker preparation

The unchanged original workspace was submitted to checker_probe in prepare mode.
The process had 90 million interruption polls, a 30-second timeout, and a 2 GiB address limit.
It completed after 63,382,853 polls in about 14.2 seconds.
No static source module was missing.

The next diagnostic is UnsupportedSyntax in CheckerCommon.rsc, line 356, column 44:

```rascal
imports = ms.paths[moduleId,importPath()];
```

This is a multiple-index relation lookup. It is the next preparation gate.
See checker-preparation.json for the exact command, diagnostic, and bounds.
Preparation does not execute checker initializers. Earlier native service blockers remain unresolved.

# Checker milestone: official Rascal Module trees

Selected by the user on 2026-11-22. Completed for the fixed corpus on 2026-11-23.
The purpose is to supply the public syntax-tree input that the existing Rascal checker requires.

## Completion result

All 14 pinned corpus observations match: nine complete public trees and five rejected inputs.
Native Rust compares complete typed values through canonical records.
Wasm, Chromium, and Firefox traverse the returned values through ordinary typed Rascal functions.
The comparisons retain datatypes, constructors, attributes, fields, ordered children, layout, and source locations.
Unordered collections are normalized for comparison. Yield assertions preserve every input character.
Interruption during official-input processing preserves a REPL binding. A user grammar works after recovery.

The checkpoint passes 78 focused native tests, 26 new reduced JVM cases, 56 selected Wasm observations,
and 30 observations in each of Chromium and Firefox.
The existing official JVM corpus was reused because its inputs, grammar hash, and reference revision did not change.
No full suite, application gallery, deployment, checker service, or editor integration ran for this increment.
See [the completion report](../experiments/official-module-trees/module-completion.md) for commands, bounds, and remaining blockers.
The dated sections below retain the implementation history.

## Observable result

Load the pinned official grammar and parse a small Rascal module locally in native Rust and Wasm.
Make the result available to ordinary Rascal code as the official Module syntax type.
Compare that tree with the pinned JVM tree for the same source and source URI.

The first input is:

```rascal
module Tiny
int answer() = 42;
```

The grammar source is `stdlib/lang/rascal/syntax/Rascal.rsc` from Rascal revision
`92135ec11c531a9d92697ba4ea158f16a496d119`.
The checker accepts `lang::rascal::\syntax::Rascal::Module`, as shown in Checker.rsc's `dummy_compile1` and driver signatures.
The JVM reference must establish the exact parse entry and start-wrapper behavior before comparison fixtures are fixed.

## Initial measured gates

The initial 2026-11-22 refresh established these limits. The implementation increment below supersedes selected blockers:

| Gate | Current observation | Required progress |
| --- | --- | --- |
| Checker source loading | The original Checker stops at `@bootstrapParser`, line 27. | Establish its reference semantics and implement the equivalent supported path. |
| Full grammar input | The grammar-only API rejects the annotated module header by contract. | Use the source-loading and grammar pipeline that retains the official source and its metadata. |
| Grammar rules | A rules-only diagnostic specimen stops at escaped production labels. The reduced `\real` label fails too. | Support escaped labels and investigate each subsequent reader diagnostic. |
| Public tree | No interpreter-visible official Module tree was produced. | Construct the public tree through the existing grammar and ParseTree value path. |
| Checker execution | Checker and Summary do not initialize successfully. | Keep this result separate from the Module-tree milestone. |

The grammar-only control can recognize `module Tiny` with a small ordinary-label grammar.
Recognition by that control does not establish official grammar or public-tree compatibility.
Removing a tag or replacing the module header in a diagnostic specimen does not complete a production gate.

## First implementation increment, 2026-11-22

The reduced grammar comparisons now cover escaped production labels, complemented follow conditions, and grouped alternatives.
The source loader accepts `@bootstrapParser` and retains its effective flag with the defining module scope.
Extensions inherit that flag. Imports do not. Retained closures keep their original flag after reload.
Ordinary `ParseTree.parse` in a marked module still uses its user grammar, as the JVM does.
The fixed Rascal parser path for concrete expressions and patterns remains explicitly unsupported.
This limit must be removed before bootstrap concrete-pattern compatibility is claimed.

The JVM baseline now contains 14 official grammar observations.
It records complete public trees or parse exceptions for both `Module` and `start[Module]` entries.
The records include layout, production attributes, source locations, Unicode, and rejected input.
The direct Module cases omit final newlines. The start cases retain surrounding layout.
Native and Wasm equality against these official trees is not yet established.

The original annotated grammar is also submitted through public workspace preparation.
The first increment reached the nested associativity group in `Sym`, line 131, column 6.
It is recorded in `module-source-preparation.json` with the original source URI and hash.
This is the production source gate. The rules-only controls are diagnostic reductions.
See [the experiment records](../experiments/official-module-trees/README.md).

## Nested group increment, 2026-11-22

Nested associativity groups now follow the pinned normalization rules.
The outer group controls every member. Nested priority under the group is flattened.
Leaf attributes remain metadata; they do not add parser filters independently of the group wrapper.
The reader traverses groups iteratively through the existing parser engine.

Values declared as `Tree` now expose grammar constructor names and labeled fields.
UPTR fields remain accessible. A source ADT named `Tree` retains its own constructor behavior.
The 27 shared reduced JVM cases match native execution.
Focused native checks cover the reader, reification, generic trees, fields, and existing concrete syntax.
See [the implementation report](../experiments/official-module-trees/groups-implementation.md).

The unchanged official grammar now reaches line 188, column 4, at `/*prefer()*/`.
Block comments remain unsupported by the grammar reader's own layout rules.
The production preparation record retains the original source URI and hash.
The official public-tree milestone remains incomplete.

One rejected non-associative chain has a known diagnostic difference.
The native parser reports offset 3, length 1. The JVM reports offset 5, length 0.
The input URI agrees. This case is recorded separately from passing conformance cases.

## Grammar block comments, 2026-11-22

The grammar reader now accepts block comments in layout.
Comments close at the first `*/`; nested openers are ordinary comment text.
Comment delimiters inside string literals remain literal text.
The reference complement rule excludes NUL from comment bodies.
The selected checks pass: 22 native tests and 14 reduced JVM cases.
An interrupted comment parse preserves the previous session grammar.

The unchanged official grammar now reaches line 211, column 43, offset 7643:
`Type type !>> "[" !selector`.
The reader does not yet accept that production-label exclusion after the lookahead.
See [the comment report](../experiments/official-module-trees/comments-report.md).
The official Module-tree milestone remains incomplete.

## Postfix conditions, 2026-11-22

The reader now accepts exclusions after field labels and supported lookahead operands.
Reification retains the distinction between an exclusion inside a field label and one outside it.
The condition normalization follows `Symbols.rsc`: restrictions on a lookahead operand are lifted to the subject.
The focused checks pass: 29 native tests and 26 shared JVM cases.

A separate five-case JVM control records a parser-generator failure for the exclusion-before-label form.
Its reified value matches the reference, but successful JVM execution is not established for that form.
See [the postfix report](../experiments/official-module-trees/postfix-report.md).

The unchanged official grammar now reaches line 214, column 46, offset 7823, within
`{Mapping[Expression] ","}*`.
The reader does not yet support parameterized symbols and their definitions.
No official public Module tree was produced. The milestone remains incomplete.

## Parameterized grammar definitions, 2026-11-22

Syntax and lexical templates now retain their formal definitions in public grammar values.
Parser construction substitutes actual symbols and expands nested uses through the shared compiler.
Expansion has size and depth limits. It supports interruption and session recovery.
Retained reified definitions remain valid after a module reload.

The focused checks pass: 53 native tests, 26 reduced JVM cases, and 33 selected Wasm checks.
These counts do not replace the earlier broad checkpoint.
Direct `#Box[Number]` remains rejected, as in the pinned interpreter.
An explicit reified use with the wrong arity reports `UnsupportedGrammar` here;
the JVM reports `UndeclaredNonTerminal`. This diagnostic difference remains open.
See [the implementation report](../experiments/official-module-trees/parameters-implementation.md).

The unchanged official grammar reaches line 382, column 7, offset 14787.
The next blocker is the valid production label `left:` in `syntax Assoc`.
The grammar reader currently reserves `left` and `right` in label names.
No official public Module tree was produced. The milestone remains incomplete.

## Associativity words as labels, 2026-11-22

The grammar reader now accepts unescaped `left` and `right` production labels.
It continues to recognize these words as modifiers where the grammar requires a modifier.
Escaped labels, field labels, prefix names, and recursive associativity retain their reference meaning.
The focused checks pass: 22 native tests and 16 reduced JVM cases.
The cases compare public productions, attributes, selected tree fields, and one rejected-input source range.
No Wasm or browser checks ran for this small grammar-reader change.
See [the label report](../experiments/official-module-trees/modifier-labels-implementation.md).

The unchanged official source reaches line 430, column 55, offset 16067.
The next blocker is the prefix precede condition in `syntax KeywordFormals`.
No official public Module tree was produced. The milestone remains incomplete.

## Prefix class precede conditions, 2026-11-23

The reader accepts positive and negative prefix class conditions, including complemented operands.
It retains field scope around repeated and grouped subjects.
Nested prefix and follow conditions normalize to the reference public symbol values.
The focused checks pass: 21 native tests and 25 reduced JVM cases.
They include Unicode source ranges, start-of-input behavior, and six rejected-input ranges.
No full suite, Wasm check, or browser check ran for this increment.
Literal and general grammar-symbol precede operands remain unsupported.
See [the precede report](../experiments/official-module-trees/precede-implementation.md).

The unchanged official source reaches line 557, column 37, offset 20127.
The next blocker is the line-start marker `^` in `stdoutOutput`.
No official public Module tree was produced. The milestone remains incomplete.

## Line-start conditions, 2026-11-23

Unambiguous `^` conditions now use the existing reference-compatible source index.
The new enter condition supports LF, CR, CRLF, Unicode source ranges, and empty subjects.
The focused checks pass: 26 native tests, 22 new JVM cases, and 47 selected Wasm observations.
The Wasm batch also checks the retained class-precede cases.
No full suite or browser check ran for this increment.

Three forms with repetition, a field label, or `$` are ambiguous in the pinned JVM.
The runtime rejects them with `UnsupportedOperation`. Their diagnostic kinds do not match.
See [the line-start report](../experiments/official-module-trees/line-start-report.md) for the boundary and evidence.

The unchanged official source reaches line 569, column 9, offset 20500.
The next blocker is a string operand for `!<<` in `TagString`.
No official public Module tree was produced. The milestone remains incomplete.

## String precede conditions and source preparation, 2026-11-23

String operands for `<<` and `!<<` now compare the complete preceding Unicode string.
The checks cover empty operands, insufficient prefixes, escaped delimiters, repeated subjects, and public condition values.
The focused checks pass: 42 native tests, 26 new JVM cases, and 26 selected Wasm observations.
Seven rejected-input ranges agree with the pinned JVM.
No full suite or browser check ran for this increment.
See [the string-precede report](../experiments/official-module-trees/string-precede-report.md).

The unchanged official grammar now passes source preparation with no missing modules.
A regression test checks that result with a bounded poll budget.
This result does not establish initialization or parser construction.
The separate initialization probe stops at `RascalKeywords`, line 667.
That keyword declaration contains a `BasicType` reference. Keyword handling currently requires literal alternatives.
No official public Module tree was produced. The milestone remains incomplete.

## Nonliteral keyword alternatives and initialization, 2026-11-23

Public keyword definitions now retain nonliteral alternatives.
The shared compiler expands keyword aliases with cycle detection and interruption checks.
Literal filters exclude exact words. Class filters exclude only complete single-character matches.
Sort references, regular symbols, and multi-symbol alternatives follow the pinned generator's measured behavior.
See [the keyword report](../experiments/official-module-trees/keywords-report.md) for that boundary.

The focused checks pass: 49 native tests, 19 new JVM cases, and 20 selected Wasm observations.
Five rejected-input ranges agree with the JVM.
The unchanged official grammar now initializes and reifies `#Module` in native Rust and Wasm.
No full suite or browser check ran for this increment.

The separate parser probe calls `ParseTree.parse` on `module Empty` through a function in its importing module.
Parser construction stops with `Priority on repeated recursive symbols is not supported`.
No official public Module tree was produced. The milestone remains incomplete.

## Bounded comparison cases

Keep a small fixed corpus. Record every source byte and URI.

| Case | Required observation |
| --- | --- |
| Empty module | The official Module tree has the expected header, body, and syntax type. |
| Expression-bodied function | The `answer` example produces the expected declaration, signature, expression, and labels. |
| Data declaration and block body | A small ADT and a function containing `return` produce the expected public tree shapes. |
| Comments and layout | Leading, internal, and trailing layout retain the reference tree structure and source text. |
| Unicode string content | BMP and non-BMP characters have the reference offsets, lengths, and line/column ranges. |
| Invalid and incomplete source | Rejection identifies the reference error position and source URI. No replacement tree is supplied. |

This corpus tests ordinary Rascal source. Concrete fragments can follow in a separate checker increment.
The official grammar must retain its full production set when parsing the corpus.
Do not create a reduced grammar that accepts only these examples.

## Comparison contract

Compare the following observations:

- Public syntax type and the Module/start-wrapper relationship.
- UPTR constructor and production structure, including labels and attributes.
- Ordered children, syntax lists, separators, and layout nodes.
- Yielded source text.
- Root and selected child source locations.
- Unordered attributes and collections by Rascal equality.
- Invalid-input diagnostics and the documented ambiguity behavior.

Use reduced reference cases to establish an unresolved semantic detail before implementation.
Keep syntax preparation, recognition, forest construction, and public-tree conversion as separate probe phases.
The internal evaluator AST is not the public tree contract.

## Completion criteria

1. All corpus cases have pinned JVM records and source hashes.
2. The runtime loads the official grammar through the supported source pipeline without dropping productions or metadata.
3. Native Rust and Wasm produce matching public trees and error observations for the corpus.
4. An ordinary Rascal function can pattern-match and read fields from the resulting Module tree.
5. The browser parses the same source locally. No JVM or remote parser runs for browser execution.
6. Interruption during preparation or parsing leaves the session usable. Existing user grammars still pass their regression cases.
7. Reports identify remaining checker blockers. A tree match does not claim successful type checking.

Record actual preparation cost and memory use under explicit bounds.
A resource limit is a separate result. Do not convert it into unsupported syntax or a successful parse.

## Architecture status

Rust, the shared parser engine, session scopes, explicit module sources, and cooperative interruption remain confirmed.
This milestone does not select a second parser, checker service adapter, persistence protocol, or editor integration.
Explain any required architecture change and obtain confirmation before implementing it.

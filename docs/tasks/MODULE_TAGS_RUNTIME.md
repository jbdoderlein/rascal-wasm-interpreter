# Module tag integration

Date: 2026-11-09.
Scope: selected inert module tags, Boolean enumeration, and unchanged Salix Node source execution.
The implementation uses the confirmed parser, evaluator, typed values, scopes, and collector.

Changed runtime files:

- `src/command.rs`: scannerless module tags, nested and escaped braces, metadata validation, original source positions, and enumeration expressions at the pinned priority level.
- `src/session.rs`: evaluate enumeration values through Boolean search.
- `src/session/matching.rs`: share one generator search implementation between clauses and expressions.
- `betterrascal/src/js/rascal.js`: color tag text without interpreting documentation as source.
- `betterrascal/src/js/app.js`: ignore metadata tokens when selecting the displayed module name.

Changed checks include `tests/enumeration.rs`, `tests/salix_node.rs`, `tests/module_tags_reference.rs`, `experiments/module-tags/`, the common Wasm fixture and checker, both Wasm smoke entry points, and browser checks.
The existing parser tests now accept enumeration syntax and retain the corresponding incomplete-input check.
Obsolete assertions that rejected supported enumeration syntax were removed.
Documentation describes the supported subset and test adaptations.

The coordinating contributor reviewed both delegated reports and reran both JVM scripts.
The unchanged Salix Node source executes class merging, properties, events, HTML output, and bareHtml through normal workspace loading.
The tagged module fixture removes two unsupported header tags. The manifest records that adaptation.
No product source filter was added.

Checks: 391 native tests with all features, 54 common native/Wasm checks, 632 app Wasm checks, 1,351 terminal Wasm checks, and 124 Chromium checks passed.
Formatting and Clippy passed.
LanguageExercise remains 55 passed and 27 unsupported, with all 82 native and Wasm outcomes matching.
The JVM runs matched 47 tag commands, 29 enumeration commands, and 17 supplementary tag checks.

Public request and response interfaces are unchanged.
The internal AST adds ExprKind::Enumerate. The Clause API remains unchanged.
Function collection identity retains supported declaration tags in its syntax key.
No new memory owner, iterator architecture, browser callback host, or source resolver is added.

Remaining limits include expression tags, tag reflection, other tag names, tagged REPL and local declarations, tuple/node-child enumeration, and Boolean equivalence with enumeration.
Counter still needs further library and source support.

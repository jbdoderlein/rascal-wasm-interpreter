# Nonliteral keyword alternatives

Date: 2026-11-23.
Pinned reference revision: `92135ec11c531a9d92697ba4ea158f16a496d119`.

## Measured reference behavior

The pinned interpreter accepts nonliteral keyword alternatives and retains them in public definitions.
For example:

```rascal
syntax Basic = basic: "ztype";
keyword Core = "if" | Basic;
lexical Identifier = [a-z]+ \ Core;
```

`#Core.definitions` contains both `lit("if")` and `sort("Basic")` alternatives.
`parse(#Core,"ztype")` follows the Basic production.
`parse(#Identifier,"if")` rejects the excluded word.
`parse(#Identifier,"ztype")` succeeds in the pinned interpreter.
The keyword filter generator does not recursively interpret the Basic sort as a set of excluded words.

`Keywords.rsc` expands keyword aliases through single-symbol alternatives.
It tracks keyword names, so cyclic aliases terminate.
`ParserGenerator.rsc` emits deletion filters for literal, character-class, and case-insensitive literal operands.
Sort, lexical, and regular-symbol operands have no matching filter case.
Multi-symbol keyword alternatives do not enter the alias expansion.

The reduced cases establish these results:

- Nested keyword aliases retain their public keyword references and exclude their literal words.
- A cyclic alias with a literal excludes that literal and permits another word.
- A direct class alternative `[x]` excludes `x`, but permits `xx`.
- A multi-symbol alternative `"e" "lse"` does not exclude `else`.
- A regular alternative `[a-z]+` does not exclude `abc` through the keyword filter.
- A keyword alias of that class-containing definition also excludes `x`.

These are observations of the pinned generator. The implementation follows them.
Case-insensitive keyword filters remain explicitly unsupported in this runtime.
They are not silently ignored.

## Implementation

The source reader retains keyword productions without expanding them to strings.
The obsolete literal-only expansion and its unused declaration node were removed.
Keyword-name validation remains in grammar reification.
The shared compiler expands aliases when it encounters a keyword exclusion.
Expansion tracks visited names, checks interruption, and uses the existing definition and node budgets.
The new `Condition::ExcludeClass` tests a complete single-character match.
Literal filters use the existing exact-text exclusion condition.
Public definitions remain unchanged by private filter expansion.
Saved parser values retain their original keyword definitions after a new REPL declaration adds alternatives.

No parser backend, host interface, source snapshot, or reference pin changed.
No new architecture decision was required.
The existing low-level `ExcludeKeywords` condition remains the source marker and retains its builder semantics.
The compiler emits ordinary text and class conditions for actual parser execution.

Reference sources:

- `stdlib/lang/rascal/grammar/definition/Keywords.rsc:21-43`: alias worklist, visited names, and single-symbol alternatives.
- `stdlib/lang/rascal/grammar/ParserGenerator.rsc:530-539`: keyword expansion and generated deletion filters.
- `stdlib/lang/rascal/grammar/definition/Productions.rsc:54-55`: public keyword production conversion.
- `references/rascal/src/org/rascalmpl/semantics/dynamic/SyntaxDefinition.java:158-169`: declaration registration.
- `stdlib/lang/rascal/syntax/Rascal.rsc:667-742,820-840`: official keyword and BasicType declarations.

## Executed checks

All 19 reduced JVM cases passed.
Public definitions and unordered sets are compared through Rascal equality.
Five rejected-input URI/range values agree in native Rust and Wasm.

```sh
python3 experiments/official-module-trees/keywords-reference.py
cargo test --locked --release --test checker_grammar_keywords \
  --test dsl_layouts --test grammar_module --test runtime_grammar --test restrictions
cargo test --locked --release --test checker_grammar_keywords retained_keyword_parser_keeps_its_definitions_after_redeclaration
cargo test --locked --release --test dsl_layouts --test grammar_module --test runtime_grammar --test restrictions
cargo test --locked --release --lib grammar_values::tests::keyword_expansion_handles_cycles_and_interruption
cargo test --locked --release --test checker_grammar_keywords keyword_alternatives_match_pinned_jvm_cases
cargo build --locked --release --target wasm32-unknown-unknown --lib
node experiments/official-module-trees/keywords-wasm.cjs
python3 experiments/official-module-trees/module-initialization.py
python3 experiments/official-module-trees/module-parser.py
cargo fmt --all -- --check
git diff --check
```

The initial native batch stopped at a retention test with an incorrect redeclaration expectation.
REPL keyword declarations add alternatives. The corrected test checks the saved parser against the added word.
The failed test and remaining neighbors then passed.
In total, 48 distinct integration tests and one private interruption test passed.
The source alternatives test also passed after the conservative case-insensitive-filter rejection was added.
The selected Wasm check passed 20 observations, including initialization of the unchanged official grammar.
The smoke runner includes these cases for future broad checks.
No full suite, browser check, deployment, or source-pin update ran for this increment.

## Initialization and next parser blocker

The unchanged official grammar now initializes and evaluates `#Module == #Module` to true.
The native probe used 2,664,715 polls from a 10-million-poll budget and took about 610 ms.
The selected Wasm check establishes the same initialization and reification result.
See `module-initialization.json` and `keywords-wasm-results.json`.

The separate parser probe uses a module that imports ParseTree and the official grammar.
A function in that module calls `parse(#Module,"module Empty",...)` and requests the root production definition.
This keeps ParseTree name resolution inside the importing module's scope.
Parser construction stops with `UnsupportedGrammar`:

```text
Priority on repeated recursive symbols is not supported.
```

The diagnostic identifies the parse call in `workspace:///Probe.rsc`.
It does not identify one original grammar production.
The native probe used 3,725,336 polls and took about 823 ms.
Both probes use a 2 GiB address-space limit and a 10-million-poll budget.
See `module-parser.json` for the full diagnostic and unchanged source hash.
No official public Module tree was produced. The checker milestone remains incomplete.

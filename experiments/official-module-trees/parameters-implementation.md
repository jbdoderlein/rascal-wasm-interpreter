# Parameterized grammar implementation

Date: 2026-11-22.
Reference revision: `92135ec11c531a9d92697ba4ea158f16a496d119`.

## Result

The grammar reader accepts formal template heads and parameterized uses.
Examples include `syntax Box[&T] = box: &T item;` and `syntax Root = Box[Number];`.
Syntax and lexical templates retain their formal heads in public reified definitions.
Parser construction substitutes actual symbols, discovers nested uses, and retains one expansion per actual use.
Ordinary productions supply the initial uses, as in `Parameters.rsc:26-54`.
A requested start symbol alone does not supply an expansion seed.

Both runtime parsing and the native grammar-module helper use the existing reified-grammar compiler.
The separate direct source-to-engine lowerer was removed.
The native helper now includes the reference empty layout nodes in its forests.
The associativity test checks the rightmost recursive child without assuming the old child index.
The public helper API is unchanged. Its grammar must contain a closed nonterminal entry.
A template-only declaration remains valid in a Session.
No host ABI, parser backend, source snapshot, or reference pin changed.

## Related corrections

The REPL retains generic template definitions even though they do not register named syntax types.
Saved reified definitions continue to parse after the defining module is reloaded.
Ordinary Tree-bounded type parameters retain their existing type meaning.
Syntax-list subscripting uses `TreeAdapter.getListASTArgs` element selection.
For unseparated repetition, the pinned implementation uses a step of two, including lexical repetition.
Concrete-tree definedness still uses raw constructor arity, as in `NodeResult.isKeyDefined`.
This change does not establish all ordinary concrete-tree indexing behavior.

## Executed checks

The following focused native test targets passed. Some ran in separate batches after a failed check was corrected.
The count is 51 distinct integration tests and two private unit tests, for 53 native tests.

```sh
cargo test --locked --release \
  --test checker_grammar_parameters --test grammar_module \
  --test grammar_interruption --test runtime_grammar \
  --test checker_grammar_groups --test checker_grammar_postfix \
  --test checker_grammar_comments --test dsl_grammar \
  --test dsl_reification --test type_reification --test dsl_generics
cargo test --locked --release --lib grammar_values::tests::parameter_expansion_stops_during_specialization
cargo test --locked --release --lib reification::tests::tree_bounded_parameters_keep_general_type_parameter_semantics
```

The JVM runner passed 26 reduced cases. The coordinator reviewed the agent's fixtures and report.
Unordered definitions are compared through Rascal equality.

```sh
python3 experiments/official-module-trees/parameters-reference.py
cargo build --locked --release --target wasm32-unknown-unknown --lib
node experiments/official-module-trees/parameters-wasm.cjs
python3 experiments/official-module-trees/module-source.py
```

The selected production Wasm check passed 33 observations.
These cover the reference cases, bounded expansion, interruption, and session recovery.
See `parameters-wasm-results.json` for the measured run.
No full native suite, full Wasm suite, browser check, or deployment ran for this increment.
The earlier broad checkpoint remains historical evidence.

## Limits and next source gate

Direct `#Box` and `#Box[Number]` remain rejected, as in the pinned JVM.
An explicit reified use with the wrong arity returns `UnsupportedGrammar` here.
The JVM returns `UndeclaredNonTerminal`. This diagnostic difference is not a passing parity claim.
The separate lexical-template observation records the reference rejection when no ordinary use supplies an expansion seed.
Only syntax and lexical template declarations are accepted.
Duplicate formal names and incompatible formal lists are rejected explicitly.
Expansion uses the existing 4,096-definition and 256-depth limits, with a cumulative 100,000-node budget.
The private unit test confirms interruption inside specialization, separate from command parsing.

The unchanged official source reaches line 382, column 7, offset 14787:
`left: "left"` in `syntax Assoc`.
The current grammar reader reserves `left` and `right` in label names.
The source-preparation probe used 1,005,257 polls from a 10-million-poll budget and took about 259 ms.
See `module-source-preparation.json` for the source hash and diagnostic.
No official public Module tree was produced. The checker milestone remains incomplete.

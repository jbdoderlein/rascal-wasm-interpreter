# Postfix exclusions and field-label scope

Date: 2026-11-22.
Reference revision: `92135ec11c531a9d92697ba4ea158f16a496d119`.

The grammar reader now accepts a production-label exclusion after a field label or supported lookahead operand.
It retains the exact public symbol structure for each label placement.

For `Term!selector item !>> "x"`, the exclusion is inside the `item` label.
For `Term item!selector !>> "x"` and `Term item !>> "x" !selector`, the exclusion is outside that label.
The latter two forms have equal normalized conditions on their subject symbol.
A restriction on a lookahead operand is lifted to the subject by the reference symbol normalization.

Reference sources:

- `Rascal.rsc:101-142`: `Sym` alternatives and precedence.
- `Symbols.rsc:50`: field labels.
- `Symbols.rsc:91` and line 99: lookahead and production-label exclusion conversion.
- `Symbols.rsc:123-130`: conditional flattening and lifting from condition operands.

The source paths above are under `stdlib/lang/rascal/syntax/` and `stdlib/lang/rascal/grammar/definition/`.

## Implementation

Atoms have separate labeled and unlabeled grammar productions.
This prevents duplicate parses for a symbol with exclusions but no field label.
`Atom.before_field` retains conditions inside the label.
`Atom.conditions` retains conditions outside it.
The reifier preserves that nesting. The existing engine receives the combined restriction set.
Only the existing literal and character-class lookahead operands are covered.
This increment does not implement arbitrary grammar symbols as lookahead operands.

Changed production files are `src/grammar_module.rs` and `src/grammar_values.rs`.
The internal Atom record changed. No public API, host interface, or parser architecture changed.

## Focused checks

All 26 shared JVM cases pass and match native values or diagnostic kinds:

```sh
python3 experiments/official-module-trees/postfix-reference.py
```

The cases compare full reified productions through Rascal equality.
They cover label placement, unlabeled symbols, literal and class lookahead, duplicate exclusions,
field access, valid source ranges, and rejected input URIs and bounds.
The fixture resets the session between the isolated pre-label reification cases and the working execution cases.

All 29 selected native tests pass:

```sh
cargo test --locked --release --test checker_grammar_postfix --test grammar_module --test runtime_grammar --test checker_grammar_names --test checker_grammar_alternatives --test concrete_syntax
```

The existing names and alternatives tests reuse verified JVM fixtures.
No old JVM corpus, broad runtime suite, Wasm, or browser suite was rerun.
Rust formatting and diff checks pass.

## Separate JVM parser-generator failure

Five JVM-only cases pass their expected observations:

```sh
python3 experiments/official-module-trees/postfix-reference.py --generator
```

The final case compiles the pre-label form `Term!selector item !>> "x"`.
The pinned JVM accepts its declaration and reifies the nested conditional correctly.
Its parser generator then raises `ImplementationError` in `ParserGenerator.rsc::sym2newitem`, line 621.
It reports an unexpected `conditional(lex("Term"),{except("selector")})` symbol.
The local runner catches that specific error class to retain the observation.
It does not catch other Java errors as accepted outcomes.

Inputs and observations are in `postfix-generator-cases.json` and `postfix-generator-results.json`.
This expected failure is not a successful language-execution comparison.
The native reader control accepts and parses the form. JVM execution parity is unresolved for it.
No upstream source or pin was changed, and no upstream report was sent.

## Official source gate

`python3 experiments/official-module-trees/module-source.py` supplies the unchanged owned grammar.
It advances from line 211 to line 214, column 46, offset 7823, within:

```rascal
{Mapping[Expression] ","}*
```

Parameterized grammar symbols and definitions remain unsupported.
Preparation used 782,062 interruption polls from a 10-million-poll limit and about 234 ms.
The address-space limit was 2 GiB. The original URI and source hash remain in the production record.
No official public Module tree was produced. The milestone remains incomplete.

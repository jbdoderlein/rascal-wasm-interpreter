# Complemented classes in follow conditions

Date: 2026-11-22.
Reference revision: `92135ec11c531a9d92697ba4ea158f16a496d119`.

The reader now accepts a complemented character class after `!>>` and `>>`.
It lowers the operand to the existing `NotFollow` or `Follow` condition.
The grammar engine and runtime value types remain unchanged.
The previous escaped-name changes remain in place.

## Reference behavior

The complement contains code points from 1 through `0x10FFFF`, except the specified ranges.
NUL does not belong to a complemented class, including `![]`.
This corrects the existing complement helper, which started at zero.

For example, `"x" !>> ![a-c]` permits an `a`, `b`, or `c` after `x`.
It also permits end of input.
The corresponding `>>` condition requires a following character outside `[a-c]`.
It fails at end of input.
Neither condition consumes the following character.

Reference sources:

- `stdlib/lang/rascal/syntax/Rascal.rsc:763` defines character class complement.
- `stdlib/lang/rascal/grammar/definition/Characters.rsc:156` defines complement over `[range(1,0x10FFFF)]` and explicitly excludes NUL.
- `stdlib/lang/rascal/grammar/definition/Symbols.rsc:89` and line 92 lower follow and not-follow conditions.
- `classes-reference-results.json` records the reduced JVM observations.

## Changed files

- `src/grammar_module.rs`: recognize complemented lookahead operands and lower their ranges through the existing engine. Correct the complement lower bound.
- `tests/checker_grammar_classes.rs`: compare JVM cases, check the official `ConcretePart` reduction, and check invalid operands and locations.
- `experiments/official-module-trees/classes-cases.json`: 44 reduced JVM input commands and expectations.
- `experiments/official-module-trees/classes-reference.py`: repeat the pinned JVM comparison in a temporary build directory.
- `experiments/official-module-trees/classes-reference-results.json`: JVM observations.
- `experiments/official-module-trees/classes-reader.rs`: independent official rules-only reader probe.
- `experiments/official-module-trees/classes-reader.py`: compile and run that probe, measure process memory, and map the diagnostic to the original source.
- `experiments/official-module-trees/classes-reader-results.json`: measured preparation result and source hash.
- `experiments/official-module-trees/classes-report.md`: this report.

No existing `names-*` file or names test changed.
Other contributors' source changes remain untouched.

## Executed checks

All 44 pinned JVM cases pass:

```sh
python3 experiments/official-module-trees/classes-reference.py
```

The runner checks the reference revision and loaded evaluator class location.
It uses `experiments/checker-feasibility/build/classpath.txt`.
It does not change the reference build or dependency pins.

The cases check:

- Complement membership and range boundaries.
- BMP and non-BMP characters.
- Empty and full classes, including NUL exclusion.
- Positive and negative follow conditions at end of input.
- Complete reified productions and conditional class ranges, compared through Rascal equality.
- Root and child source locations, including lookahead that consumes no input.

All 37 selected native release tests pass:

```sh
cargo test --release --test checker_grammar_classes --test checker_grammar_names --test grammar_module --test grammar_interruption --test runtime_grammar --test dsl_grammar --test dsl_reification
```

Rust formatting checks and `git diff --check` pass.

## Next official rules-only blocker

The independent probe replaces only the annotated module header in memory.
It retains all following official productions and metadata.

```sh
python3 experiments/official-module-trees/classes-reader.py
```

Preparation passes the complemented lookahead in `ConcretePart`.
It stops at the `|` in the grouped alternative in `UnicodeEscape`:

```rascal
(("0" [0-9 A-F a-f]) | "10")
```

The original position is line 72, column 43, offset 2445.
The diagnostic specimen position is line 59, column 43, offset 1762.
Grouped alternatives remain unsupported. This task does not implement them.

The probe used 41,469 interruption polls from a limit of 60,000,000.
Preparation stopped after approximately 12.6 ms in this run.
The probe process used 16,104 KiB peak resident memory.
This memory measurement includes executable and runtime overhead.
The source SHA-256 is `bde78be0fa4452b76f449cd022005ec47ec3ef9cf42e6acc461511e3b989d642`.

## Limits and interfaces

No shared type, public API, or host interface changed.
The existing restriction on complement boundaries at UTF-16 surrogate code points remains.
Other class operations and complemented precede operands remain outside this increment.
No Wasm or browser check was executed.
The official reader probe stops during preparation. It does not produce a public Module tree.
Bootstrap semantics, module metadata, and the baseline corpus remain separate coordinator work.
No snapshot or pin changed. No commit, push, or agent creation occurred.

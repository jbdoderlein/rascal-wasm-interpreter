# Large-module text sequences

Implemented: 2026-11-10.
This increment removes quadratic work in selected base-grammar text sequences.
The shared parser engine, AST evaluator, source interface, and scope owner remain unchanged.

## Cause and change

Module-name detection accepts an arbitrary body after the declared name.
Its right-recursive character rule created a call at each character.
Each call retained results for many possible end positions.
The bounded initial Core profile spent most states on this ignored remainder.

The same pattern affected string contents, tag contents, and line comments.
These helper sequences now use left recursion.
The terminal order, escapes, nested tag braces, and accepted text remain unchanged.
The AST reader reads these contents by source span.
The module-name reader still selects the complete qualified name and ignores invalid body syntax.

This changes grammar data. It adds no lexer, prefix parser, module splitter, grammar cache, or parser replacement.
User grammars still use the approved generalized engine.
Ambiguity and nullable-cycle behavior in that engine remain unchanged.

## Evidence

[The experiment](../experiments/module-sequences) contains temporary profile snapshots and reproducible current measurements.
The temporary parser instrumentation was removed.

At the same 250,000-check limit, the initial header probe reached offset 1,157.
Changing the header remainder advanced it to offset 8,207.
The next profile identified string and tag contents as further sources of suffix results.
The content changes reduced those intermediate results.
These interrupted snapshots are diagnostic observations, not complete parsing benchmarks.

Current native release measurements:

| Source | Outcome | Checks | Elapsed | Maximum resident memory |
| --- | --- | --- | --- | --- |
| Original Core, 15,071 characters | Unsupported real-type syntax | 2,245,981 | 629 ms | 321 MiB |
| Original HTML, 15,053 characters | Unsupported real-type syntax | 2,688,190 | 686 ms | 320 MiB |

These measurements cover module-name detection and active source parsing until the syntax error.
They exclude grammar construction time.
The earlier unrestricted debug probe reached approximately 4 GiB before termination.
It stopped at another phase and used another build mode.
Those runs do not establish a complete-source speed ratio.

Current IDE Wasm measurements:

| Source | Outcome | Elapsed | Linear memory capacity after the request |
| --- | --- | --- | --- |
| Long valid module | Returns 2,048 | 26 ms | 63 MiB |
| Original Core | Unsupported real-type syntax | 631 ms | 174 MiB |
| Original HTML | Unsupported real-type syntax | 677 ms | 174 MiB |

Wasm linear memory capacity is not resident memory.
The terminal Wasm run records its own measurements.
Timings describe these local runs. They are not performance guarantees.

The valid module has a long tag, a long line comment, and a long string.
It executes on the JVM, native runtime, and both Wasm interfaces.
Its source URI differs from its declared name. Name lookup follows the declaration.
Native and Wasm work limits prevent an unrestricted regression probe.

Chromium also loads the original Core source.
It reports the unsupported syntax and then restores the previous editor module.
The earlier REPL binding and retained function remain valid.

## Subsequent real-type support

Both original modules now reach their unsupported `real` signatures within the probe budget.
Core stops at offset 11,332, line 379, column 36.
HTML stops at offset 13,696, line 312, column 21.
Those locations refer to the unmodified pinned sources.

The later [real-number increment](REAL_NUMBERS.md) adds real signatures and decimal values.
The original modules now load when their source dependencies are supplied.
The measurements above record the earlier syntax-stop phase. The runner now measures complete dependency-group initialization.

## Verification

```sh
python3 experiments/module-sequences/run.py
cargo test --all-targets --all-features
cargo clippy --all-targets --all-features -- -D warnings
cargo fmt --all -- --check
npm run build --prefix betterrascal
cp betterrascal/src/rascal_wasm_interpreter.wasm web/rascal_wasm_interpreter.wasm
npm test --prefix betterrascal
node scripts/repl-wasm-smoke.cjs
python3 experiments/language-exercise/run.py --check
```

The native probe uses a five-million-check budget.
The reference runner checks the evaluator origin and compares the long valid module.
The native unit tests bound work growth for headers, strings, tags, and line comments.
Existing tests check escape decoding, interpolation, tag semantics, function equality, errors, and interruption.

| Check | Result |
| --- | --- |
| Native, all targets and features | 403 tests pass |
| Long-module JVM observations | 2 match |
| IDE Wasm | 822 checks pass |
| Terminal Wasm | 1,541 checks pass |
| Chromium | 138 checks pass, no page errors |
| LanguageExercise | 55 pass, 27 unsupported, native and Wasm agree |
| Clippy and format | Pass |

The two default Wasm files are identical and contain 2,181,298 bytes.
The browser-content feature remains disabled.
The reference submodules remain unchanged.

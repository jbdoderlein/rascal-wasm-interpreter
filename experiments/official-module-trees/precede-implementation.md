# Prefix class precede conditions

Date: 2026-11-23.
Reference revision: `92135ec11c531a9d92697ba4ea158f16a496d119`.

## Change

The grammar reader accepts `[a] << Subject` and `[a] !<< Subject`.
It also accepts complemented class operands, such as `![a] << Subject`.
Positive precede requires the preceding character to match the class.
Negative precede requires that character not to match.
These predicates do not consume input.
At the start of input, a positive class condition fails and a negative class condition succeeds.

The reader uses the existing `Condition::Precede` and `Condition::NotPrecede` values.
The shared reified-grammar compiler and parser engine remain unchanged.
The reader checks interruption while it traverses nested prefix conditions.
No host ABI, upstream source snapshot, reference pin, or architecture decision changed.
Literal and general grammar-symbol operands remain unsupported in this prefix path.
The change does not approximate those forms with character classes.

Reference source:

- `stdlib/lang/rascal/syntax/Rascal.rsc:131-139` defines prefix precede operators and associativity.
- `stdlib/lang/rascal/grammar/definition/Symbols.rsc:93-96` attaches the predicate to the right-hand subject.
- `Symbols.rsc:123-130` normalizes nested conditions.
- `stdlib/lang/rascal/syntax/Rascal.rsc:429-432` applies a positive precede condition to a labeled separated list.

## Native checks

The new helper cases check positive and negative conditions, complements, nested predicates, Unicode, and start-of-input behavior.
They check rejection URIs, offsets, and lengths.
A REPL case checks the labeled syntax list with and without layout.

```sh
cargo test --locked --release --test checker_grammar_precede \
  --test checker_grammar_postfix --test checker_grammar_parameters \
  --test runtime_grammar --test grammar_interruption
```

The first batch passed 20 native tests.
The final shared-fixture test passed separately, for 21 distinct native tests.
All 25 reduced JVM cases passed. The coordinator reviewed the reference report and aligned input/result commands.
The fixtures compare complete public productions through Rascal equality and check six rejected-input ranges.
An explicit `import List;` supplies the `size` function used by the list checks.

```sh
cargo test --locked --release --test checker_grammar_precede precede_conditions_match_pinned_jvm_cases
python3 experiments/official-module-trees/precede-reference.py
cargo fmt --all -- --check
git diff --check
```

No full suite, Wasm check, browser check, or deployment ran for this increment.
This grammar-reader change adds no target-specific code or parser stack behavior.
The previous broad checkpoint remains historical evidence.

## Original source gate

```sh
python3 experiments/official-module-trees/module-source.py
```

The unchanged official grammar advances from line 430 to line 557, column 37, offset 20127.
The next blocker is the line-start marker `^` in the `stdoutOutput` production.
The probe used 1,199,311 polls from a 10-million-poll budget and took about 310 ms.
See `module-source-preparation.json` for the source hash and diagnostic.
No official public Module tree was produced. The checker milestone remains incomplete.

# Line-start grammar conditions

Date: 2026-11-23.
Reference revision: `92135ec11c531a9d92697ba4ea158f16a496d119`.

## Behavior and implementation

The runtime accepts unambiguous line-start conditions such as `lexical Line = ^ "x";`.
Public reification uses `conditional(lit("x"), {begin-of-line()})`.
The shared parser checks the condition before entering the subject.
The condition consumes no input and does not change the tree's yielded text.

The new `Condition::BeginLine` uses `Source::position` and requires column zero.
The existing source index follows the pinned `PositionStore.index` rules.
LF starts a new line after itself. CRLF starts a new line after LF.
A lone CR starts a new line at the following non-CR character, if one exists.
A trailing CR alone does not create a line start at EOF.
Unicode offsets count code points. U+2028 and U+0085 do not create line starts in this reference index.
No new source index, host interface, parser backend, or architecture decision was required.
No source snapshot or reference pin changed.

Conditions combine with supported precede and follow conditions through the existing public normalization.
An anchor inside a sequence retains that scope when the sequence receives a field label.
Empty subjects work at the start of input and after LF, including at EOF.
For repetition, an ordinary named rule can supply the repeated subject: `lexical Run="x"+; lexical Repeated=^ Run;`.

## Reference ambiguity and implementation limit

The pinned parser rejects these source forms with `Ambiguous`:

```rascal
lexical BadRepeat = ^ "x"+;
lexical BadField = ^ "x" items;
lexical BadEnd = ^ "x" $;
```

These operators occupy the same high-priority part of the reference Sym grammar.
The runtime rejects these forms with `UnsupportedOperation` instead of selecting one scope.
This diagnostic difference is explicit in the fixtures. It is not a passing diagnostic-parity claim.
The reader also rejects line-start scope with a postfix production-label exclusion.
The three reduced controls do not establish every possible source ambiguity.

Reference sources:

- `stdlib/lang/rascal/syntax/Rascal.rsc:103-139`: symbol operators and precedence.
- `stdlib/lang/rascal/grammar/definition/Symbols.rsc:83-84,123-130`: reification and condition normalization.
- `references/rascal/src/org/rascalmpl/parser/gtd/stack/filter/precede/AtStartOfLineRequirement.java:27-28`: enter filter.
- `references/rascal/src/org/rascalmpl/parser/gtd/location/PositionStore.java:38-57,97-98`: line indexing and start test.

## Executed checks

Twenty-two new JVM cases passed, including three source-ambiguity controls.
The successful cases compare public definitions through Rascal equality.
They check LF, CR, CRLF, non-BMP source ranges, empty subjects, grouped fields, and combined conditions.
Four rejected-input locations agree in native Rust and Wasm, including EOF after trailing CR.
The ambiguous source controls retain their known diagnostic difference.

```sh
python3 experiments/official-module-trees/line-start-reference.py
cargo test --locked --release --test checker_grammar_line_start \
  --test restrictions --test checker_grammar_precede --test checker_grammar_postfix
cargo test --locked --release --test checker_grammar_line_start line_start_conditions_match_pinned_jvm_cases
cargo build --locked --release --target wasm32-unknown-unknown --lib
node experiments/official-module-trees/line-start-wasm.cjs
python3 experiments/official-module-trees/module-source.py
cargo fmt --all -- --check
git diff --check
```

The focused native batch passed 26 distinct tests.
The shared fixture test passed again after reference-result assertions were added.
The selected production Wasm check passed 47 observations: the 25 retained precede cases and 22 line-start cases.
See `line-start-wasm-results.json` for the measured run.
The Wasm smoke runner now includes this selected corpus for future broad checks.
No full suite, browser check, or deployment ran for this increment.

## Next original-source blocker

The unchanged official grammar advances to line 569, column 9, offset 20500:

```rascal
lexical TagString
    = "\\" !<< "{" ( ![{}] | ("\\" [{}]) | TagString)* contents "\\" !<< "}";
```

The next blocker is the string operand for the prefix `!<<` condition.
The preparation probe used 1,220,691 polls from a 10-million-poll budget and took about 361 ms.
See `module-source-preparation.json` for its diagnostic and source hash.
No official public Module tree was produced. The checker milestone remains incomplete.

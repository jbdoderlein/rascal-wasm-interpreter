# Associativity words as production labels

Date: 2026-11-22.
Reference revision: `92135ec11c531a9d92697ba4ea158f16a496d119`.

## Change

The grammar reader no longer adds `left` and `right` to the Rascal keyword exclusions for names.
These words remain valid associativity modifiers in modifier positions.
The existing grammar distinguishes a label followed by `:` from a modifier followed by a production.
No new token rule, parser backend, host interface, or architecture decision was required.
No upstream source snapshot or pin changed.

The pinned source establishes the distinction:

- `stdlib/lang/rascal/syntax/Rascal.rsc:153-157` defines Name and its keyword exclusion.
- `Rascal.rsc:380-384` uses unescaped `left:` and `right:` in syntax Assoc.
- `Rascal.rsc:800-803` defines production modifiers.
- `Rascal.rsc:848-854` separates modifiers from production names.

The coordinator reviewed the agent's reference fixtures and report.
The shared cases compare public production labels and attributes through Rascal equality.
They also check field labels, source ranges, prefix names, escaped labels, and recursive associativity.

## Executed checks

Twenty-two distinct native tests passed:

```sh
cargo test --locked --release --test checker_grammar_modifier_labels \
  --test checker_grammar_groups --test grammar_module
```

The first batch contained the two new helper tests and 19 existing neighbor tests.
The third new test, which executes the 16 reference cases, ran separately after the fixture became available.
It also passed after the reference-result assertions were added.

```sh
cargo test --locked --release --test checker_grammar_modifier_labels modifier_labels_match_pinned_jvm_cases
python3 experiments/official-module-trees/modifier-labels-reference.py
python3 experiments/official-module-trees/module-source.py
cargo fmt --all -- --check
git diff --check
```

All 16 reduced JVM cases passed.
One shared case checks the exact URI, offset, length, and line/column range of a rejected input.
The native helper test also checks that its rejected input retains its URI and range.
No full native suite, Wasm check, browser check, or deployment ran for this increment.
The change adds no target-specific code or recursion. The previous broad checkpoint remains historical evidence.

## Next blocker

The unchanged official grammar now reaches line 430, column 55, offset 16067:

```rascal
syntax KeywordFormals
    = \default: OptionalComma optionalComma [,\ (\t\n] << {KeywordFormal ","}+ keywordFormalList
    | none: ()
    ;
```

The reader does not yet accept this prefix precede condition.
The source-preparation probe used 1,043,713 polls from a 10-million-poll budget and took about 261 ms.
See `module-source-preparation.json` for the source hash and diagnostic.
No official public Module tree was produced. The checker milestone remains incomplete.

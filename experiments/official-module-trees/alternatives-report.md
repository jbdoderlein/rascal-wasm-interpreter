# Grouped grammar alternatives

Date: 2026-11-22.
Reference revision: `92135ec11c531a9d92697ba4ea158f16a496d119`.
Status: implemented and checked in native Rust. Production edits are complete and held for coordinator regression checks.

## Result

Grouped alternatives use the existing shared grammar engine.
The reader accepts the official `UnicodeEscape` form `(("0" [0-9]) | "10")`.
Reification retains the complete public `alt` symbol and its branch symbols.
Public trees retain `regular(alt(...))` and the selected branch as a child.
A selected sequence retains its own `regular(seq(...))` production.

Alternatives use normalized set semantics.
Preparation flattens unmodified nested alternatives and removes duplicate branches.
It also normalizes class ranges, nested sequences, and condition order before branch comparison.
This prevents duplicate internal parse paths for equivalent public symbols.
Reification independently removes duplicate public symbols through Rascal value equality.
No ordered-choice behavior was introduced.

Syntax sequences retain layout between their elements. Lexical sequences contain no inserted layout.
A field on a complete alternative retains its label, syntax type, tree, and source range.
Repetition and empty branches retain their exact public symbols.
No helper nonterminal replaces a public `alt` or `seq` symbol.

## Interface details

The coordinator agreed the internal record change and file scope before implementation.
This was implementation coordination within the approved shared parser.
No new parser architecture or public API was introduced.

- `Atom` gains `pub(crate) alternatives: Option<Vec<Atom>>`. This member is mutually exclusive with the existing sequence and separated-symbol members for parsed input.
- `Atom` gains structural equality and ordering. Branch collections use canonical order for internal equality. Conditions and class ranges are normalized. The private `unmodified` method identifies branches that can be flattened.
- `SyntaxType` gains `Alternative(Vec<SyntaxType>)`, `Sequence(Vec<SyntaxType>)`, `CharClass(Vec<(char, char)>)`, and `Empty`.
- `SyntaxType` gains ordering for canonical alternative sets. Conversion sorts and removes duplicate alternative types. Its symbol conversion retains `alt`, `seq`, `char-class`, and `empty`.
- The existing grammar value compiler handles each alternative branch with an ordinary engine production and `Output::Regular`. It retains branch conditions.
- The private `character_range` decoder is shared by syntax-type conversion and grammar compilation. Existing range validation remains in place.

Existing consumers still use the same `Atom`, `SyntaxType`, `GrammarModule`, and public tree interfaces.
No host interface, module-loading protocol, or bootstrap metadata field changed.

## Reference evidence

All 41 JVM cases pass:

```sh
python3 experiments/official-module-trees/alternatives-reference.py
```

The probe uses `experiments/checker-feasibility/build/classpath.txt`.
It verifies the pinned checkout revision and the loaded evaluator class location.

The cases establish:

- Complete reified alternative and sequence productions.
- Public alternative and selected-branch tree shapes.
- Duplicate removal and nested alternative flattening.
- Equivalent class ranges and nested sequence normalization.
- Equivalent alternatives with reversed branch order inside repetition.
- Empty branches, repetition, and branch conditions.
- Syntax layout, field symbols, field access, and source ranges.
- Rejection of an ungrouped sequence inside an alternative.

The comparison uses Rascal equality for sets and grammar values.
It does not compare unordered values by display order.
Reference sources are `Sym.alternative` and `Sym.sequence` in `stdlib/lang/rascal/syntax/Rascal.rsc`.
`stdlib/lang/rascal/grammar/definition/Symbols.rsc:60` constructs the public `alt` symbol.

## Executed native checks

All 206 unit tests and 39 selected integration tests pass:

```sh
cargo test --locked --release --lib --test checker_grammar_alternatives --test checker_grammar_classes --test checker_grammar_names --test grammar_module --test grammar_interruption --test runtime_grammar --test dsl_grammar --test dsl_reification
```

The log is `/tmp/alternatives-native-tests.log`.
This run includes the corrected `unsupported_source_forms_and_definition_values_fail_explicitly` test.
The obsolete grouped-alternative rejection specimen was removed. The remaining unsupported specimens remain checked.

The direct reader test checks equivalent branches without duplicate ambiguity.
It also checks accepted source text and rejected-input source locations.
Invalid command syntax retains the existing native `UnsupportedSyntax` diagnostic.
The JVM reports `ParseError` for that declaration. Exact declaration diagnostic positions are not claimed equal.

The standalone `alternatives-native.rs` probe also prepares the reduced grammar and produces its public tree.
`alternatives-native-results.json` records successful declaration and parsing results.
Rust formatting checks on the owned files and `git diff --check` pass.

The coordinator reported 2,641 passing combined Wasm checks, including the alternatives cases.
That suite was not executed independently by this contributor.
The coordinator's full native all-features rerun and browser checks were still in progress at report completion.

## Next official rules-only blocker

```sh
python3 experiments/official-module-trees/alternatives-reader.py
```

The probe replaces only the annotated module header in memory.
It retains all subsequent official rules and metadata.
Preparation passes the `UnicodeEscape` alternative and stops at the unqualified `assoc` group in `Sym`:

```rascal
assoc (
  left ( follow: Sym symbol "\>\>" Sym match
       | notFollow: Sym symbol "!\>\>" Sym match )
  | right ( precede: Sym match "\<\<" Sym symbol
          | notPrecede: Sym match "!\<\<" Sym symbol )
)
```

The diagnostic maps to original line 131, column 6, offset 4477.
The diagnostic specimen position is line 118, column 6, offset 3799.
This associativity group, including its nested directional groups, remains unchanged for the next increment.

The probe used 101,680 interruption polls from a limit of 60,000,000.
Preparation stopped after approximately 25.5 ms in this run.
Peak process resident memory was 31,216 KiB, including executable and runtime overhead.
The official source SHA-256 is `bde78be0fa4452b76f449cd022005ec47ec3ef9cf42e6acc461511e3b989d642`.
The probe does not produce an official public Module tree.

## Changed files

- `src/grammar_module.rs`: declaration syntax, normalized alternative records, and shared-engine lowering. Previous names and classes changes remain intact.
- `src/grammar_values.rs`: exact public symbols, syntax-type conversion, alternative compilation, and obsolete rejection test removal.
- `tests/checker_grammar_alternatives.rs`: JVM comparisons and direct reader checks.
- `experiments/official-module-trees/alternatives-cases.json`: fixed reduced commands and expectations.
- `experiments/official-module-trees/alternatives-reference.py`: pinned JVM runner.
- `experiments/official-module-trees/alternatives-reference-results.json`: 41 JVM observations.
- `experiments/official-module-trees/alternatives-native.rs`: reduced native probe.
- `experiments/official-module-trees/alternatives-native-results.json`: reduced native observations.
- `experiments/official-module-trees/alternatives-reader.rs`: independent official rules-only probe.
- `experiments/official-module-trees/alternatives-reader.py`: temporary compilation, memory measurement, and source-position mapping.
- `experiments/official-module-trees/alternatives-reader-results.json`: next blocker and measured bounds.
- `experiments/official-module-trees/alternatives-report.md`: this report.

No existing names or classes artifact changed.
Coordinator files, snapshots, and pins remain untouched by this increment.
No commit, push, or agent creation occurred.

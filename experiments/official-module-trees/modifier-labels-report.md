# Contextual left and right production labels

Date: 2026-11-22.
Pinned Rascal revision: `92135ec11c531a9d92697ba4ea158f16a496d119`.
Scope: reduced JVM reference cases only.

`left` and `right` are valid unescaped production labels.
They are not members of `RascalKeywords`.
The production context distinguishes a label from an associativity modifier.

| Source | Observed public result |
| --- | --- |
| `left: "l"` | Label `left`, empty attributes, no associativity wrapper |
| `right: "r"` | Label `right`, empty attributes, no associativity wrapper |
| `\left: "e"` | Normalized label `left`, empty attributes |
| `left left: L left "+" L right` | Label `left`, attribute `assoc(left())`, singleton left associativity wrapper |
| `right right: R left "^" R right` | Label `right`, attribute `assoc(right())`, singleton right associativity wrapper |
| `right \right: Escaped left "^" Escaped right` | Normalized label `right`, attribute `assoc(right())`, singleton right associativity wrapper |

The reification cases compare complete definitions through Rascal equality.
They check the labels, recursive field symbols, attributes, and wrappers together.
No unordered value is compared by display order.

Fields named `left` and `right` retain those public labels and permit ordinary field access.
The syntax field case includes the intervening `layouts("$default$")` symbol.
Parsing `lr` at `test:///modifier-labels-fields` gives field ranges `(0,1,<1,0>,<1,1>)` and `(1,1,<1,1>,<1,2>)`.

`leftover`, `rightward`, and `left2` remain complete names.
They retain empty attribute sets and their expected labels during parsing.
The fixtures do not probe the separate prefix-precede grammar feature.

Recursive parsing preserves associativity:

- `n+n+n` under `left left:` has a `left` root and a `left` left child.
- `n^n^n` under `right right:` has a `right` root and a `right` right child.
- The escaped recursive label has the same right grouping and normalized label.

The rejected input `x` under `Bare` produces `ParseError` at
`|test:///modifier-labels-invalid|(0,1,<1,0>,<1,1>)`.
The fixture catches the exception and compares the location value.
This is a JVM observation. Native diagnostic parity was not checked by this contributor.

## Pinned source citations

- `stdlib/lang/rascal/syntax/Rascal.rsc:153-157`: `Name` permits ordinary and escaped spellings and applies the longest-match boundary.
- `stdlib/lang/rascal/syntax/Rascal.rsc:667-740`: `RascalKeywords` excludes `left` and `right` from its reserved-word set.
- `stdlib/lang/rascal/syntax/Rascal.rsc:380-384`: the syntactic `Assoc` alternatives include `left` and `right`.
- `stdlib/lang/rascal/syntax/Rascal.rsc:800-803,848-852`: productions permit zero or more modifiers followed by a `Name` label and colon.
- `stdlib/lang/rascal/syntax/Rascal.rsc:650-651`: field names use `NonterminalLabel` with a longest-match boundary.
- `references/rascal/src/org/rascalmpl/semantics/dynamic/Name.java:12-15`: the semantic name removes the escape backslash.
- `stdlib/lang/rascal/grammar/definition/Names.rsc:49-51`: grammar label conversion removes the initial escape.
- `stdlib/lang/rascal/grammar/definition/Productions.rsc:60-72,93-94`: label conversion preserves names, while modifiers provide attributes and associativity wrappers.
- `stdlib/lang/rascal/grammar/definition/Attributes.rsc:19-28,44-49`: modifiers produce associativity attributes and directions.
- `references/rascal/src/org/rascalmpl/interpreter/result/ConcreteSyntaxResult.java:53-61`: concrete-tree `is` compares the production constructor label with the semantic name.

## Checks, files, and limits

All 16 reduced JVM cases pass:

```sh
python3 experiments/official-module-trees/modifier-labels-reference.py
```

The runner derives from `parameters-reference.py` and reuses `experiments/reference/ReferenceProbe.java`.
It uses the existing checker dependency classpath.
It checks the pinned checkout revision and loaded evaluator class location.
Compilation uses a temporary directory.

Only these files changed:

- `experiments/official-module-trees/modifier-labels-cases.json`
- `experiments/official-module-trees/modifier-labels-reference.py`
- `experiments/official-module-trees/modifier-labels-reference-results.json`
- `experiments/official-module-trees/modifier-labels-report.md`

No runtime type or interface changed. No production file changed.
No Rust, Wasm, browser, broad regression, or installation check ran in this task.
No snapshot or pin changed. No commit or push was made.
The coordinator owns the runtime change and native tests.
This task does not remeasure or implement the next original-source blocker.
No unresolved label behavior was found in these reduced cases. Broader grammar and diagnostic parity remain outside this evidence.
The fixtures and report are held for coordinator review.

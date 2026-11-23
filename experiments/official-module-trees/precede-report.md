# Prefix class precede conditions

Date: 2026-11-22.
Pinned Rascal revision: `92135ec11c531a9d92697ba4ea158f16a496d119`.
Scope: class-operand JVM reference cases only. Fixture inputs and results are final and held.

## Observed behavior

`[a] << X` requires the previous character to belong to `[a]`.
`[a] !<< X` requires it not to belong to `[a]`.
Neither condition consumes the previous character.
At the start of input, the positive condition fails and the negative condition succeeds.
These boundary rules also hold for complemented operands.

Complemented `[a]` has ranges `[1,96]` and `[98,1114111]`.
The reified condition operand contains those exact ranges. NUL remains outside the complement universe.
The cases check both complemented directions and a non-BMP previous character.

`😀x` parses with a positive `U+1F600` precede condition on `x`.
The subject source range is `(1,1,<1,1>,<1,2>)`, measured in Unicode code points.
The complemented positive condition also accepts the previous `😀` in `p😀x`.

## Exact public symbol nesting

In this table, `S` means `lex("X")`, `A` means `char-class([range(97,97)])`, and `Y` means the class containing `y`.
The JSON uses the required escaped constructor spellings and compares complete productions through Rascal equality.

| Source subject | Reified body symbol |
| --- | --- |
| `[a] << X` | `conditional(S,{precede(A)})` |
| `[a] !<< X` | `conditional(S,{not-precede(A)})` |
| `[a] << X+ items` | `conditional(label("items",iter(S)),{precede(A)})` |
| `[a] !<< X+ items` | `conditional(label("items",iter(S)),{not-precede(A)})` |
| `[a] << (X [y]) items` | `conditional(label("items",seq([S,Y])),{precede(A)})` |
| `([a] << X [y]) items` | `label("items",seq([conditional(S,{precede(A)}),Y]))` |
| `[a] << X !>> [z]` | `conditional(S,{precede(A),not-follow(char-class([range(122,122)]))})` |
| `[ab] << [b] !<< X` | `conditional(S,{precede(char-class([range(97,98)])),not-precede(char-class([range(98,98)]))})` |

The field label remains inside an outside prefix condition.
Moving that condition inside the label changes the public symbol shape.
Parentheses around a two-symbol sequence establish a different condition scope, as shown by the two grouped cases.
No label normalization discrepancy remains unresolved in these JVM records.

The list condition applies to the whole repeated symbol.
Both `axx` and `bxx` parse through the positive and negative alternatives respectively.
Each exposed `items` field contains two list children.
Applying the positive condition separately to every `X` would reject the second `x` and would change this behavior.

## Composed and nested normalization

The initial source tree can contain nested conditions.
`Symbols.rsc:123-124` merges conditions around the subject into one set.
`Symbols.rsc:126-129` also lifts conditions from a conditional operand into the subject's condition set.
This second rule explains the consecutive prefix normalization.
It is not sufficient to inspect only the associativity of the source `Sym` tree.

The nested fixture uses `[ab]`, whose canonical range is `97..98`.
It accepts `ax` and rejects `bx`, which distinguishes the lifted negative condition from the positive condition alone.
The composed prefix/follow fixture accepts `axq` and rejects `axz`.
Unordered condition sets are compared by Rascal equality.

## Source locations

A successful positive subject in `pax` at `test:///precede-positive` has range `(2,1,<1,2>,<1,3>)`.
The Unicode subject range is recorded above.
The rejection case catches `ParseError` and checks all six locations in order:

| Input and grammar | URI suffix after `test:///precede-` | Range |
| --- | --- | --- |
| `pbx`, `Inputs` | `positive-rejected` | `(2,1,<1,2>,<1,3>)` |
| `nax`, `Inputs` | `negative-rejected` | `(2,1,<1,2>,<1,3>)` |
| `x`, `Positive` | `positive-start` | `(0,1,<1,0>,<1,1>)` |
| `x`, `ComplementPositive` | `complement-start` | `(0,1,<1,0>,<1,1>)` |
| `axz`, `Context` | `follow-rejected` | `(2,1,<1,2>,<1,3>)` |
| `bx`, `Context` | `nested-rejected` | `(1,1,<1,1>,<1,2>)` |

These are JVM expectations. Native diagnostic parity was not checked by this contributor.
No parser error location was adjusted to approximate another implementation.

## Pinned source citations and literal limit

- `stdlib/lang/rascal/syntax/Rascal.rsc:101-140`: subject labels, repetition, grouped sequences, and the precede/follow productions.
- `stdlib/lang/rascal/grammar/definition/Symbols.rsc:50-51,67-69,79-96`: field, repetition, sequence, and condition conversion.
- `stdlib/lang/rascal/grammar/definition/Symbols.rsc:123-129`: merge nested subject conditions and lift conditional-operand conditions.
- `stdlib/lang/rascal/grammar/definition/Characters.rsc:156-157`: the complement universe excludes NUL.
- `stdlib/lang/rascal/grammar/ParserGenerator.rsc:529-546`: generate class, string, and case-insensitive string enter/exit filters.
- `references/rascal/src/org/rascalmpl/parser/gtd/stack/filter/precede/CharPrecedeRequirement.java:30-41`: inspect one previous code point and reject at the start of input.
- `references/rascal/src/org/rascalmpl/parser/gtd/stack/filter/precede/CharPrecedeRestriction.java:30-41`: reject matching previous code points and permit the start of input.

Literal operands are a future implementation limit for this increment.
The reference source supports them through `StringPrecedeRequirement` and `StringPrecedeRestriction`.
`StringPrecedeRequirement.java:31-39` compares the complete preceding string and rejects an insufficient input prefix.
No literal-operand JVM cases or implementation changes were added here.

## Checks, writable files, and interfaces

All 25 reduced JVM cases pass:

```sh
python3 experiments/official-module-trees/precede-reference.py
```

The runner reuses the existing pinned probe, dependency classpath, evaluator-origin check, and temporary Java compilation.
An explicit `import List;` setup case supplies `size` for the list-child checks.
The coordinator requested this setup because the native synthetic ParseTree import does not expose `List.size`.
The final input commands match every passing result command exactly.
The last fixture changes, including `p😀x` and the nested `97..98` range, are reflected in these final results.
The fixtures are now held for coordinator checks.

Only these files changed:

- `experiments/official-module-trees/precede-cases.json`
- `experiments/official-module-trees/precede-reference.py`
- `experiments/official-module-trees/precede-reference-results.json`
- `experiments/official-module-trees/precede-report.md`

No production type or interface changed. The fixture schema is unchanged.
No Rust, Wasm, browser, broad regression, or installation check ran in this task.
No snapshot or pin changed. No commit or push was made.
The coordinator owns implementation and native checks.
This task does not probe or implement the subsequent start-of-line source blocker.
No unresolved JVM result remains within the reduced class cases. Broader operands and native parity remain outside this evidence.

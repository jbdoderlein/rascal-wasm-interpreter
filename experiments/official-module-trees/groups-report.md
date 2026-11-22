# Nested associativity groups: pinned JVM evidence

Date: 2026-11-22.
Reference revision: `92135ec11c531a9d92697ba4ea158f16a496d119`.
Scope: reference fixtures and observations only. No runtime implementation changed in this task.

## Normalization and relation rules

The outer associativity group replaces every nested group direction.
This replacement applies even when the inner direction contradicts the outer direction.
The normalized production contains one outer `associativity` wrapper and its leaf productions.
It contains no nested associativity wrapper.

Source `assoc (...)` maps to a `left()` wrapper.
It does not preserve separate inner `left` and `right` relations.
For the official pattern `assoc(left(...) | right(...))`, all leaves belong to one left group.
This includes cross-member pairs and each member's self-pair.

`choice` and `priority` directly under an associativity wrapper are also flattened.
Priority under the group contributes no priority relation.
The group's outer direction controls all resulting members.

Individual production attributes remain on the leaves.
For example, an inner `right r: ...` retains `{assoc(right())}` inside an outer `left` group.
The retained attribute does not create an additional parser filter.
The wrapper supplies the effective associativity relation.

The exact extraction order is:

1. Normalize nested group, choice, and priority wrappers.
2. For `associativity(s, a, members)`, extract every pair in `members * members` with direction `a`.
3. Transitively close left, right, and non-associative relations separately.
4. Expand priorities through group relations, then transitively close priorities.
5. Apply restrictions at matching outer recursive positions, after removing labels and conditions for symbol comparison.

For the binary lexical reductions in these fixtures, the left recursive position is 0 and the right recursive position is 2.
A left group forbids member children at position 2. A right group forbids them at position 0.
A non-associative group forbids them at both positions.

## Source citations

- `stdlib/ParseTree.rsc:350-351`: flatten choice under associativity.
- `stdlib/ParseTree.rsc:353-354`: remove nested associativity, including contradictory inner directions. The outer direction remains.
- `stdlib/ParseTree.rsc:356-357`: flatten priority under associativity.
- `stdlib/lang/rascal/grammar/definition/Productions.rsc:62-72`: individual modifiers create attributes and associativity wrappers.
- `stdlib/lang/rascal/grammar/definition/Productions.rsc:78-85`: group directions and source `assoc` mapping to `left`.
- `stdlib/lang/rascal/grammar/definition/Attributes.rsc:19-30`: retain associativity and bracket attributes.
- `stdlib/lang/rascal/grammar/definition/Attributes.rsc:44-49`: modifier-to-associativity conversion.
- `stdlib/lang/rascal/grammar/definition/Priorities.rsc:134-141`: bare productions contribute no extracted relation. Group wrappers contribute the complete member Cartesian product.
- `stdlib/lang/rascal/grammar/definition/Priorities.rsc:60-72`: relation closure and priority expansion.
- `stdlib/lang/rascal/grammar/definition/Priorities.rsc:95-104`: recursive-position restrictions.
- `stdlib/lang/rascal/grammar/definition/Priorities.rsc:223-229`: recursive symbol comparison removes labels and conditions.

The observations below confirm these source rules. They do not infer filter behavior from retained attributes.

## Observed reification and parsing

The fixture labels `l` and `r` denote the `+` and `^` productions.
Each production has named `lhs` and `rhs` recursive fields.
The lexical reductions avoid unrelated layout productions.

| Source form | Exact normalized group direction | Distinguishing observation |
| --- | --- | --- |
| `assoc(left(l) | right(r))` | One `left` group containing both leaves, with empty leaf attributes | `n^n^n` groups left. Both `n+n^n` and `n^n+n` group left across different members. |
| `right(left(l) | non-assoc(r))` | One `right` group containing both leaves | `n^n^n` succeeds and groups right. `n+n^n` also groups right. |
| `non-assoc(left(l) | right(r))` | One `non-assoc` group containing both leaves | Both `n+n^n` and `n^n^n` are rejected. |
| `left(right r: ... | non-assoc l: ... | bracket par: ...)` | One `left` group. The leaves retain `assoc(right())`, `assoc(non-assoc())`, and `bracket()` respectively. | Both `n^n^n` and `n+n+n` succeed and group left. Leaf modifiers add no conflicting restrictions. |
| `left(add: ... > mul: ...)` | One `left` group containing the two leaves. No nested priority remains. | `n*n+n` has `add` at the root and `mul` as its left child. Retaining `add > mul` would give the other grouping. |
| Separate `left l: ... | right r: ...` | Separate singleton wrappers retain their own self-relations. There is no cross-member group. | `n+n^n` has two parses, with root labels `l` and `r`. |

The definition comparisons use complete `choice`, `associativity`, and `prod` values, including every symbol, field, and attribute.
They use Rascal equality. Unordered alternatives and attributes are not compared by display order.

## Manual production controls

Both controls construct reified grammar values with `type(...)`.
They use the same binary `r` leaf, including its `{assoc(right())}` attribute, and the same `atom` leaf.
Each case creates its value inside a block. It requires no retained assignment result or value-display adaptation.

1. **Bare attributed production:** its definition is `choice(Manual, {r, atom})` with no associativity wrapper.
   With `allowAmbiguity=true`, `n^n^n` has exactly two alternatives.
   One alternative has an `r` left child. The other has an `atom` left child.
   Both root productions retain `{assoc(right())}`.
   Default parsing throws a JVM `Throw` containing `Ambiguity`.
2. **Same production wrapped left:** its definition is `choice(Manual, {associativity(Manual,left(),{r}), atom})`.
   Default parsing succeeds with an `r` root, an `r` left child, and an `atom` right child.
   Both recursive productions retain `{assoc(right())}`.

These controls establish that bare `prod` attributes do not create associativity filters.
Removing the duplicate attribute-derived filter follows the reference behavior generally, rather than only for a nested source group.

## Locations

Parsing `n+n^n` with `Mixed` at `|test:///groups-input|` yields:

- Root: `|test:///groups-input|(0,5,<1,0>,<1,5>)`.
- Left child: `|test:///groups-input|(0,3,<1,0>,<1,3>)`.
- Right child: `|test:///groups-input|(4,1,<1,4>,<1,5>)`.

Rejecting `n+n^n` with the outer non-associative grammar produces:
`ParseError(|test:///groups-rejected|(5,0,<1,5>,<1,5>))`.
The reference-only diagnostic fixture catches this exception and compares its location value.

The coordinator observed a different native location for this input:
`|test:///groups-rejected|(3,1,<1,3>,<1,4>)`.
The JVM location is `|test:///groups-rejected|(5,0,<1,5>,<1,5>)`.
Both retain the input URI, but the native engine reports its earlier filter rejection point.
This is a known diagnostic difference. It is not a passing conformance case.
The case is excluded from the shared comparison fixture.
General parser error selection remains outside this increment.

## Executed checks and fixture split

All 27 shared JVM cases pass:

```sh
python3 experiments/official-module-trees/groups-reference.py
```

These cases use default parsing only.
The two ambiguous cases have `expectedError: "Throw"` and `runtimeExpectedError: "Ambiguity"`.
This maps the observed JVM exception to the runtime diagnostic without requesting parser-option support.
Successful checks use block expressions with explicit result expectations.

All five JVM-only cases pass, comprising three setup cases and two ambiguity-count controls:

```sh
python3 experiments/official-module-trees/groups-reference.py --ambiguity
```

Only this separate file uses `allowAmbiguity=true`.
Exact two-element set patterns check ambiguity counts without a `size` binding.
The extra controls and source-range cases account for the count above the initial 15-25 target.

The reference-only diagnostic file contains three cases: the ParseTree import, the complete outer non-associative declaration, and its rejected-input location check.

```sh
python3 experiments/official-module-trees/groups-reference.py --diagnostic
```

Its expected location records the JVM behavior only. It does not assert native conformance.
There are 30 distinct cases across the three files. Five setup executions repeat cases from the shared file.

The runner reuses `experiments/reference/ReferenceProbe.java` in a temporary compilation directory.
It uses `experiments/checker-feasibility/build/classpath.txt`.
It verifies the checkout revision and the loaded evaluator class location.

No Rust tests, full regressions, Wasm checks, browser checks, or installations were run by this contributor.
No snapshot, pin, commit, or push changed.
Coordinator implementation and its test results remain separate work.
The coordinator reports that all 27 remaining shared cases pass natively.

## Writable files and interface

This task writes only:

- `experiments/official-module-trees/groups-cases.json`
- `experiments/official-module-trees/groups-reference.py`
- `experiments/official-module-trees/groups-reference-results.json`
- `experiments/official-module-trees/groups-ambiguity-cases.json`
- `experiments/official-module-trees/groups-ambiguity-results.json`
- `experiments/official-module-trees/groups-diagnostic-cases.json`
- `experiments/official-module-trees/groups-diagnostic-results.json`
- `experiments/official-module-trees/groups-report.md`

The only fixture extension is the `runtimeExpectedError` field on the two shared ambiguity cases.
The JVM runner ignores that field. The coordinator's native comparison harness consumes it.
No runtime type or interface changed in this reference task.
The coordinator owns the proposed `Rule.group` representation and effective-filter implementation.

This experiment does not rerun the official rules-only reader or claim that it passes the next source gate.
The coordinator reports that the current original-source gate is the `/*prefer()*/` block comment at line 188.
Overlapping groups from separate declarations, stacked contradictory leaf modifiers, and ambiguity beyond these reductions remain untested here.

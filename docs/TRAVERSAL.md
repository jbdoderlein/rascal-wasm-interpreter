# Map generators, accumulating statements, and visit

Implemented: 2026-11-09.
The user approved this language increment on the road to Salix.
It uses the existing parser, matcher, evaluator, scope store, and collector.
No browser event host or separate memory owner is added.

## Map generators

A generator over a map enumerates its keys.
The existing generator machinery handles patterns, typed filters, nested generators, guards, comprehensions, quantifiers, reducers, and for statements.
The generator evaluates its source once. Later assignment to that source variable does not change the active iterator.
Map iteration order is not a display-order contract.

```rascal
map[str,int] amounts=("one":1,"two":2);
{k | k <- amounts} == {"one","two"};
{n | int n <- (1:"one","other":"two")} == {1};
(0 | it+amounts[k] | k <- amounts) == 3;
```

All three checks return `true`.
A statically incompatible pattern reports `UnexpectedType`.
An empty map follows the existing generator and quantifier semantics.
The pinned `all` operation returns `false` for an empty generator.

## Accumulating statements

Each for, while, or do-while statement owns a list result.
`append` adds one value to an active result. It does not flatten a list value.
An unlabeled append selects the innermost accumulation target.
A labeled append selects the nearest target with that label.
Ordinary blocks do not create accumulation targets.

```rascal
for(x <- [1,2,3]) append x*2;
outer: for(x <- [1,2]) {
  for(y <- [3,4]) append outer: <x,y>;
}
```

The results are `[2,4,6]` and `[<1,3>,<1,4>,<2,3>,<2,4>]`.
Loops without append return an empty list.
`append [1,2];` appends one nested list.
Labeled loop expressions can occur on an assignment or return right side.
The supported labels also permit break, continue, and failure retry in the recorded cases.
Completed appends and ordinary assignments are not rolled back after a later failure.
Return and insertion transfers retain their enclosing control target.

Closures capture their defining append targets, as the pinned Rascal function captures its accumulator stack.
A function declared outside a loop cannot append to a caller's loop through dynamic call context.
A retained closure keeps its target scope reachable through the existing collector.
The collector removes unreachable cycles between closures and accumulation targets.

The pinned list writer rejects mutation after a nonempty result is finalized.
The runtime reports `UnsupportedOperation` for that case instead of reproducing a Java exception.
An initially empty target has no finalized list writer. Later captured appends can succeed, but cannot change the list already returned.
String templates keep their hidden append targets. An unlabeled append inside a template does not enter an outer loop's result.

## Visit

Visit uses the existing matcher and condition search.
Rules can replace values with `=>` or execute statements with `:`.
An action can use `insert` to replace the matched value and stop that action.
A failed action retries pattern alternatives and later cases.
The pinned visit catches failed actions even when their fail target names differ.
The pinned `insert` ignores its optional target label and inserts in the current visit.
Return can exit an enclosing function.

```rascal
data Tree=leaf(int n)|branch(Tree left,Tree right);
visit(branch(leaf(1),leaf(2))) {
  case leaf(int n) => leaf(n+10)
}
innermost visit(leaf(3)) {
  case leaf(int n) => leaf(n-1) when n>0
}
```

The results are `branch(leaf(11),leaf(12))` and `leaf(0)`.

| Strategy | Behavior |
| --- | --- |
| Default | Visit children before the parent. Preserve the subject's static result type. |
| `bottom-up` | Visit children before the parent. Return the resulting dynamic type. |
| `top-down` | Apply parent rules before child traversal. |
| `top-down-break` | Do not descend below a matching parent. An action match is sufficient. |
| `bottom-up-break` | Do not apply an ancestor rule when a descendant matched. |
| `innermost` | Visit children, then repeat rules at the current node while insertions occur. |
| `outermost` | Repeat rules at the current node, then visit its children. |

An insertion counts as a change even when the inserted value equals the previous value.
Fixed-point strategies can therefore be nonterminating. Each repetition checks interruption.
They do not restart a complete traversal after every insertion.

Traversal includes list and set elements, map keys and values, tuple fields, constructor children, and explicit keyword values.
It does not evaluate absent keyword defaults to create more children.
Set reconstruction removes equal elements. Map reconstruction resolves repeated rewritten keys through ordinary map replacement.
Constructors retain their declarations and infer generic arguments from their changed positional fields.
Explicit keyword changes do not determine those arguments.
Original input values remain immutable.

When all cases use concrete syntax patterns, visit walks the concrete
arguments of a parse tree. It skips production metadata, layout positions,
and children inside lexical and literal trees. It still matches the lexical
tree itself. A rewritten application gets new arguments and loses its source
annotation, as in the pinned JVM. This path uses the same traversal limit.

Reified type traversal follows the pinned observation: changed symbol fields can retain the original represented type argument.
Equality distinguishes this result from a newly constructed type value with the changed argument.
`type(symbol,definitions)` remains the explicit reconstruction operation.

String visits test successive suffixes. A literal string pattern matches a complete suffix, rather than every matching prefix.
A matched literal or typed string pattern can replace that suffix.
A regex can replace its match and leave the rest of the suffix for later visits.
String traversal does not repeat as a fixed-point strategy.

## Bounds and explicit unsupported cases

Active traversal node frames, including nested visits invoked from rules, share the [stack guard](EVALUATOR_STACK.md#stack-guard).
A deeper traversal reports `ResourceLimit`. Interruption and depth errors leave the session available for another command.
The guard does not extend the general parser or expression evaluator's recursion guarantees.

String-relevant visits of supplementary Unicode text remain unsupported.
The pinned algorithm advances UTF-16 positions, including isolated surrogate suffixes that Rust strings cannot represent.
Constructor-only and other provably non-string visits preserve such text unchanged.
A regex replacement that would leave the cursor at the same position reports `ResourceLimit`.
Regex visits use the [supported regex subset](REGEX.md).
Descendant, anti, and concrete syntax patterns remain outside the current matcher subset.
General string-named nodes now support traversal. See [general nodes](NODES.md). Locations and the Type library's `typeOf` function remain separate requirements.

The pinned interpreter exposes internal Java errors for several edge cases.
These include append splices, default-case insertion, certain compound top-down type changes, and unlabeled control in labeled loops.
The runtime returns explicit diagnostics for those cases. It does not reproduce process crashes or internal Java exceptions.
Use explicit loop labels when a loop is labeled.

## Reference and checks

[The reference report](tasks/TRAVERSAL_REFERENCE.md) records 182 JVM observations and one separate fatal-error check.
The shared native and Wasm suite selects 161 checks.
It compares 147 language observations and keeps 14 upstream-error checks separate.
Twenty existing runtime limits remain excluded. Two upstream import setup commands are replaced by explicit source input.
The selected checks include all 12 upstream accumulation tests and five upstream visit tests, with unchanged function bodies.
The adapter changes only module wrappers, declaration selection, metadata presentation, and test modifiers.

The simplified Salix `bareHtml` and `diffMap` functions run through this path.
Their checks include nested attributes, dropped event/property fields, removal, insertion, and changed values.
These are source-shaped examples, not execution of the complete original Salix import graph.
The original 82-case exercise now has 54 passes and 28 explicit unsupported cases.

The implementation adds no new browser controls or transport fields.
BetterRascal uses its existing editor, module reload, and REPL flow.
The optional Content feature remains disabled by default.

## Executed integration checks

- 364 native tests pass in default debug, default release, and Content-enabled debug builds.
- The terminal Wasm runtime passes 1,136 checks in each configuration.
- BetterRascal passes 417 Wasm checks in each configuration.
- Chromium passes 102 default checks and 104 Content-enabled checks, without page errors.
- The parser Wasm example passes 25 checks.
- Native Rust and production Wasm agree on all 82 exercise outcomes: 54 passes and 28 explicit unsupported cases.
- Formatting and Clippy with warnings denied pass.

The default artifact is restored in both browser interfaces. Its final Wasm and Chromium checks pass.
The original exercise source and reference submodules remain unchanged.

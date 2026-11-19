# Type.subtype: supplementary JVM cases

Status: executed on 2026-11-17.
All 16 comparison cases and both setup commands pass in one verification JVM process.
Two comparison cases are reference-only. They do not require runtime support.

## Immediate Hole.checked result

`subtype(typeOf(false), #bool.symbol)` returns `true`.
`typeOf(false) == #bool.symbol` also returns `true`.
`typeOf` returns a Symbol. The `#bool` expression returns a reified type value.
The `.symbol` projection makes the Hole check a Symbol/Symbol call.

Both subtype overloads return the same results for the numeric checks:
`int < num` is true. `real < int` is false.
Mixed Symbol/type calls raise `CallFailed`. They do not receive an implicit conversion.

Evidence: [Type.rsc](../../rascal/src/org/rascalmpl/library/Type.rsc), lines 214–218, defines both overloads.
The type/type overload forwards both `.symbol` fields to the Symbol/Symbol overload.
[Type.java](../../rascal/src/org/rascalmpl/library/Type.java), lines 110–114, converts both symbols and calls `isSubtypeOf`.
[Type.rsc](../../rascal/src/org/rascalmpl/library/Type.rsc), lines 325–346, documents and declares `typeOf`.
The executed commands and exact results are in the case files below.

## Setup and execution

Run from the repository root:

```sh
python3 experiments/type-subtype/run.py
```

The runner uses the existing `ReferenceProbe.class`, `rascal/target/classes`, and reference classpath file.
It does not invoke Maven or javac. It does not edit reference sources or the imported-dispatch baseline.
The runner requires Rascal revision `92135ec11c531a9d92697ba4ea158f16a496d119`.
The existing probe checks that Evaluator loads from `rascal/target/classes`.
No additional artifact hash scan runs.

The cases use one REPL session. These commands run first:

```rascal
import Type;
data TSBox[&T] = tsBox(&T item);
```

Both setup commands return `void`.
The ADT is local to the REPL. No module fixture or sibling source is required.
Run all cases in their recorded order.

- [cases.json](../../experiments/type-subtype/cases.json) contains setup commands, comparisons, and exact expectations.
- [results.json](../../experiments/type-subtype/results.json) contains the verified probe records.
- [run.py](../../experiments/type-subtype/run.py) checks exact values, errors, and available locations.
- [environment.json](../../experiments/type-subtype/environment.json) records the revision, Java version, command, and existing guard.

## Verified comparisons

The following table lists the exact values. The case file contains the full expressions.
All result collections are ordered tuples.

| Case | Comparison | Exact result |
| --- | --- | --- |
| `bool-dynamic-symbol` | Symbol equality, dynamic Symbol subtype, type/type identity | `<true,true,true>` |
| `int-num-symbol-and-type` | Symbol/Symbol and type/type | `<true,true>` |
| `real-not-int` | Symbol/Symbol and type/type | `<false,false>` |
| `list-bottom` | `list[void] < list[int]` | `true` |
| `set-covariance` | `set[int] < set[num]`, reverse | `<true,false>` |
| `map-covariance` | Widen key, widen value, reverse both | `<true,true,false>` |
| `tuple-labels` | Different labels, absent left labels | `<true,true>` |
| `adt-covariance` | `TSBox[int] < TSBox[value]`, reverse | `<true,false>` |
| `function-parameter-overlap` | Widen parameter, narrow parameter, partially overlapping tuple parameters, disjoint parameters | `<true,true,true,false>` |
| `function-result-and-arity` | Widen result, narrow result, different arity | `<true,false,false>` |
| `bound-parameter-symbol` | Parameter to bound, parameter to int, int to parameter | `<true,true,true>` |
| `invalid-integer-arguments` | `subtype(1, 2)` | `Throw`: `CallFailed([1,2])` |
| `mixed-symbol-type` | `subtype(#bool.symbol, #bool)` | `Throw`: `CallFailed` |
| `mixed-type-symbol` | `subtype(#bool, #bool.symbol)` | `Throw`: `CallFailed` |
| `reference-only-datetime` | datetime Symbol to value Symbol, datetime type to int type | `<true,false>` |
| `reference-only-constructor-symbol` | Constructor Symbol to its ADT Symbol | `true` |

The function parameter case is:

```rascal
<subtype(#int(int), #int(num)),
 subtype(#int(num), #int(int)),
 subtype(#int(tuple[int,value]), #int(tuple[value,int])),
 subtype(#int(int), #int(str))>;
```

Its third result distinguishes overlap from parameter subtyping in either direction.
Neither tuple parameter type is a subtype of the other. Their intersection is nonempty.
Do not implement this observation as ordinary function contravariance.
[Type.rsc](../../rascal/src/org/rascalmpl/library/Type.rsc), lines 40–44, documents variance in both parameter directions.

The bounded-parameter case is:

```rascal
<subtype(parameter("T", #num.symbol), #num.symbol),
 subtype(parameter("T", #num.symbol), #int.symbol),
 subtype(#int.symbol, parameter("T", #num.symbol))>;
```

All three results are true in the pinned JVM.
In particular, replacing the parameter with its numeric bound would change the second result.
This case observes one parameter and one bound. It does not establish every parameter constraint rule.

## Errors and locations

All three invalid-call cases raise the Java probe error class `Throw`.
Their Rascal exception is `CallFailed`.
The case file stores exact multiline messages, including argument values and locations.
The runner compares those messages exactly.

| Case | Location in the exact message |
| --- | --- |
| `invalid-integer-arguments` | `test:///repl/invalid-integer-arguments`, line 1, column 0 |
| `mixed-symbol-type` | `test:///repl/mixed-symbol-type`, line 1, column 0 |
| `mixed-type-symbol` | `test:///repl/mixed-type-symbol`, line 1, column 0 |

The existing probe does not expose a structured `errorLocation` for `Throw`.
No offset or region is inferred from the message.
The runner also compares complete records against the saved results on later runs.

## Reference-only and unresolved cases

The datetime and constructor cases have category `reference-only` in the case file.
Their successful JVM results do not authorize approximate runtime support.
The constructor expression is:

```rascal
subtype(\cons(#TSBox[int].symbol, "tsBox", [#int.symbol]), #TSBox[int].symbol);
```

It returns true. An unsupported constructor Symbol must remain explicit in the runtime.
This study does not require constructor Symbol conversion or datetime support.

Keyword function types, overload unions, malformed Symbol values, recursive constructor definitions,
and additional type parameter constraints are outside this study.
Structured locations for the three `Throw` cases remain unavailable through the existing harness.
No native, Wasm, browser, or complete Hole application check ran in this task.

## Files, checks, and interfaces

Changed files are limited to:

- `experiments/type-subtype/run.py` and `cases.json`.
- `experiments/type-subtype/results.json`, `observations.json`, `environment.json`, and `probe.log`.
- `docs/tasks/TYPE_SUBTYPE_REFERENCE.md`.

Executed check: `python3 experiments/type-subtype/run.py`.
The check passes 16 comparison cases and two setup commands in one JVM process.
An earlier observation process supplied the expected values. It is separate from the verification process.

Runtime interfaces and ReferenceProbe interfaces are unchanged.
Additional expected-message fields belong to the Python checker. The Java probe ignores those fields.
The coordinating agent owns runtime implementation and integration checks.

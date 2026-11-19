# Chained assignment

Date: 2026-11-19.
Status: implemented for the supported assignment targets and operators.
The user approved this checker-coverage increment.

An assignment can now use another assignment as its right operand:

```rascal
int a = 0;
int b = 0;
a = b = 3;
```

The inner assignment executes first. Its result supplies the outer assignment.
Compound and default assignments use the same order.
Return, throw, and append can also use a chained assignment as their statement operand.
The parser uses the existing statement-expression representation. No public API changes.

## Reference behavior

The comparison uses Rascal revision `92135ec11c531a9d92697ba4ea158f16a496d119`.
Source paths below are relative to its `src/org/rascalmpl/` directory:

- `library/lang/rascal/syntax/Rascal.rsc:635`: an assignment takes a statement operand.
- `semantics/dynamic/Statement.java:216`: evaluate the operand before the assignment target.
- `interpreter/AssignableEvaluator.java:101`: check the assigned runtime value against the previous declared type.
- `semantics/dynamic/Assignable.java:1000`: store and return the variable assignment result.

A subscript, field, or slice assignment returns the updated receiver.
For example, `copy = xs[0] = 9` assigns the updated list to `copy`.
It does not assign the integer `9` to `copy`.
An outer failure preserves a completed inner write.
Interruption preserves session context and completed writes under the existing interrupt rules.

Assignment remains a statement. A parenthesized assignment in a general expression remains invalid.
The pinned grammar rejects `%=` assignment. The runtime now rejects it too.
The remainder expression operator `%` remains supported.

## Checks and limits

The [comparison experiment](../experiments/chained-assignment/README.md) contains 36 JVM cases.
The same cases check native Rust and Wasm values, errors, and diagnostic ranges.
Set and map cases compare by language equality.
Additional tests check a module assignment to a constructor field and interruption during the right operand.
The extracted SDK test checks chained assignment through the browser worker in Chromium.
The complete native suite passes 555 tests. The Wasm suite passes 2,393 checks.

For one invalid parenthesized assignment, the parsers report different positions.
The JVM reports the equals sign. The shared parser reports the next digit.
The fixtures record both positions. Runtime type-error ranges match the selected JVM cases.
This increment does not implement every possible statement operand or additional assignment target.

## Checker result

The unchanged checker passes its earlier chained-assignment syntax failure at line 195.
Preparation and loading now stop at `@bootstrapParser`, at line 27 of `lang::rascalcore::check::Checker`.
The diagnostic occurs after source parsing. Its earlier line number does not indicate a regression.
Both probes use the original workspace, with 100 million interruption polls, 30 seconds, and 2 GiB address space.
See [the recorded results](../experiments/chained-assignment/checker-frontier.json).

The reference tag selects a bootstrap parser for embedded Rascal syntax.
See `semantics/dynamic/Import.java:547` and `semantics/dynamic/Expression.java:1070`.
It is not an inert documentation tag. Support requires a separate implementation step.
The checker still does not execute. Official syntax-tree compatibility and other study gaps remain open.

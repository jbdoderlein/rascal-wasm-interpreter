# Interpreter costs outside concrete pattern preparation

Date: 2026-11-18.
Status: three actual Chromium profiles of the D24 production Wasm runtime.
No interpreter optimization is implemented by this experiment.

## Result

After removing concrete pattern preparation stacks, the largest measured groups are name/import lookup and runtime type work.
Allocation, temporary object copying, and destruction occur throughout these operations.
The remaining pattern matcher, scope collector, field access, and value comparisons also have measurable costs.

The analysis uses 12 answer callbacks across three fresh browser contexts.
It selects 621 active CPU samples, representing about 658 ms of sampled execution across those callbacks.
It removes about 212 ms associated with concrete pattern/template preparation stacks.
The remaining sampled execution is about 446 ms.
The shares below use that remaining execution as their denominator.
They are not shares of the complete callback.

| Nearest recognized operation owner | Share of remaining samples |
| --- | ---: |
| Name and import lookup | 25.4% |
| Runtime type construction and checks | 17.9% |
| Ordinary pattern matching and condition evaluation | 11.7% |
| Scope collection | 8.0% |
| Field access and keyword defaults | 6.6% |
| Value comparison and collection search | 5.2% |
| Library dispatch | 4.8% |
| Argument binding and constructor work | 1.7% |
| Other evaluator work and unclassified work | 18.8% |

Each stack receives one owner label. The labels are a diagnostic attribution rule.
They are not isolated stopwatch measurements of each operation.
The analyzer selects the nearest recognized operation from the sampled leaf toward the root.
Compiler inlining can hide an owner and move its samples into a broader category.

## Name and import lookup

`resolve_name` checks qualified constructors, imported binding collisions, local bindings, and imported function alternatives.
`check_import_collision` walks scopes and gathers candidate imported bindings.
`imported_function` constructs an alternative list and a typed callable result.
Repeated imported name reads can repeat these searches and temporary allocations.

Sources:

- [Name resolution](../src/session.rs:654).
- [Import collision checks](../src/session/modules.rs:1329).
- [Imported function lookup](../src/session/modules.rs:1385).

A specific helper has a large inclusive sample footprint: `reification::schemas()` appears in 14.7 percent of remaining samples.
That percentage overlaps the owner rows. Do not add it to the table.
The function builds a fresh map containing the built-in reified type definitions and constructor fields.
Constructor lookup calls it to test whether a constructor belongs to those definitions.
This repeats work on fixed built-in definitions.

See [the table construction](../src/reification.rs:414) and [one constructor lookup path](../src/session/modules.rs:1415).
Reusing the fixed definitions is an optimization candidate.
This report does not implement it or select a general name-lookup cache.
Dynamic module reloads and binding changes still need correct lookup behavior.

## Runtime types

Module metadata sharing removes deep metadata snapshot copies.
It does not remove all construction and copying of `Type` values during evaluation.
The type enum still owns recursive type structures.

`Value::ty()` constructs runtime types. Collection types inspect their elements.
Callable types clone result and parameter types.
`Value::matches()` recursively checks collection contents and can call `ty()` for data and callable values.
Function argument/result checks, generic substitution, field reads, and binding reads use these operations.
The sampled type work also includes destruction of temporary type objects.

Sources:

- [Runtime value type construction](../src/value.rs:98).
- [Runtime value/type checks](../src/value.rs:64).
- [Function dispatch](../src/session/functions.rs:275).
- [Field reads](../src/fields.rs:187).

A representative sampled allocation stack is:

```text
call_with_keywords
  Value::matches
    Value::ty
      Type::clone
        allocator
```

The 17.9 percent owner category contains recognized type operations and their allocated children.
It is not the share of all type-related work under every possible inlined caller.
Existing subtype rules and nested uninitialized-value checks must remain correct in any optimization.

## Allocation and copying

A second view classifies only the executing leaf function:

| Executing operation | Share of remaining samples |
| --- | ---: |
| Allocation and deallocation | 25.7% |
| Copying and destruction | 14.2% |
| Comparisons | 6.7% |
| Collection internals | 6.6% |

The rest is interpreter code, checks, and other leaf operations.
These rows are a separate view of the same samples. Do not add them to the owner table.
For example, a type construction can own time that the leaf view labels as allocation.

About one third of sampled allocation/deallocation belongs to recognized type construction/check paths.
About one quarter belongs to name/import lookup paths.
Pattern handling and field/default processing are also allocation sources.
Thus, reducing the creation of temporary objects is a stronger candidate than replacing the allocator without changing object creation.
This is a profiling conclusion, not a measured optimization result.

## Other evaluation costs

The ordinary matcher handles typed bindings, conditions, and backtracking after concrete preparation is excluded.
Field processing resolves positional fields, keyword fields, and defaults.
Value equality and linear collection searches recur in the diff and application code.
Scope collection follows retained closures and removes unreachable scopes after the callback.
The earlier [phase measurement](SALIX_CALLBACK_PHASES.md) gives about 3.1 ms for scope collection in its selected callbacks.

The library dispatch group includes native library selection overhead.
The miscellaneous evaluator group includes expression/statement evaluation and generic call machinery not assigned to a narrower owner.
The sample does not justify a precise split of that remaining group into individual AST operations.

## Priorities and evidence

The user selected concrete pattern reuse as the next implementation step.
That work remains separate from this measurement.
After it, the profiles identify these candidates:

1. Avoid repeated construction of fixed built-in schema tables during lookup.
2. Reduce repeated type construction and temporary callable-signature copies.
3. Reduce repeated import/name searches while preserving binding and reload behavior.
4. Measure remaining field, matcher, comparison, and collector costs after those changes.

The earlier Callgrind result remains useful for instruction-level checks.
Its complete first answer contains 309 million instructions, including concrete preparation.
Those native instruction shares must not be presented as Wasm CPU-time shares.

- [Experiment and classification rules](../experiments/interpreter-costs/README.md).
- [CPU summary and per-run results](../experiments/interpreter-costs/summary.json).
- [Verification record](../experiments/interpreter-costs/verification.json).
- [Earlier native instruction profile](../experiments/runtime-performance/d24/profiling/callgrind-summary.json).

The source and production Wasm hashes remain equal to the D24 verification record.
The three browser runs pass all four answer changes without reported runtime errors.
No other project test, build, or profiler ran concurrently with these profiles.
The CPU sample count supports broad cost groups. It does not support exact millisecond claims for these internal operations.

## D25/D26 follow-up

The [prepared-pattern and fixed-schema changes](PATTERN_SCHEMA_PERFORMANCE.md) now implement the first selected improvements.
The measurements above describe the D24 baseline.
New profiles show a large reduction in concrete preparation and fixed-schema construction costs.
Temporary type/signature work is the largest recognized remaining owner.

## D27 follow-up

[Borrowed argument and type checks](BORROWED_TYPE_CHECKS.md) now reduce temporary call tuples, argument copies, and value-check signatures.
The selected native first answer improves by about 8 percent in the fresh comparison.
The earlier profile tables remain D24 measurements. The D27 report links the current profiles and their attribution limits.

# Salix callback phase measurements

Date: 2026-11-18.
Status: executed on the D24 production runtime through a separate instrumented Wasm build.

## Main result

Model updates, view construction, and diff calculation account for about 91 percent of the measured callback time.
The largest specific interpreter cost is repeated concrete syntax pattern preparation during the QL update.
JSON handling and the Wasm request envelope are small in this workload.

The first pass contains 12 instrumented callbacks and 12 control callbacks.
Each build runs in three fresh Chromium contexts. Each context executes the same four checkbox changes.
All normalized response patches match their control responses.
The following means describe the instrumented callbacks. They add to a mean exchange time of 55.16 ms.

| Disjoint phase | Mean | Share |
| --- | ---: | ---: |
| Model update | 22.78 ms | 41.3% |
| View construction | 13.59 ms | 24.6% |
| Diff calculation | 13.75 ms | 24.9% |
| Scope collection | 3.10 ms | 5.6% |
| Event JSON and handle decoding | 0.63 ms | 1.1% |
| Content response encoding | 0.10 ms | 0.2% |
| Other callback setup and restoration | 1.09 ms | 2.0% |
| Wasm and JavaScript request envelopes | 0.13 ms | 0.2% |

Rounding can make the shares differ slightly from 100 percent.
The control median is 53.00 ms. The instrumented median is 54.36 ms.
The instrumented range is 44.80–75.34 ms. One view-construction observation is slower than the others.
These estimates include marker overhead and run variation.
They do not include iframe transport, DOM updates, layout, or paint.

The timer boundaries follow `salix::Core::execute`, `salix::Core::render`, and `salix::Diff::diff`.
They include nested calls inside those functions.
Argument evaluation in their caller remains in the caller's phase.

## Model update: the main specific cost

In the first pass, about 19.68 ms of the 22.78 ms update phase is inside the QL application's `update` function.
The QL implementation changes an answer and then reevaluates the existing form tree to a fixed point.
Its `eval` and `evalOp` overloads use concrete syntax patterns.
See the prepared application source at `examples/spacetime-ql/dist/src/spacetime/demo/ql/App.rsc` and `Base.rsc`.

The second pass adds timers inside concrete pattern preparation:

| Nested operation | Mean per callback | Boundary entries |
| --- | ---: | ---: |
| QL application update | 20.38 ms | 1 |
| QL form evaluation | 20.03 ms | 61 on average, including overload attempts |
| Concrete pattern preparation | 18.33 ms | 66 on average |
| Concrete template preparation | 17.17 ms | 66 on average |
| Grammar restriction preparation | 7.19 ms | 67 on average |

These rows overlap. Do not add them.
The concrete pattern preparation time occurs entirely inside the model update phase.
Of the grammar restriction time, 7.06 ms occurs inside model update and 0.13 ms inside view construction.

The first checkbox requires 44 concrete pattern preparations per callback.
The third checkbox requires 88 in this sequence.
It changes a conditional part of the form. The fixed-point evaluation then performs more work.
This explains much of the difference between the faster and slower callbacks.

The current `concrete_pattern` calls `concrete_template` on each preparation.
The latter creates syntax-hole productions, prepares a grammar, and parses the pattern template.
Grammar preparation calls `prepare_nesting` to build priority and associativity restrictions.
Sources:

- [Concrete template preparation](../src/session/concrete.rs:208).
- [Concrete pattern preparation](../src/session/concrete.rs:438).
- [Grammar restriction preparation](../src/restrictions.rs:84).

The first optimization candidate is to reuse prepared concrete templates and patterns for an unchanged grammar and resolved type.
A correct reuse key must preserve dynamic grammar changes and type specialization.
This report does not select or implement a cache architecture.
It does not change the QL evaluation algorithm or its language semantics.

## View construction

`salix::Core::render` constructs the new Rascal node tree.
The first pass records about 12.58 ms inside `SpaceTime::STView`.
That includes about 3.76 ms inside the QL table view and 1.15 ms inside the graph widget view.
These are nested subsets of the 13.59 ms phase.
The graph widget timing covers Rascal data and node construction. It does not cover Cytoscape execution in JavaScript.
No call to the selected Rascal `skeletonPositions` function occurs in these callbacks.

## Diff calculation

The top-level diff takes about 13.75 ms in the first pass.
The deeper pass records 71 entries into `diff`, 51 into `diffKids`, and 102 into attribute/property map diff helpers per callback.
The deeper pass reports about 1.12 ms for attribute/property map diffing, 0.40 ms for event maps, and 0.61 ms for extra data.
These helper timings are nested inside the recursive diff.
Most diff time remains in recursive traversal and the surrounding interpreted field, condition, and patch operations.
A separate CPU profile is required to divide that residual cost between individual interpreter operations.

The current source walks corresponding child lists through `diffKids`.
The imported LCS functions receive no entries in this measurement.
Do not attribute this result to an LCS algorithm without further evidence.
See [the reference diff](../salix-core/src/main/rascal/salix/Diff.rsc:77).

## Verification and limits

Both timing passes compare all 12 instrumented patches against their matching controls.
The experiment preserves handler IDs, text, patch positions, and normal list order.
It normalizes only the existing unordered payload fields through the established comparison helper.
The analyzers check balanced markers and complete phase accounting for every callback.

The deeper pass has a control median of 55.03 ms and an instrumented median of 58.66 ms.
Its nested timing estimates contain more marker overhead than the main phase pass.
Neither pass establishes timings for every Salix application or larger trace graphs.

The production Rust source and Wasm hashes remain equal to the D24 verification record.
Reference sources remain unchanged.
No production test suite was repeated because this experiment does not change the runtime.

- [Experiment and reproduction commands](../experiments/salix-phases/README.md).
- [Main phase summary](../experiments/salix-phases/results/summary.json).
- [Deeper measurements](../experiments/salix-phases/deep-results/summary.json).
- [Verification](../experiments/salix-phases/verification.json).

## Later optimization checkpoint

The [D25/D26 report](PATTERN_SCHEMA_PERFORMANCE.md) records prepared pattern reuse and fixed-schema reuse.
The phase times above describe the earlier D24 runtime.
The final selected browser callbacks now take 25–31 ms.

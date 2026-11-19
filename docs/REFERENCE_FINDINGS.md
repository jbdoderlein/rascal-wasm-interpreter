# Reference findings

Reviewed: 2026-11-18.
Reference: Rascal `92135ec11c531a9d92697ba4ea158f16a496d119`.
These findings concern the pinned JVM interpreter. They do not establish behavior in newer releases.
The saved experiments below were executed during earlier increments.
This review does not include performance benchmarks or changes to the reference.

## Observed defects

### Callable inequality

For a function-typed binding `f`, both `f == f` and `f != f` return `true`.
For a `value` binding that contains the same callable, inequality returns `false`.
The callable implementation inherits `Result.nonEquals`, which returns `true`.
A correction must preserve the distinction between direct function equality and collection equality.
It must not replace both with one comparison operation.

Evidence: [callable observations](tasks/CALLABLE_REFERENCE.md),
[saved results](../experiments/reference/callable-results.json), and
[Result.java](../rascal/src/org/rascalmpl/interpreter/result/Result.java#L311).

### Overloaded function equality and hashing

`OverloadedFunction.equals(Object)` compares the alternatives, but the class inherits
the identity hash from `Object`. Two equal wrappers can therefore have different hashes.
The Java probe confirmed this mismatch. In that process, list membership succeeded
while set membership and map lookup failed for equivalent wrappers.
This violates the Java equality/hash contract.

A correction needs a hash consistent with candidate equality.
It also needs tests for alternative order and primary/default partitions.
Direct Rascal comparison currently uses an ordered comparison; Java equality does not.
The intended relationship between these comparisons needs review before an upstream fix.

Evidence: [Java probe results](../experiments/reference/callable-hash-results.json) and
[OverloadedFunction.java](../rascal/src/org/rascalmpl/interpreter/result/OverloadedFunction.java#L481).

### Shortest paths on an empty graph

`shortestPathPair({}, 1, 2)` and `shortestPathPair({}, 1, 1)` throw
`Java("IllegalArgumentException", "")`.
The implementation passes zero to the initial-capacity argument of `PriorityQueue`.
Using a capacity of at least one would remove this exception.
Tests must then specify the empty-graph result for equal and distinct endpoints.

Evidence: [JVM comparison cases](../experiments/source-native/cases.json),
[results](../experiments/source-native/results.json), and
[Prelude.java](../rascal/src/org/rascalmpl/library/Prelude.java#L852).

### Salix client error reporting

The pinned Salix client calls `err.text()` for every reported error.
An ordinary JavaScript Error has no `text` method.
During the first failed SpaceTime answer check, the browser reported `err.text is not a function` after the interpreter diagnostic.
This secondary error did not cause the interpreter type failure.
The successful event sequence reports no browser errors.

Source: `salix-core/src/main/rascal/salix/salix.js`, `serverError` and the `start` promise chain.
The initialization chain also continues after its first error handler returns.
A client correction could distinguish Response objects from ordinary errors and stop that chain after failure.
The project keeps the original client unchanged. The host reports native diagnostics and freezes the frame without inventing an HTTP response.

## Source-level defect candidate

Graph distances start at `10000`. Relaxation requires a strictly smaller distance.
A path with 10,000 or more edges cannot reach its last endpoint through this algorithm.
This follows from the source. A long-path JVM case has not been executed.
Use an unbounded discovery state, or a suitable infinity value with overflow protection.

Evidence: [distance initialization](../rascal/src/org/rascalmpl/library/Prelude.java#L821)
and [edge relaxation](../rascal/src/org/rascalmpl/library/Prelude.java#L875).

## Other observations that need classification

- `1+2*-3` produces `Ambiguous`; `1+2*(-3)` produces `-5`.
  Postfix relation closure overlaps with arithmetic syntax.
  This is a grammar usability issue. Selecting an arbitrary parse is not a valid correction.
  See [the comparison cases](../experiments/relation-closure/cases.json).
- `readTextValueString(#int, "1 2")` returns `12`.
  The reader removes whitespace outside strings, including inside a number.
  This can matter for input validation. It is an observed reader rule, not a confirmed contract violation.
  See [text value input](VALUE_IO.md).
- The JVM process did not finish `typeOf(shortestPathPair) is func` within 120 seconds
  after the preceding imports. There is no isolated cause or stack trace.
  Do not classify this as a confirmed reflection bug.
  See [the unresolved observation](../experiments/source-native/reference-limits.json).

## Performance candidates

The clearest source-level candidate is `shortestPathPair`.
Every edge has weight one, but the implementation uses a priority queue.
Breadth-first search can remove heap operations and the distance sentinel.
With indexed adjacency, its traversal takes O(V + E) time.
This is an algorithmic argument, not a measured speedup.

The same helper creates its queue with capacity equal to the number of edges.
A queue that grows with the discovered frontier can reduce initial allocation on dense graphs.
`buildAdjacencyListAndDistance` also puts an adjacency list into the map immediately
after `computeIfAbsent` has already stored it. That second insertion is unnecessary,
but its expected benefit is much smaller than the algorithm change.

For our Rust runtime, the native graph traversal already uses breadth-first search.
Node indexing still uses linear value searches. Thus, the complete operation does not
have an O(V + E) guarantee. A structural-value index is a future optimization candidate.
It must preserve Rascal key equality, including numeric kinds and callable values.
No index redesign is selected by this report.

## Deferred memoization

The user approved removal of `@memo=maximumSize(16)` from the prepared SpaceTime
`skeletonPositions` declaration. The sibling source remains unchanged.
The preparation report records the adaptation and source hashes.
Bounded memoization remains future performance work.
The runtime must continue to reject unsupported memo annotations elsewhere.
General memoization cannot be treated as inert because caching can suppress function effects.

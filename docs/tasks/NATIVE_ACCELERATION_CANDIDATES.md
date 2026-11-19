# Native acceleration candidates

Date: 2026-11-18.
Status: source audit before the default-sort change. Only this report changed during the audit.
The later [benchmark report](../UPSTREAM_BENCHMARKS.md) records the implemented merge sort and measured results.
The [D24 follow-up](../MODULE_METADATA.md) then implements shared module metadata.
The priorities below describe the source at the time of this audit.

The user approves Rust standard-library primitives where frequent use and measurements justify them.
This report does not select a new architecture or implement an optimization.
No runtime, reference source, dependency, generated example, or interface changed.
No test, CLI evaluation, profiler, or benchmark ran during this audit.

## Result and evidence order

The next measured callback target is module metadata copying, not a missing native collection or JSON implementation.
Most selected library operations already execute in Rust.
Default sorting and repeated linear collection searches are the strongest primitive candidates for focused measurements.
String allocation and JSON conversion are secondary candidates.
There is no measured speedup claim for these candidates.

Read the following evidence in order:

1. [Specialized profiling](../PROFILING_TOOLS.md), findings 1–3, identifies costs after D23.
2. [Performance report](../PERFORMANCE.md) separates the D23 result from the earlier baseline.
3. Current source identifies algorithm costs and repeated application calls. These observations are not timing measurements.

The recorded first answer contains 180 Samply samples.
Metadata cloning accounts for 55 samples. Metadata destruction accounts for 31 samples.
Their combined share is approximately 47.8%.
Callgrind records 700,799,936 instructions for that answer.
Metadata cloning accounts for 220,981,807 instructions. Destruction accounts for 161,331,304 instructions.
Their shares are 31.5% and 23.0%. Instruction shares are not time shares.
The Wasm event profile assigns approximately 38% of active samples to environment creation and destruction.
That profile covers four events. Do not add overlapping caller and child samples.

Sources: [native summary](../../experiments/runtime-performance/tools/native-summary.json),
[Samply summary](../../experiments/runtime-performance/tools/samply-phases-summary.json),
and [Wasm summary](../../experiments/runtime-performance/tools/wasm-metadata-summary.json).

The current [environment lookup](../../src/session/modules.rs), line 1480, clones a stored environment when module context changes.
[Function calls](../../src/session/functions.rs), line 557, use that context.
This cost can make a source function expensive even when its primitive work is small.
Replacing each application helper with Rust would conceal the shared cause and create unnecessary bindings.
Metadata sharing remains a proposal in the profiling report. Confirm its ownership and mutation design before implementation.

For startup, Massif records 960,406,367 bytes of useful live native heap at the peak.
A parser table resize branch accounts for 882,523,528 bytes, or 91.9%.
Full parsing and header reading account for approximately 75% and 23% of startup samples.
These observations support parser storage work before application primitive replacement.
Native live heap and Wasm linear memory capacity measure different quantities.

The audit checked all six source hashes in the Samply verification entry.
They match the current parser, modules, functions, values, driver, and C helper.
See [build identity](../../experiments/runtime-performance/tools/verification.json).
The earlier recursive runtime-value copy cost is a pre-D23 result. Do not present it as the current main cost.

## Current execution paths and approval boundary

[D20](../DECISIONS.md#d20-native-operations-in-source-modules) is confirmed.
[The binding specification](../SOURCE_NATIVE_BINDINGS.md) preserves ordinary source functions.
Its fixed table maps a Java declaration to a Rust operation.

The implemented path is:

1. [The declaration reader](../../src/command.rs), line 2926, reads the module, function, `javaClass`, parameters, and source locations.
2. [The binding table](../../src/standard_native.rs), line 10, selects the operation and checks its supported signature.
3. [Function declaration and dispatch](../../src/session/functions.rs), lines 180 and 453, validate the native signature and static argument match.
4. The ordinary frame binds arguments and generics. `FunctionBody::Native` invokes [the Rust body](../../src/session/native_functions.rs), line 7.
5. Ordinary result checks, scope ownership, errors, and collection remain active.

The table currently contains only `analysis::graphs::Graph::shortestPathPair`.
The supported declaration has fixed positional typed parameters with distinct names.
Keywords, varargs, and wildcard parameter names are outside this subset.
Unknown mappings fail explicitly. The runtime does not load Java classes.

There is also an older, separate native facade path.
[The native-module list](../../src/session/modules.rs), line 109, includes List, Map, Set, String, Relation, ParseTree, and JSON IO.
[Library dispatch](../../src/session/library.rs), line 59, supplies selected functions for those modules.
These facades can implement functions whose pinned definitions contain ordinary Rascal bodies.
They do not establish a general rule for replacing functions in arbitrary source modules.

Existing primitive implementation improvements do not need another choice of Rust or general FFI.
An additional supported Java declaration can use D20 within its approved scope.
Its exact signature, semantic comparisons, and unsupported cases still need specification.
A keyword-bearing declaration needs an explicit extension of the current subset.

**New architecture approval is required before general replacement of ordinary source functions.**
For example, replacing Salix `diffKids` or SpaceTime `columnLayout` cannot use the current D20 lookup unchanged.
Such a design must define declaration identity, source edits, overloads, private names, reload, retained functions, and error locations.
This audit does not propose name-only substitution or a fallback path.
A direct host event decoder also needs a separate interface decision.
[The deferred JSON note](../JSON_LIBRARY.md#possible-later-json-handler) does not approve that interface.

## Inventory and ranked primitive candidates

The priorities below concern primitive investigation. The measured metadata and parser costs retain higher application priority.

| Priority | Area | Current Rust implementation | Pinned implementation and proposed measurement |
| --- | --- | --- | --- |
| 1 | Default List/Set sorting | `ordered_elements` uses insertion sort for supported integers and strings. Comparator sorting already uses merge passes. | List's one-argument sort is Rascal source that calls a Java comparator overload. Measure reverse, ordered, and duplicate input before changing the Rust default algorithm. |
| 2 | Set/map construction and lookup | `Value::contains` and `map_find` scan vectors. Deduplication, grouping, unions, filtering, and updates repeat these searches. | Prelude uses value writers and, for list grouping, Java `HashMap`. Measure typed integer/string keys before proposing a general value index. |
| 3 | Relations and graph indexing | Relation facade, composition, projection, closure, and shortest path already execute in Rust. Several paths scan nodes or keys repeatedly. | Relation projection helpers contain source bodies. `Relation.index` and `Graph.shortestPathPair` are Java declarations. Measure grouping first. Do not port an already-native traversal again. |
| 4 | Strings | Rust uses standard substring search for `contains`, prefix, suffix, and nonempty-separator split. It also builds a scalar vector before operation selection. | Prelude mixes host string operations and code-point loops. Measure scan/allocation costs before replacing them with Rust search iterators. |
| 5 | JSON | `parseJSON` uses `serde_json::RawValue`, then Rust typed conversion. `asJSON` uses a Rust writer. Nested containers create and decode further raw values. | JSON IO declares Java functions that call `JsonValueReader` and `JsonValueWriter`. Measure repeated scanning, allocation, typed conversion, and map insertion separately. A new parser is not yet justified. |

### Sorting

Sources: [default ordering](../../src/session/library.rs), line 750,
[comparator sorting](../../src/session/collection_extras.rs), line 278,
[List signatures](../../rascal/src/org/rascalmpl/library/List.rsc), line 592,
[Set signatures](../../rascal/src/org/rascalmpl/library/Set.rsc), line 483,
and [Prelude sorting](../../rascal/src/org/rascalmpl/library/Prelude.java), lines 1592–1699.

Reverse input causes quadratic comparison work in the current default insertion loop.
That is a source-level complexity observation, not a measured latency result.
Rust slice sorting is a candidate for the supported scalar path.
Compare its result order with Rascal ordering first, especially for non-ASCII strings.
Retain arbitrary-precision integers and the declared list element type, including empty input.

Keep callback sorting separate.
Comparators can throw, call source functions, modify bindings, or request interruption.
Prelude checks reflexive comparators and uses its own sorting procedure.
A generic `sort_by` wrapper cannot directly propagate evaluator errors through an ordinary ordering result.
Do not convert an error to equality or use panic handling as the callback protocol.
Check comparator errors and invocation-sensitive behavior before changing that path.
An uninterrupted whole-slice sort also needs a bounded cancellation design.

### Lists, maps, and sets

Sources: [collection primitives](../../src/collections.rs), lines 45–205,
[key equality and lookup](../../src/value.rs), lines 279–360 and 446–462,
[list deduplication and joining](../../src/session/library.rs), lines 399–444,
and [list grouping](../../src/session/collection_extras.rs), line 156.

`size`, slices, reverse, concatenation, `toSet`, grouping, and selected higher-order helpers already use Rust.
`intercalate` is also native here. Its pinned [definition](../../rascal/src/org/rascalmpl/library/List.rsc), line 260, is a Rascal string template.
Pinned `merge` has source bodies at line 370. The current collection facade supplies Rust implementations.
Thus, “source-defined upstream” does not mean “interpreted in this runtime.”

The first indexing study should cover list-to-set conversion and repeated map lookup/grouping.
Rust `HashMap` or `HashSet` can reduce repeated searches only with a valid Rascal key model.
`Value` does not supply a general hash contract for this purpose.
Do not use display text, pointer addresses, or numeric coercion as substitute keys.
Single function keys require declaration/environment comparison. Parser and overloaded-function keys have explicit unsupported cases.
Nested unordered values need order-independent hashes consistent with collection equality.

The pinned [equality tests](../../rascal/src/org/rascalmpl/library/lang/rascal/tests/basic/Equality.rsc), lines 128–151,
distinguish numeric language equality from collection key equality.
Retain distinct numeric key kinds, right-hand map replacement, list duplicates, and immutable previous values.
Do not compare set/map output by display order.
Preserve observable iteration behavior where it determines an ordered result or an application patch sequence.

For grouping, preserve list value order and duplicate values.
`toMapUnique` must retain `MultipleKey` arguments, not only the exception name.
The [Prelude implementation](../../rascal/src/org/rascalmpl/library/Prelude.java), line 1966, appends values to lists despite nearby comments about sets.
Use implementation and comparison cases to resolve that documentation conflict.
Hash construction, collisions, equality, and result construction all need interruption checks.
A new general value index or persistent container representation needs an explicit design confirmation.

### Relations and graph operations

Sources: [Relation facade](../../src/session/relation_library.rs), line 12,
[closure and selection](../../src/session/relations.rs), lines 7 and 396,
[graph body](../../src/session/native_functions.rs), line 36,
and [pinned Relation](../../rascal/src/org/rascalmpl/library/Relation.rsc), lines 171, 335, and 399.

`Relation.index` currently groups rows through linear map lookup and set membership.
Closure already builds integer adjacency lists. Node identification still scans existing values.
Rust vectors and a queue are already appropriate primitives inside these algorithms.
Measure indexing before selecting a different traversal or a shared graph cache.

Preserve tuple arity, labels, generic field types, typed empty relations, and projection result types.
Set relations and list relations have different duplicate and order behavior.
Keep result limits and interruption in node identification, traversal, and result construction.
For shortest paths, retain endpoint inclusion, valid tie alternatives, no-path results, and the pinned empty-graph exception.
The current binding also preserves the reference distance limit of 10000 edges.
See [the accepted graph comparisons](../../experiments/source-native/cases.json) and [binding limits](../SOURCE_NATIVE_BINDINGS.md).
Do not replace graph behavior with approximate reachability.

### Strings and JSON

Sources: [string dispatch and loops](../../src/session/string_library.rs), lines 270–485,
[Prelude string operations](../../rascal/src/org/rascalmpl/library/Prelude.java), lines 3164 and 3516–3648,
[JSON decoder](../../src/session/json_library.rs), lines 175, 223, 327, and 421,
and [JSON writer](../../src/session/json_library.rs), line 452.

First consider avoiding an unnecessary `Vec<char>` for byte-safe string operations.
`findAll` currently checks scalar slices and retains overlapping matches.
Rust `match_indices` alone does not preserve overlapping matches.
Returned positions must count code points, not UTF-8 bytes.
`findAll` with an empty needle includes all scalar boundaries.
Replacement with an empty needle returns the original string in the pinned Prelude.
Java split removes trailing empty fields. Empty-separator supplementary-character split remains explicitly unsupported here.
Preserve that limit, `IndexOutOfBounds`, case tables, and the applicable whitespace rules.
Host case conversion and whitespace predicates do not all match the pinned Java rules.
Large string search, scalar collection, or standard iterator collection can delay interruption between evaluator checks.

JSON is already independent of the shared Rascal grammar parser.
The shared parser handles source and runtime grammars. Do not treat JSON acceleration as parser-engine replacement.
Rust's standard library has no JSON parser. The current decoder already uses the existing serde dependency.
Replacing `RawValue` conversion with direct typed streaming is a candidate only after measurements establish a useful cost.

Keep arbitrary-size integers, decimal precision, first-document consumption, duplicate object occurrences, null mappings, and ADT/generic conversion.
A later duplicate must not conceal an earlier type error.
Keep declared result types and error locations.
Preserve supported keyword behavior and explicit rejection of unsupported options.
The 64-level conversion limit and initial raw decoder have separate cancellation/limit considerations.
Do not replace the decoder with an untyped host-value round trip that loses numbers or duplicate fields.
Pinned evidence: [JSON signatures](../../rascal/src/org/rascalmpl/library/lang/json/IO.rsc), line 136,
[Java entry](../../rascal/src/org/rascalmpl/library/lang/json/IO.java), line 96,
and [typed reader](../../rascal/src/org/rascalmpl/library/lang/json/internal/JsonValueReader.java), lines 124, 406, and 906.
Existing comparison inputs are in [JSON cases](../../experiments/json-library/cases.json).

## Salix and SpaceTime call sites

These are source-observed repeated operations. The audit does not assign exclusive CPU shares to individual helpers.

| Source function | Work to measure | Classification and risk |
| --- | --- | --- |
| `Core._encode`, `_partial`, `_decode` | Membership, lookup, and update of handler maps | Ordinary source. Function and composite keys require the existing callable equality and retained scopes. |
| `Core.add`, stack helpers | Repeated append and slice reconstruction while rendering | Ordinary source over native collection operations. Check metadata call overhead before replacing helpers. |
| `Diff.diffKids`, `diffMap`, `diffEventMap`, `diffExtra` | Recursive tree comparison, map membership, append, and ordered patch construction | Ordinary source. Preserve alien-node behavior, handler changes, edit order, and exceptions. |
| `Node.attrs2str` | Interpolation and `intercalate` | Ordinary source calling an already-native join. A new join binding would duplicate existing work. |
| `Core.toMaps`, form-data decoder, `App.webApp` | Split, integer conversion, JSON conversion | Ordinary source adapters calling native primitives. The selected event kinds determine whether these calls execute. |
| SpaceTime `TraceCache.refresh`/`derive`, `Layout.columnLayout`/`laneLayout` | Repeated sorting, map/set access, relation selection, and reconstruction | Ordinary source. The prepared application has no active memo annotation. Native replacement and memoization are separate decisions. |

Citations:

- [Core](../../salix-core/src/main/rascal/salix/Core.rsc), lines 93–137, 170–181, 363, and 451–457.
- [Diff](../../salix-core/src/main/rascal/salix/Diff.rsc), lines 80–117, 155–195, and 220–247.
  The LCS block is commented. Its import does not establish active LCS cost.
- [Node](../../salix-core/src/main/rascal/salix/Node.rsc), line 62, and [App](../../salix-core/src/main/rascal/salix/App.rsc), line 177.
- [Prepared TraceCache](../../examples/spacetime-ql/generated/modules/spacetime/view/TraceCache.rsc), lines 98 and 172.
- [Prepared Layout](../../examples/spacetime-ql/generated/modules/spacetime/view/Layout.rsc), `raise`, `positiveChain`, `columnLayout`, and `laneLayout`.

The generated SpaceTime files are application evidence, not pinned Rascal library semantics.
Prefer improvements to common primitive work over bindings for complete Salix algorithms.
Recheck application profiles after metadata copies are removed, before selecting whole-function acceleration.

## Five focused calls for the upstream benchmark harness

These are proposals. None ran during this audit.
Use prebuilt inputs, imported modules, and retained results.
Exclude source loading, command parsing, input construction, serialization, and assertions from the primitive interval.
If the harness cannot exclude them, report the complete call interval and its included work.
Record exact source revisions, build flags, process order, and warmup policy.
Use the same inputs in native Rust, Wasm, and the pinned JVM.
Begin with a few calls. Choose repetition counts only after the first bounded run.

| Timed call | Prebuilt moderate input | Semantic checks outside timing |
| --- | --- | --- |
| `List::sort(xs)` | `list[int] xs` contains 512 descending integers, from 511 to 0 | Exact result `[0..512]`. Also check empty input, duplicates, unchanged input, and a separate string case. Compare a duplicate-heavy and ordered variant separately. |
| `List::toSet(xs)` | 1024 integers, each position `i` contains `i % 256` | Set equality with `{0..256}`, cardinality 256, and unchanged input. Check mixed numeric key kinds separately against the pinned equality tests. |
| `Relation::index(r)` | Binary integer relation with 512 rows `<i % 64, i>` for `i` in `[0..512]` | Exactly 64 keys, eight values per key. For every input row, its value belongs to the key's set. Compare complete maps by key/value semantics. Check typed empty input separately. |
| `parseJSON(#list[map[str,int]], text)` | Prebuilt JSON array with 64 objects `{"id":i,"n":i % 7}` | Result type and full value equal the prebuilt expected list. Check a large integer, duplicate-key type error, null, malformed text, and unsupported options as separate untimed cases. |
| `String::findAll(subject, "aa")` | Prebuilt string of 4096 ASCII `a` characters | Exact positions `[0..4095]`, which includes overlaps. Separately check `findAll("😀aa😀aa","aa")==[1,4]` and the empty-needle boundaries. |

These sizes bound expected work. They do not establish runtime or benchmark duration.
Use exact results rather than only lengths or checksums.
Keep failure and unsupported observations separate from successful timing rows.
For each candidate change, run cancellation checks with retained session state.
Check diagnostics and source locations with the existing test inputs.
Comparator sorting, closure, and full Salix diff can follow if profiles identify them after these measurements.

## Checks, interfaces, and unresolved work

Changed file: `docs/tasks/NATIVE_ACCELERATION_CANDIDATES.md` only.
Interfaces: none.
Commits: none.

Executed checks:

- Read project instructions, plan, decision status, source investigation, binding specification, and performance reports.
- Inspected current Rust implementation, selected Salix and prepared SpaceTime call sites, pinned declarations, and Java implementations.
- Read existing comparison inputs and selected tests. No existing pass result is claimed as a new audit run.
- Checked the six current source hashes against the Samply verification record. All six match.
- Read reference revisions: Rascal `92135ec11c531a9d92697ba4ea158f16a496d119`, Salix `3a803dfd11ede584201f43a741a9ef56b62da5c2`.
- Checked this report's relative file links after writing it.

Unresolved work:

- Primitive timings and exclusive call counts are absent. The ranking after metadata/parser work remains provisional.
- A general Rascal key hash and index ownership model remain unselected.
- Standard sorting needs reference-order and cancellation checks before use.
- A source-function replacement mechanism needs new approval. D20 alone does not supply it.
- Direct JSON event decoding and typed streaming remain separate proposals.
- The upstream benchmark harness is user-owned work. This audit does not create or modify that harness.

The coordinating contributor must review this report before selecting implementation work.

# Speed and memory exploration

Date: 2026-12-25. All numbers come from one Linux machine. Timings vary by
about 10% between runs. Outputs are compared byte by byte.

The checker workloads run `checkSavedModule` with prepared modules on a small
module (`impString`) and on a module with more constructs (`rich`). The micro
benchmarks are in `bench.rsc`. `bench.rs` runs one of its functions, and
`peak.py` reports the peak resident memory. The checker modules and the probe
program are not stored here.

## Results

"Start" is the source tree before this work. "Now" is release 0.1.21. The section
"After release 0.1.21" has the later changes. "First step" has the small changes
only. "Now" also has the changes that the user approved (D63 to D66) and the
later changes below.

| Checker workload | Start | First step | Now |
| --- | ---: | ---: | ---: |
| `rich`, Wasm, first check | 8.1 s | 6.4 s | 1.36 s |
| `rich`, Wasm, later check | 6.6 s | 4.8 s | 0.91 s |
| `rich`, Wasm memory | not recorded | 798 MiB | 140 MiB |
| `impString`, Wasm, first check | not recorded | 3.9 s | 0.91 s |
| `impString`, Wasm, later check | not recorded | 2.5 s | 0.50 s |
| `impString`, Wasm memory | not recorded | 666 MiB | 134 MiB |
| Wasm startup | not recorded | 1.4 s | 0.30 s |
| `rich`, native, full run | 10.2 s | 6.8 s | 1.25 s |
| `rich`, native peak | not recorded | 1.31 GB | 0.25 GB |

The Wasm times of "Now" are the fastest of four to six runs in Node. The
`impString` times and the startup time of "First step" were measured on a busy
machine. They can be about 15% too high.

| Micro benchmark, native | First step | Now | First step peak | Peak now |
| --- | ---: | ---: | ---: | ---: |
| 10,000 set insertions | 1143 ms | 10 ms | 104 MB | 18 MB |
| 10,000 set membership tests | 560 ms | 11 ms | 104 MB | 20 MB |
| 10,000 map updates | 665 ms | 17 ms | 104 MB | 21 MB |
| Set comprehension, 20,000 elements | 1324 ms | 13 ms | 104 MB | 22 MB |
| Relation composition | 186 ms | 75 ms | 103 MB | 18 MB |
| Loop of 1,000,000 steps | 1327 ms | 865 ms | 438 MB | 95 MB |
| Dispatch on constructors | 276 ms | 137 ms | 204 MB | 28 MB |
| `visit` that rewrites a tree | 312 ms | 163 ms | 219 MB | 47 MB |
| Parse of an 8,000 element list | 710 ms | 316 ms | 433 MB | 246 MB |

After these changes, 898 native tests, 2,985 Wasm smoke checks, and the browser
checks `test:package` and `test:loading` passed. The checker output is the same
for four modules. `tests/runtime_storage.rs` also
passes on the source tree of the first step, so it records unchanged behavior.

## After release 0.1.21

These changes are in the release after 0.1.21:

- A pattern keeps its resolved form (D67).
- Names of variables, functions, and labels are interned (D66). A scope finds a
  name by its address and knows its module scope.
- Locations in one file share the URI part. The environments of the modules
  share the datatypes.

### Comparison with the JVM

The JVM ran the packaged checker sources at the pinned Rascal revision, with a
heap limit of 2 GiB. Each engine checked four modules of 3 to 12 lines in three
new processes for each module. Each process did 12 checks. The text changed
before each check. The ranges give the medians of the four modules.

| | JVM | Native | Wasm | Wasm 0.1.21 |
| --- | ---: | ---: | ---: | ---: |
| Load and first check | 12.4 to 12.9 s | 0.6 to 0.8 s | 1.0 to 1.2 s | 1.3 to 1.7 s |
| Second check | 411 to 658 ms | 207 to 387 ms | 277 to 482 ms | 476 to 859 ms |
| Checks 8 to 12 | 297 to 482 ms | 211 to 401 ms | 268 to 479 ms | 473 to 852 ms |
| Peak process memory | 1.54 to 1.60 GB | 0.19 to 0.23 GB | 0.26 to 0.28 GB | 0.25 to 0.27 GB |

After 80 checks, one JVM process takes 454 ms for `rich` and 263 ms for
`impString`. Native takes 394 ms and 208 ms. The JVM loads the checker from
source. The Rust runtime loads prepared modules (D58). Wasm ran in Node, not in
a browser. Large modules were not measured.

The diagnostics and definitions are equal for the four modules. In `rich`, 7 of
145 type texts differ. Five have the alternatives in a different order. Two show
the conditions of a lexical in different groups. Release 0.1.21 has the same
difference. The cause is not known.

### Small programs

These are the cases of `experiments/upstream-benchmarks`, with the inputs of
2026-11-18. Times are milliseconds for one operation, on one processor core.

| Case | Native | Wasm | JVM |
| --- | ---: | ---: | ---: |
| factorial-20 | 0.014 | 0.022 | 0.047 |
| fibonacci-15 | 1.4 | 4.6 | 4.5 |
| fibonacci-20 | 15.8 | 50.4 | 21.3 |
| reverse-32 | 0.09 | 0.42 | 0.45 |
| reverse-48 | 0.15 | 0.40 | 0.37 |
| visit-count-127-nodes | 0.10 | 1.0 | 0.65 |
| visit-rewrite-and-count-511-nodes | 0.97 | 2.7 | 5.6 |
| visit-two-swaps-511-nodes | 0.92 | 1.4 | 6.0 |
| sort-descending-1000 | 0.33 | 0.55 | 69 |
| sort-descending-4000 | 0.99 | 1.5 | 103 |
| sort-ordered-4000 | 0.26 | 0.47 | 95 |
| sort-duplicates-4000 | 1.3 | 1.9 | 99 |
| shortest-chain-100 | 0.20 | 0.42 | 0.81 |
| shortest-chain-500 | 1.2 | 2.8 | 1.5 |
| shortest-chain-2000 | 15.1 | 39.1 | 5.2 |

The sort without a comparison function is native in Rust. On the JVM, it calls a
Rascal function for each comparison.

## First step

| Change | Effect |
| --- | --- |
| `loc` values share their content on copy (D23) | Checker 20% to 23% faster |
| Location equality compares the region first | Checker 10% to 12% faster |
| `l += x` grows a list in place | 30,000 appends: 7.4 s to 0.04 s |
| One shared tree for each character and literal in a parse | Parse peak 479 to 433 MB |
| `trim_span` reads only the trailing spaces | No measured change |
| An imported function clause with a constructor pattern accepts a concrete tree | Correction from reading the code. No test reproduces the error |

## Approved changes

- **Compiled grammar cache (D63).** One check compiled the Rascal grammar 312
  times. Now it compiles 14 grammars.
- **Early release of scopes (D64).**
- **Hash index in sets and maps (D65).**
- **Interned names (D66).** A value without keyword fields also allocates no map
  for them.
- **Compact maps.** Locals and keyword fields use a sorted list, not a
  `BTreeMap`. A `BTreeMap` with one entry reserves eleven entries.
- **Lookup caches.** The session keeps which import exports a name, which
  datatypes declare a constructor, and the result of an import lookup. A change
  to a module scope clears the import caches.
- **Shared descriptions.** A module that extends another module shares its
  function code, constructor descriptions, and aliases.
- **Selection by constructor name.** A function clause, a `switch` case, or a
  `visit` case with another constructor is skipped before its pattern is
  resolved. The JVM does this in `AbstractPatternDispatchedFunction` and
  `Cases.NodeCaseBlock`. An error in the pattern of a skipped case is therefore
  not reported, as in the JVM.
- **Small changes.** Matches share their binding map, `@memo` compares hashes
  first, and internal tables use a faster hash.

## Later changes

These changes do not change the behavior of a program.

- **Left-recursive lists.** The built-in grammars for modules and commands use
  left recursion for lists and characters. A right-recursive list keeps one open
  item for each element. The Rascal syntax does not change.
- **Smaller parser items.** An item uses 32-bit numbers. The parser tests a
  terminal before it stores the item, and it builds the list of expected symbols
  only for an error.
- **Memory of loops and scopes.** A loop releases its accumulation frame at its
  end. Rare scope fields are in a separate allocation. A source text that is
  ASCII has no byte table.
- **Shared types.** A copy of a type shares its nested types. The names of
  declared types are interned (D66).
- **Hash of the function syntax.** Each function kept a text of its syntax tree
  to compare functions. It was 13 of the 20 MB of prepared modules. An MD5 hash
  replaces it. The file is 0.99 MB, not 1.52 MB.
- **Module loading.** The loader computes the ancestors of a module once. It
  collects the grammar text only for a new set of grammar modules.
- **Smaller values.** Rational numbers, real numbers, and type arguments are
  behind pointers, because most values do not have them.
- **Compact integers.** An integer that fits in 64 bits needs no allocation, and
  an operation on two such integers takes a direct path. The loop of 1,000,000
  steps went from 10.7 to 8.0 billion instructions. The checker does not change.
- **Calls.** An import lookup allocates no key, and the change of a variable
  keeps the lookup caches.

| Load of one generated module, native | Before | Now | Peak before | Peak now |
| --- | ---: | ---: | ---: | ---: |
| 1,500 functions | 2342 ms | 471 ms | 1280 MB | 336 MB |
| One function with 3,000 statements | 4246 ms | 366 ms | 1928 MB | 260 MB |

## Parser prediction, not in the source tree

`parser-prediction.patch` needs a decision. The parser skips a rule that cannot
start with the next character. After a failure it parses again without
prediction, so that the error is the same. It passed the same tests.

The patch was measured again after the parser changes. The checker in Wasm shows
no gain in time or memory. The load of a large module still gains:

| Load of one generated module, native | Without | With |
| --- | ---: | ---: |
| 1,500 functions | 471 ms, 336 MB | 356 ms, 262 MB |
| One function with 3,000 statements | 366 ms, 260 MB | 304 ms, 214 MB |

A text with a syntax error is parsed twice.

## Build settings, not changed

Link-time optimization gave about 10% in native. The `mimalloc` allocator gave
about 28% with 11% more memory; it is a new dependency. These numbers come from
the first step.

In Wasm, no build setting or allocator gave a speed gain. Link-time optimization
with `wasm-opt` reduces the file from 9.09 to 7.40 MB, and from 2.41 to 2.20 MB
with gzip. It takes about three minutes.

In native, atomic reference counts take 6% to 9% of the checker time. The test
replaced the `lock` prefixes in a copy of the program. Wasm does not have this cost.

## Interrupt requests

Each evaluation step called the host to read the interrupt flag. An early
measurement showed 1.5%. After the other changes, the cost was 5% to 6% of the
checker time in Wasm. The runtime now sends one request for 32 steps.

## Prototype: fixed positions for names, not implemented

Each use of a name kept the position of its variable, or the function that the
name gave. The prototype trusted the position without a check for a new inner
declaration. It is not correct in general: one of seven compared outputs had the
same entries in a different order. The times show the possible gain of this method.

| Checker time, best of three | Current | Prototype |
| --- | ---: | ---: |
| `fmt80`, native | 17.8 s | 16.7 s |
| `fmt40`, native | 6.6 s | 6.2 s |
| `fmt80`, Wasm | 22.7 s | 21.3 s |
| `fmt40`, Wasm | 8.4 s | 8.0 s |

In the Wasm profile of the complete `lang::rascal::format::Rascal`, name lookup
takes 10.7%. The creation, filling, and release of scopes take 3.1%.

The user decided on 2026-12-25 not to implement this design. The gain is too small
for the size of the change.

## Next candidates

Small loops, 360,000 steps, after the JVM is warm:

| Loop | JVM | Native |
| --- | ---: | ---: |
| `for` with an empty body | 19 ms | 45 ms |
| `all(x <- s, x in m)` | 55 ms | 127 ms |
| `m[x]` | 87 ms | 174 ms |
| A set comprehension with a call and a field | 428 ms | 600 ms |
| `any(<_, _, t> <- r, t is c)` | 46 ms | 40 ms |

A typed value takes 128 bytes: 72 for the value and 56 for its type. Each step
moves such values. The copy of a tuple type allocates memory, and the copy of a
constructor value changes up to four reference counts. Smaller values and types
are the next candidate. The gain is not measured. The local branch
`smaller-types-wip` starts this change for types, and it does not compile yet.

## Tried without a useful gain

- Fewer copies in the pattern matcher (about 1%) and of types (0.25%), before
  the changes above.
- A temporary hash index for set and map union and difference.
- The `rlsf` and `talc` allocators in Wasm.
- A cache of the function or constructor that a name gives in a module: 8% fewer
  instructions in a call loop, but about 1% less time.
- Source spans as pairs in the prepared modules (8 ms at startup).
- A shorter check for import collisions (no measured change).

## Remaining costs

The Wasm profile of `rich` is now flat. The allocator takes about 10%. No single
function of the interpreter takes more than 3%. At startup, the read of the
prepared modules takes 0.11 s and the load of the modules takes 0.3 s.

## Found on the way

A parse tree deeper than 64 levels is rejected with "The tree conversion limit
was exceeded." An expression with about 40 operators on one level reaches it.
This is a limit, not a speed problem.

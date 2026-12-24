# Speed and memory exploration

Date: 2026-12-24. All numbers come from one Linux machine. Timings vary by
about 10% between runs. Outputs are compared byte by byte.

The checker workloads run `checkSavedModule` with prepared modules on a small
module (`impString`) and on a module with more constructs (`rich`). The micro
benchmarks are in `bench.rsc`. `bench.rs` runs one of its functions, and
`peak.py` reports the peak resident memory. The checker modules and the probe
program are not stored here.

## Results

"Start" is the source tree before this work. "First step" has the small changes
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

After these changes, 897 native tests, 2,985 Wasm smoke checks, and the browser
checks `test:package` and `test:loading` passed. The checker output is the same
for four modules. `tests/runtime_storage.rs` also
passes on the source tree of the first step, so it records unchanged behavior.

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

## Tried without a useful gain

- Fewer copies in the pattern matcher (about 1%) and of types (0.25%), before
  the changes above.
- A temporary hash index for set and map union and difference.
- The `rlsf` and `talc` allocators in Wasm.
- Fewer interrupt requests to the host (about 1.5%). The smoke tests count them.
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

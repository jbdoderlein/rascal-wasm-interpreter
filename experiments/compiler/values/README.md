# The cost of values and types

`values.py` splits a callgrind file by the operations on values and types. It gives the callers
and the counts of an operation. Make the file as in [the speed experiment](../speed/README.md).
The checker program is in [the checker experiment](../checker/README.md).

```sh
python3 experiments/compiler/values/values.py ql.out
python3 experiments/compiler/values/values.py ql.out self 40
python3 experiments/compiler/values/values.py ql.out calls '^malloc$'
python3 experiments/compiler/values/values.py ql.out owners '^malloc$'
```

A checker file includes the start and the first check. Make one file with four checks and one
with two. `FOUR.out-BASE-TWO.out` then gives the cost of two repeated checks.

The split uses the names of functions. An operation that the compiler puts into its caller
counts for the caller, and `memcpy` of the C library counts as "other".

## Results

These results are of 2026-12-28, in millions of native instructions with `opt-level=s`, LTO and
one codegen unit. An event is one event. A check is a repeated check. Kernels is one complete run.

| Program | Before | After | Change |
| --- | ---: | ---: | ---: |
| Plain QL, event | 13.17 | 11.76 | -10.7 % |
| `state-studio`, event | 36.89 | 32.55 | -11.8 % |
| Counter, event | 3.15 | 2.81 | -11.0 % |
| `Rich.rsc`, check | 2,279 | 2,099 | -7.9 % |
| `Graph.rsc`, check | 3,973 | 3,606 | -9.2 % |
| Kernels | 1,928 | 1,889 | -2.0 % |

An event of plain QL does 25 % fewer calls of `malloc`, and a check of `Rich.rsc` 6 % fewer.

The next table gives the change of each step alone, in percent. These numbers are from quick
builds, without LTO and with 64 codegen units. The cause of the small
increases (0.3 % or less) is not known.

| Step | QL | Studio | Counter | Rich | Graph | Kernels |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Share the payloads of types without parts | -1.2 | -0.9 | -1.4 | +0.3 | +0.2 | -0.6 |
| Share the parts of compound types | -1.3 | -1.6 | -2.0 | -1.5 | -2.6 | -0.5 |
| Move the operands of collection operators | -3.6 | -4.8 | -3.5 | -1.5 | -2.0 | -0.6 |
| Avoid temporary values in constructors and defaults | -3.1 | -3.1 | -2.7 | -0.5 | -0.6 | +0.2 |
| Select alternatives with less repeated work | -0.3 | -0.1 | -0.2 | -5.3 | -5.2 | -0.1 |

The first two steps are two parts of one change. Together they give 2.4 % for QL, 2.5 % for
Studio, 3.3 % for Counter, and 2.4 % for `Graph.rsc`.

Wasm `-Os` in Node.js 24, in milliseconds. An event has its median time from
`content.cjs measure`. A check is the best of four processes. The code is the size of the code
section in MB.

| Program | Time before | After | Code before | After |
| --- | ---: | ---: | ---: | ---: |
| Plain QL, event | 2.99 | 2.72 | 3.45 | 3.14 |
| `state-studio`, event | 7.78 | 7.20 | 4.41 | 3.80 |
| `Rich.rsc`, check | 429 | 398 | 23.19 | 16.67 |
| `Graph.rsc`, check | 764 | 711 | | |

A `Type` has 32 bytes in place of 56 bytes, and a `TypedValue` 104 in place of 128. The step that
does this makes the Wasm code smaller: for Counter, 2.92 MB in place of 3.13 MB. The size of
native code changes by less than 1 %.

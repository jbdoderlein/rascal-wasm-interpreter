# The cost of calls and of the selection of alternatives

This experiment has no tools of its own. Make the callgrind files as in
[the speed experiment](../speed/README.md), and split them with `speed/costs.py` and with
[`values.py`](../values/README.md). The checker program is in
[the checker experiment](../checker/README.md).

## Results

These results are of 2026-12-28, in millions of native instructions with `opt-level=s`, LTO and
one codegen unit. An event is one event. A check is a repeated check. Kernels is one complete run.

| Program | Before | After | Change |
| --- | ---: | ---: | ---: |
| Plain QL, event | 11.76 | 11.01 | -6.4 % |
| `state-studio`, event | 32.55 | 30.36 | -6.7 % |
| Counter, event | 2.81 | 2.68 | -4.5 % |
| `Rich.rsc`, check | 2,099 | 1,671 | -20.4 % |
| `Graph.rsc`, check | 3,606 | 2,830 | -21.5 % |
| Kernels | 1,889 | 1,888 | -0.1 % |

The next table gives the change of each step alone, in percent. These numbers are from quick
builds, without LTO and with 64 codegen units.

| Step | QL | Studio | Counter | Rich | Graph | Kernels |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Select from large functions with an index | -0.5 | 0.0 | 0.0 | -14.0 | -16.2 | 0.0 |
| Keep the prepared grammars of inline parses | +0.2 | 0.0 | 0.0 | -4.1 | -3.0 | 0.0 |
| Test the name of a library function first | -2.4 | -2.8 | -1.9 | -0.9 | -1.0 | -0.1 |
| Release the scope of a keyword default | -2.0 | -2.0 | -1.0 | -0.1 | -0.1 | 0.0 |

The third step also has a cheaper search for the module of the web content. Together with a
test version of the fourth step, this search gave -2.1 % for Rich and -2.2 % for Graph.

Wasm `-Os` in Node.js 24, in milliseconds. An event has its median time from
`content.cjs measure`. A check is the best of four processes.

| Program | Before | After |
| --- | ---: | ---: |
| Plain QL, event | 2.75 | 2.71 |
| `state-studio`, event | 7.18 | 6.92 |
| `Rich.rsc`, check | 400 | 339 |
| `Graph.rsc`, check | 707 | 573 |

In one of the four processes, a check with the new code was slower than before: 420 ms for
`Rich.rsc` and 775 ms for `Graph.rsc`. The cause is not known. The Wasm files become 7 KB larger.

The interpreter does 14.6 % fewer instructions for a repeated check of `Rich.rsc` and 14.9 % fewer for `Graph.rsc`.
The eight kernels together do not change. `evaluator()` alone does 1.6 % more instructions, and
the other kernels change by 0.4 % or less. The Wasm file of the interpreter has 9,258,945 bytes
in place of 9,210,357 (+0.5 %).

## What makes each cache invalid

- **The index of alternatives** (`src/session/dispatch.rs`). The address of the alternatives and
  the module of the call identify an entry. A weak reference keeps the address, and a change of
  the alternatives gives another address. A change of the declarations removes all entries. This
  occurs at the end of each command, but not at the end of a browser request. A change of the
  type tables makes one entry invalid. Two productions with the same hash are compared.
- **The prepared grammars** (`PatternCache::parsers`). The address of the definitions and an
  equal start symbol identify an entry. A weak reference keeps the address, and an entry without
  living definitions goes away. A grammar depends on no other data. The cache has at most 16
  entries.

`tests/dispatch_index.rs` and `tests/inline_parsing.rs` change these things. A test in each file
fails if the related check is removed.

## What the selection does

`collect` in TypePal has 945 alternatives in the checker. Before, each call examined all of them
and then tried 52. The index keeps the list of the possible alternatives, in the order of the
calls, for each constructor name and for each production of the first argument. A set with fewer
than five alternatives has no index. Such sets are often functions in a function, and each call
of the outer function makes a new set.

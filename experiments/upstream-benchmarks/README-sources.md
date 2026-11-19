# Original Rascal benchmark sources

This directory prepares source files for host-controlled native, Wasm, and JVM measurements.
It does not replace benchmark functions with native implementations.
The coordinating harness supplies cases, deterministic inputs, Boolean result checks, warmup, repetition, and timing.

Run these commands from the repository root:

```sh
python3 experiments/upstream-benchmarks/prepare.py
python3 experiments/upstream-benchmarks/prepare.py --check
```

The second command checks the expected output bytes without writing files.
The script checks the reference revision and each source against its pinned Git object.
It audits all 11 `.rsc` files below `rascal/test/org/rascalmpl/benchmark`.
It does not execute benchmark bodies.
It does not remove unrelated generated reports or adapter files.
It rejects unexpected `.rsc` files below `generated/modules`.
Place harness adapters outside that directory.

## Module interface

`generated/modules.json` uses the existing workspace shape:

```json
{
  "active": "benchmark:///Factorial/Core.rsc",
  "modules": [
    {"source": "benchmark:///Factorial/Core.rsc", "code": "..."}
  ]
}
```

The actual bundle contains all five modules below.
`active` is a source URI, not a declared module name.
The harness must select the active source for each case.
Each `modules` item is a `ModuleSource` record with only `source` and `code`.
The corresponding JVM file contains exactly the same UTF-8 source bytes.
Add `generated/modules` to the JVM search path.

| Declared module | Source URI suffix and JVM path | Exposed functions | Status |
| --- | --- | --- | --- |
| `Factorial::Core` | `Factorial/Core.rsc` | `int fac(int N)` | Separate extracted kernel. Existing native release probe and pinned JVM pass factorial 20. |
| `Factorial::Factorial` | `Factorial/Factorial.rsc` | All 21 original `fac` overloads | Full dispatch fixture retained. Pinned JVM passes. Native loading reports `UnsupportedSyntax` at the datetime declaration. |
| `Fibonacci::Fibonacci` | `Fibonacci/Fibonacci.rsc` | `int fib(int n)`, `bool testFibonacci()` | Original functions retained. Pinned JVM passes Fibonacci 15 and 20. |
| `Reverse::Reverse` | `Reverse/Reverse.rsc` | `list[int] rev(list[int] L)` | Original function retained. Pinned JVM passes sizes 32 and 48. Native release probe passes a three-element list. |
| `Visiting::visiting` | `Visiting/visiting.rsc` | `tuple[int,int,int] countAll(ColoredTree t)`, `ColoredTree allBlack(ColoredTree t)`, `ColoredTree swapAll(ColoredTree t)` | Original functions and datatype retained. Pinned JVM passes selected tree checks. |

Prefix each source URI suffix with `benchmark:///`.
Prefix each JVM path with `generated/modules/`.
The type `ColoredTree` retains these original constructors:

```rascal
data ColoredTree =
     leaf(int n)
     | red(ColoredTree left, ColoredTree right)
     | black(ColoredTree left, ColoredTree right)
     | green(ColoredTree left, ColoredTree right)
     ;
```

`countAll` returns counts in red, black, green order.
The full factorial fixture retains `DA` through `DJ` and constructors `A()` through `J()`.
It retains overloads for int, bool, real, str, loc, datetime, node, list, set, map, relation, and those ten datatypes.
The integer Core fixture does not measure that dispatch workload.
The user explicitly requested the separate Core fixture after the native load failure.

## Source preservation and edits

The reference revision is `92135ec11c531a9d92697ba4ea158f16a496d119`.
`catalog.json` records every upstream path, Git blob, SHA-256, byte count, license, and prepared hash.
Its edit records identify the original byte intervals and removed text.
Core also records its module-name replacement.
`generated/diffs` contains complete source diffs.
Original line numbers can change after an edit.
Native diagnostics identify the prepared source URI and prepared location.

The four original-name fixtures retain all selected function bytes.
The script removes only these harness components:

| Source | Removed components |
| --- | --- |
| Factorial | `IO`, `util::Benchmark`, and `measure` |
| Fibonacci | `IO`, `util::Benchmark`, and `measure` |
| Reverse | `IO`, `util::Math`, `util::Benchmark`, `SIZE`, `ITER`, `measure`, and `main` |
| Visiting | `IO`, `util::Math`, `util::Benchmark`, `genTree`, `work`, `warmup`, and `main` |

The random generators are harness input preparation, not replacement algorithms.
Core additionally removes the datatypes, all non-integer overloads, and the commented alternative implementation.
Core changes the module declaration to `Factorial::Core`.
Its active integer function remains byte-for-byte identical to the original recursive function.
The complete original-name factorial fixture remains available.

Factorial, Fibonacci, and Reverse contain EPL-1.0 notices.
The prepared copies retain those notices and contributor tags.
Visiting has no file-specific notice.
The repository license applies BSD-2-Clause unless a file specifies the older Eclipse license.
`generated/LICENSE.rascal` retains the complete upstream license file, including that exception.
The other audited files retain their applicable license classification in the catalog.

## Checks executed

The existing `ReferenceProbe` checks that `Evaluator` loads from `rascal/target/classes`.
The JVM checks use the prepared module hierarchy and the existing pinned dependency classpath.
The reports contain the commands, inputs, results, and JVM error locations when an error occurs.
These are correctness checks, not timing measurements.

- `generated/jvm-prepared-results.json`: 49 passing observations, including imports, all factorial overloads, Core, Fibonacci, Reverse, and Visiting.
- `generated/jvm-bubble-results.json`: five passing observations against the unchanged upstream BubbleSort source.
- `generated/native-load-results.json`: the full factorial load diagnostic, a successful Core factorial-20 check, and a successful Reverse scalar-append check.
- `generated/verification.json`: execution environment, source identities, report hashes, and preparation checks.

The native checks use an existing release executable. No rebuild occurred in this bounded task.
The report records its SHA-256. The coordinating harness must check the current native and Wasm builds.
No Wasm result or native/JVM timing comparison is claimed here.

Reverse retains the original `[int X, *int L1]` pattern and `rev(L1) + X` expression.
The JVM probes cover empty, singleton, duplicate-element, 32-element, and 48-element lists.
The existing native probe confirms scalar append for `[1,2,3]`.
The harness plans factorial 20, Fibonacci 15/20, Reverse 32/48, and deterministic trees at depths 6/8.
Depth-6 and depth-8 tree execution remains for that harness to verify.

## Excluded and unresolved workloads

| Upstream source | Finding |
| --- | --- |
| `BubbleSort/BubbleSort.rsc` | The unchanged module loads on the pinned JVM. Both `[3,2,1]` and the original descending ten-element input remain unchanged inside `bubble(...)`. The typed list pattern does not establish sorting of these flat inputs. No pattern conversion or repeated rewriting is added. |
| `Memoization/Fibonacci.rsc` | `@memo` requires memoization support. Removing it would change the benchmark. No prepared copy is produced. |
| `Visiting/ProdVersusType.rsc` | Module parsing, Rascal concrete patterns, reflective loading, and internal timing require separate investigation. |
| `CompareShortestPath.rsc` | PriorityQueue dependencies, mutable module state, and random graph preparation require separate investigation. Its unused `extractMinimum()` still iterates over `Q`, which now has type PriorityQueue. Full-source validity remains unresolved. |
| `RSF/RSFCalls.rsc` | Resource discovery, RSF input files, graph operations, and internal timing require separate verification. |
| `Matching/Sets.rsc` | Random timing and historical grammar values are combined. A source comment reports no termination for the original grammar. |
| `NestedOr.rsc` | The file is 236,205 bytes. Only its size and structure were inspected. Its body was not executed. |

These exclusions distinguish unsupported features from deferred investigation and observed reference results.
They do not claim that every excluded source fails in either interpreter.
Non-Rascal implementations, binaries, `.trm` inputs, RSF datasets, and the historical spreadsheet are not imported as executable modules.
The independent graph adapters and deterministic chains belong to the coordinating harness.

## Native library candidates

The selected functions contain no retained standard-library calls.
They therefore establish no measured standard-library primitive candidate.
Integer arithmetic, list operations, dispatch, and traversal remain interpreter operations in these original workloads.
A later library optimization requires separate measurements and semantic checks.
No benchmark body receives a native replacement in this preparation task.

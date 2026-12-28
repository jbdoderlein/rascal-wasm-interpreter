# The checker as a standalone program

This experiment compiles the pinned Rascal type checker with `compile_program` (D70, D71). The
result has no evaluator. It is not a part of the SDK.

All 82 modules compile, and no construct is rejected. The compiler keeps 1,944 of 2,533
functions. The checker sources have only the changes that `experiments/browser-checker` makes.

## Run

`scripts/package.py --checker` makes `dist/runtime/checker`. It needs a build of the pinned
Rascal in `references/rascal`.

```sh
HERE=experiments/compiler/checker
OUT=target/checker
python3 $HERE/prepare.py dist/runtime/checker $OUT
python3 $HERE/cases.py references/rascal $OUT/cases
export RASCAL_TEXTS=$PWD/$OUT/texts.txt
./scripts/compile-standalone.sh -O3 $OUT/native-O3 \
  $OUT/native/sources/CheckerProgram.rsc $OUT/native/sources
./scripts/compile-standalone.sh --application 'checkerApplication()' -Os $OUT/wasm-Os.wasm \
  $OUT/wasm/sources/CheckerApplication.rsc $OUT/wasm/sources
cargo build --locked --release --example compiler_probe
```

Compare the native program with the interpreter. Use absolute paths in the two commands:

```sh
python3 $HERE/compare.py $OUT/native $OUT/cases 12 \
  "$PWD/target/release/examples/compiler_probe $PWD/$OUT/native --time" \
  "$PWD/$OUT/native-O3 --time"
```

For Wasm, the commands are `node $PWD/$HERE/wasm.mjs $PWD/$OUT/wasm RUNTIME.wasm`, with the
interpreter and with the compiled file. `resources.py COMMAND...` gives the time and the memory
of a build. `measure.py` makes the table below.

## Inputs of the program

- **Module texts.** The native program reads a JSON file. The Wasm program gets the texts as
  the parameters of a `Content` request, and the result is the output of this request.
- **Type models** (35 MB, 188 files). The Wasm program reads them through the host from
  `project://checker-models`. A native program has no reader for `project`. In the native copy,
  `prepare.py` thus changes this location to the working directory in `BrowserChecker.rsc`.
- **Texts of library modules.** If a library module declares common keyword fields, the checker
  parses its complete text to find its name (`_getRascalModuleName` in `ModuleLocations.rsc`).
  `Content` is an example. A standalone program contains no library texts, so it stopped. The
  build variable `RASCAL_TEXTS` names the modules whose texts stay in the program. The 188
  modules with a type model add 1.2 MB, or 0.3 MB after gzip.

## Comparison

`cases.py` writes 918 cases: 28 library modules, and cases from `cases`, TypePal, and the tests of
the pinned checker. They include type errors, syntax errors, missing imports, and import
cycles. `compare.py` compares the complete JSON results. The order of an unordered part does
not count, but no result had another order. Twelve sessions do 1,038 checks, because each
session checks its first five cases three times.

These six variants had no difference from the interpreter on the same platform: linked, `-Os`,
and `-O3`, native and in Wasm.

| Result of the check | Native | Wasm |
| --- | ---: | ---: |
| No errors in the module | 526 | 526 |
| Errors in the module | 478 | 478 |
| Unavailable import | 17 | 17 |
| The checker throws an exception | 13 | |
| The checker stops with a static error | 4 | 17 |

In Wasm, an exception also ends the request, so `compare.py` counts it as a static error. The
interpreter and the compiled checker have the same errors in the last two rows:

- `lang::rascal::syntax::Rascal` exceeds the tree conversion limit.
- `ExactDoubleDataDeclarationIsNotAllowed` needs `catch` for a runtime failure that the
  interpreter does not support (`Collector.rsc:973`).
- `analysis::typepal::Solver` gives an internal error of the checker. It is not known if the JVM
  checker also gives it.

## Size and time

`measure.py` on 2026-12-27, Node.js 24. Times are in milliseconds, and each time is the best of
seven processes. The variants ran in turn, but another task used some processors of the machine.
"First" is the first check of a process, and "next" is the best of five more checks with a
changed text. The start does not include the Wasm compilation. The interpreter loads prepared
modules. The native start is the time of a process without a check.

| Variant | File, MB | gzip, MB | Wasm compilation | Start |
| --- | ---: | ---: | ---: | ---: |
| Native, interpreter | 12.5 | 4.2 | – | 617 |
| Native, linked | 43.9 | 13.0 | – | 618 |
| Native, `-Os` | 23.9 | 7.9 | – | 216 |
| Native, `-O3` | 33.2 | 10.4 | – | 195 |
| Wasm, interpreter | 9.2 | 2.5 | 37 | 913 |
| Wasm, linked | 35.7 | 8.4 | 141 | 936 |
| Wasm, `-Os` | 29.6 | 7.7 | 110 | 333 |
| Wasm, `-O3` | 34.2 | 8.7 | 135 | 344 |

MB is the maximum memory of the process (native) or the Wasm memory after the checks:

| Variant | Small first | next | `Rich` first | next | MB | `Graph` first | next | MB |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Native, interpreter | 178 | 33 | 1,055 | 427 | 304 | 1,622 | 742 | 441 |
| Native, linked | 189 | 29 | 888 | 324 | 252 | 1,199 | 564 | 337 |
| Native, `-Os` | 180 | 29 | 901 | 333 | 190 | 1,448 | 578 | 275 |
| Native, `-O3` | 169 | 26 | 808 | 292 | 197 | 1,283 | 507 | 282 |
| Wasm, interpreter | 251 | 47 | 1,259 | 616 | 106 | 1,868 | 1,069 | 134 |
| Wasm, linked | 573 | 53 | 1,210 | 478 | 103 | 1,699 | 797 | 127 |
| Wasm, `-Os` | 581 | 62 | 1,550 | 489 | 70 | 2,008 | 822 | 94 |
| Wasm, `-O3` | 635 | 69 | 1,500 | 440 | 70 | 1,957 | 735 | 94 |

- The compiled checker starts about 0.4 s (native) or 0.6 s (Wasm) faster, and it needs less memory.
- The next check of `Rich.rsc` and `Graph.rsc` needs 21 to 32 % less time without the evaluator.
  The check of the small module in Wasm is slower.
- The first check in Wasm is slower than in the interpreter, because Node.js compiles each Wasm
  function at its first call. With `node --no-wasm-lazy-compilation`, the first check of the small
  module needs 287 ms in place of 591 ms, and the compilation needs about 0.2 s more.
- For `Rich.rsc`, compilation, start, and first check together need 1,993 ms with `-Os` and
  2,209 ms in the interpreter.
- The Wasm file is three times larger after gzip. It has 23 MB of code and 6 MB of data.

| Build | Time | Memory of the process |
| --- | ---: | ---: |
| Native, `-Os` | 322 s | 3.5 GB |
| Native, `-O3` | 434 s | 4.4 GB |
| Wasm, `-Os` | 287 s | 5.5 GB |
| Wasm, `-O3` | 358 s | 6.6 GB |

Two builds ran at the same time. `compile_program` needs about 12 s of this time.

## In a browser

`browser.cjs` on 2026-12-28, Chromium, after the merge of the studies `../speed`, `../values`,
`../calls`, and `../size`. Each time is the best of five browsers, in milliseconds. The outputs
were equal. "Sum" is the Wasm compilation, the start, and the first check together. It does not
include the download.

| Variant | Start | `Small` sum | next | `Rich` sum | next | `Graph` sum | next |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Interpreter before the studies | 709 | 1,157 | 33 | 1,978 | 545 | 2,461 | 956 |
| Compiled, `-Os`, before the last three studies | 258 | 856 | 30 | 1,792 | 390 | 2,220 | 704 |
| Interpreter | 695 | 989 | 26 | 1,783 | 444 | 2,248 | 769 |
| Compiled, `-Os` | 255 | 638 | 24 | 1,379 | 309 | 1,791 | 511 |

The first two lines already contain the caches of `../speed`. The interpreter also needs
`modules.prepared` and `workspace.json`:

| Download without the type models, MB | gzip | Brotli |
| --- | ---: | ---: |
| Interpreter and its two files | 3.74 | 2.96 |
| Compiled, `-Os` | 4.55 | 2.55 |

The merged source had no difference in the 918 cases, native and Wasm. A Wasm build needs 3 min
14 s in place of about 5 min. The other sections of this file have the numbers of the first version.

## Profile

Node.js CPU profile of repeated checks of `Rich.rsc`, Wasm `-Os`:

- `rascalTModelComponent` has 83 % of the time: the solver of TypePal has 50 %, and the
  collection of facts has 28 %. The parser, the type models, and JSON have the rest.
- The functions of the generated code have only 5 % of the time themselves. The other time is
  in the runtime: 24 % for the allocation, copy, and removal of values, 13 % for calls and the
  selection between overloads, 9 % for names and scopes, 9 % for collections and hashes, 6 % for
  patterns, 5 % for types, and 5 % for the parser. The time has no single large cause.
- The profile of a first check must use `--no-wasm-lazy-compilation`. Without it, the profile
  counts the compilation of Wasm functions as the time of the calls (30 % in place of 10 %).

The compiler removes the walk through the syntax tree. It does not remove the operations on
values, so the gain is smaller than for `loops()` or `calls()`.

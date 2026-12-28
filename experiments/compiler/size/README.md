# Size of the compiled code

This experiment makes the generated Rust code and its machine code smaller. The programs keep
their behavior and their speed.

## Measure

```sh
export CARGO_PROFILE_RELEASE_STRIP=debuginfo
./scripts/compile-standalone.sh --application 'checkerApplication()' -Os /tmp/checker.wasm ...
python3 experiments/compiler/size/wasm_size.py /tmp/checker.wasm
```

The tool divides the file by section, by function group, by kind of instruction, and by called
function. The file must have its names. `../checker/README.md` gives the complete command.
`../speed/README.md` gives the count of instructions. That count has less noise than a time.

## Where the bytes were

The checker, `-Os`, 30.3 MB with names:

| Part | Before | After |
| --- | ---: | ---: |
| Generated functions and closures | 20.46 MB | 6.35 MB |
| All code | 23.19 MB | 9.10 MB |
| Data, mostly `image.bin` (4.3 MB) | 6.43 MB | 6.27 MB |

An operation returned a `Result` with a value of many words. The generated code copied the
value, tested it, and removed it again at each position. The Rust compiler also wrote the
removal of each variable for each exit of a function.

## Changes

1. An operation writes its value into a variable of the caller, and returns one word. An error
   is a pointer.
2. The arguments of a call are an array of variables, so a call needs no `Vec`.
3. `without_unread_spans` removes a position that no operation can read.
4. `Match` and `Generator` each keep their state in one variable.
5. One operation reads and tests a parameter.
6. The search for the function of a call is one operation.
7. `==` and `!=` compare ordinary values without copies.

## Results

The checker, Wasm `-Os`, with names. The time and the memory are for the complete build.

| State | MB | gzip MB | Generated MB | Build s | Processor s | GB |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Before | 30.33 | 7.89 | 20.46 | 298 | 518 | 5.5 |
| 1 and 2 | 18.11 | 5.20 | 8.25 | 233 | 445 | |
| 3 | 17.86 | 5.07 | 8.01 | 215 | 327 | 3.3 |
| 4 | 16.80 | 4.83 | 6.95 | 203 | 312 | 3.0 |
| 5 | 16.35 | 4.73 | 6.63 | 203 | 321 | 3.0 |
| 6 | 16.07 | 4.68 | 6.35 | 205 | 348 | 3.0 |
| 7 | 16.07 | 4.68 | 6.35 | 196 | 309 | 3.0 |

The machine was shared, so the build times have noise. The build with 1 and 2 used an empty
directory, so its times are too high.

Millions of instructions for one event, native `-Os`:

| State | Counter | QL | State Studio |
| --- | ---: | ---: | ---: |
| Before | 3.152 | 13.167 | 36.898 |
| 5 | 3.199 | 13.338 | 37.566 |
| 7 | 3.158 | 13.173 | 37.070 |

Applications without names, Wasm `-Os`, in MB (gzip):

| | Counter | QL | State Studio |
| --- | ---: | ---: | ---: |
| Before | 3.79 (1.24) | 4.15 (1.32) | 5.17 (1.55) |
| After | 3.41 (1.16) | 3.55 (1.19) | 3.96 (1.30) |

Times in ms, Wasm `-Os`. The first check has much noise, so its value is the median of 14
processes. The other values are the best ones. State Studio stays 1 to 2 % slower.

| | Before | After |
| --- | ---: | ---: |
| Checker, compilation of the Wasm file | 114 | 60 |
| Checker, first check of `Rich` / `Graph` | 1,653 / 2,050 | 1,505 / 1,960 |
| Checker, next check of `Rich` / `Graph` | 423 / 764 | 428 / 756 |
| Event of QL | 2.99 | 3.01 |
| Event of State Studio | 7.79 | 7.89 |

## After the merge with the smaller types

The branch `compiler-values` made a copy of a type cheap. Then the special removal of values with
`unsafe` code gave no speed and only 1.3 % of the size, so the code does not have it. Wasm `-Os`
without names, in MB (gzip):

| | Before | After |
| --- | ---: | ---: |
| Checker | 23.05 (6.15) | 15.39 (4.54) |
| Counter | 3.57 (1.19) | 3.37 (1.15) |
| QL | 3.84 (1.24) | 3.51 (1.18) |
| State Studio | 4.57 (1.42) | 3.92 (1.29) |

In Chromium, the first result of `Rich` came after 1,500 ms in place of 1,688, and of `Graph` after
1,974 in place of 2,127. The next checks were equal. The median event of State Studio needs 7.32 ms
in place of 7.18, and of QL 2.80 in place of 2.75.

## Rejected

- **Forget a variable after an operation took its value.** The code became larger
  (7.28 to 7.38 MB), and the count fell only 0.2 %.

## Rules for changes

- `without_unread_spans` has a list of operations that do not read the position. Add an
  operation only if neither it nor a function that it calls reads `current_span`.
- A `return` moves a local variable. It copies the variable if the steps of `<==>` can still
  borrow it (`lent`).
- `agree` does not find each error of the emitter. Two errors came only from
  `random_programs.py`. Use new seeds after a change of `emit.rs`.

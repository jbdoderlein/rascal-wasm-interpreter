# The speed of compiled applications

These tools measure the events of an application and split their cost by operation of the
runtime. The files of the applications are those of `../standalone/content.cjs`.

## Measure

```sh
node experiments/compiler/standalone/content.cjs build -Os WASM ql
node experiments/compiler/standalone/content.cjs record WASM REQUESTS ql

cargo run --locked --release --example compile_program -- --application 'main()' PROGRAM \
  examples/plain-ql/modules/plainql/App.rsc examples/plain-ql/modules libraries/salix/src
RUSTFLAGS="-Adead_code -Aunused_imports" RASCAL_STANDALONE=PROGRAM \
  RASCAL_COMPILED=PROGRAM/compiled.rs RASCAL_LIBRARY=PROGRAM/library.txt \
  cargo build --locked --release --features standalone \
  --manifest-path experiments/compiler/speed/native/Cargo.toml

speed REQUESTS/ql.json
valgrind --tool=callgrind --toggle-collect=measured_events --callgrind-out-file=ql.out \
  speed REQUESTS/ql.json 200
python3 experiments/compiler/speed/costs.py ql.out
```

- Use absolute paths in the variables. Without the feature `standalone`, the program uses
  the interpreter.
- `speed` stops if an answer is different from the recorded answer.
- The number of instructions of 200 events changes by less than 0.1 % between two runs. Use
  it to compare two revisions. Times change by 1 to 3 %, and sometimes by a factor of 2 when
  other programs use the machine.
- `costs.py` gives the cost of memory and of small helper functions to the operation that
  calls them. `self`, `callers`, and `callees` show the functions.
- Native code uses the allocator of the C library. Thus, measure `src/allocator.rs` only in
  Wasm, with `content.cjs measure`.

## Results

The results are in millions of native instructions for each event, on 2026-12-27, with
`opt-level=s`. Each line includes the changes of the lines above it. The gain alone is for a
program with only this change.

| Change | Plain QL | `state-studio` | Counter | Gain alone |
| --- | ---: | ---: | ---: | --- |
| Start | 18.8 | 49.3 | 6.2 | |
| Keep compiled regular expressions | 16.9 | 47.4 | 4.3 | 10, 4, 30 % |
| Keep resolved names between requests | 15.3 | 43.1 | 3.5 | 9, 9, 13 % |
| Search a datatype only if necessary | 14.4 | 38.8 | 3.4 | 5, 9, 3 % |
| Keep the meaning of type names | 13.8 | 37.0 | 3.2 | 3, 4, 2 % |
| Search for unreachable scopes after many new ones | 13.2 | 36.9 | 3.2 | needs the second change |

These changes gave less than 3 %, and the source does not contain them:

| Change | Plain QL | `state-studio` | Counter |
| --- | ---: | ---: | ---: |
| Search one character before the split of a library name | 2.1 % | 2.6 % | 1.8 % |
| Calculate literal keyword defaults without a scope | 2.4 % | 2.6 % | 2.3 % |
| Special paths for operators on strings and numbers | 0.4 % | 1.2 % | 0.2 % |

The costs before and after the changes:

| Part of the instructions | Plain QL | After | `state-studio` | After |
| --- | ---: | ---: | ---: | ---: |
| Calls | 10.8 % | 14.9 % | 10.0 % | 13.0 % |
| Search of names | 10.5 % | 7.3 % | 10.9 % | 6.9 % |
| Compilation of regular expressions | 10.1 % | 0.1 % | 3.9 % | 0.0 % |
| Pattern match | 9.7 % | 13.5 % | 5.8 % | 7.4 % |
| Field access | 9.6 % | 6.5 % | 14.0 % | 7.2 % |
| Compiled Rascal code | 9.4 % | 13.4 % | 11.2 % | 15.0 % |
| Operators and indexes | 9.3 % | 13.2 % | 14.7 % | 19.6 % |
| Search for unreachable scopes | 6.5 % | 3.2 % | 2.7 % | 2.6 % |
| Dispatch of library functions | 5.4 % | 5.9 % | 7.0 % | 7.5 % |
| Assignments | 4.6 % | 6.7 % | 4.4 % | 5.9 % |
| Type names | 4.6 % | 2.2 % | 5.4 % | 2.1 % |
| Keyword defaults | 3.8 % | 5.7 % | 4.2 % | 5.8 % |

Wasm in Node.js 24. Each number is the median of nine processes, in milliseconds. One
process gives the mean of its 200 events. The variants ran in turn. `Allocator` is the start
with only `src/allocator.rs`. The interpreter has `-O3`.

| Application | Start, `-Os` | Allocator | All, `-Os` | All, `-O3` | Interpreter | Interpreter, all |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Counter | 1.92 | 1.80 | 1.07 | 1.10 | 2.21 | 1.71 |
| Plain QL | 4.55 | 4.21 | 3.00 | 2.74 | 6.18 | 4.93 |
| `state-studio` | 10.50 | 9.59 | 7.39 | 6.64 | 16.09 | 13.32 |

- An `-Os` file becomes 0.3 to 0.4 % larger. The interpreter becomes 1.1 % larger.
- After 200 events, the memory of an application is 0.3 to 1 MB larger (4 to 6 MB in total).
- `Kernels` and `Calculator` do not change: less than 1 % more or fewer instructions, as a
  program and in the interpreter.

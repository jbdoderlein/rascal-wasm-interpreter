# Compiler from Rascal modules to Rust

The compiler (D69) reads Rascal modules and writes Rust source. A build links
this source with the interpreter. The compiler is optional. A build without
`RASCAL_COMPILED` contains only the interpreter.

## Use

```sh
cargo run --release --example compile_modules -- /tmp/modules.rs path/to/Module.rsc
RASCAL_COMPILED=/tmp/modules.rs cargo build --release
```

The input can also be a workspace file in JSON, with the field `modules`. The
tool prints the number of compiled functions, and the reasons for each
interpreted function or part. Set `VERBOSE=1` for one record for each function.

A compiled function replaces the interpreted function only if the text of the
module is identical. The tool reports the modules that the parser rejects.

## Structure

| File | Purpose |
| --- | --- |
| `src/compiler/walk.rs` | Children, names, and node numbers of the syntax tree |
| `src/compiler/emit.rs` | Translation of a function to Rust |
| `src/compiler/mod.rs` | Module tables and reports |
| `src/session/compiled.rs` | Operations that the compiled code calls |
| `build.rs` | Link of the file in `RASCAL_COMPILED` |

`handwritten.rs` is the experiment that came before the compiler. It is not built.

## Differential tests

The input is the 479 `.rsc` files in `stdlib/`, which include the upstream test
modules. The parser rejects 38 of them, as it does in the interpreter. The other
modules give 6,841 compiled functions, 2,126 with interpreted parts, and 1,101
interpreted functions. The same suites then run on a binary with and without
this code:

```sh
RASCAL_COMPILED=/tmp/stdlib.rs python3 experiments/upstream-tests/run.py \
  --baseline experiments/upstream-tests/reference-01991b1c25-basic.json
RASCAL_COMPILED=/tmp/stdlib.rs cargo test --locked --release --no-fail-fast
```

Results on 2026-12-25:

- Upstream tests: 6,512 cases in five groups. The only different records are 22
  cases in `basic/Locations`. They reach the work budget in the interpreter and
  pass in compiled code.
- Native tests: 895 of 895 pass with the compiled library.
- Rascal checker: the output is identical for `Rich.rsc` and `Graph.rsc`.

These suites found eight errors in the compiler during development: seven for
patterns in `||` and `==>`, and one for a variable that holds a function.
`inputs/Variables.rsc` contains the imported form of the last error.

## Native time

`examples/kernel_probe.rs` gives the best of five runs. The times are in
milliseconds.

| Expression | Interpreted | Compiled | Ratio |
| --- | ---: | ---: | ---: |
| `loops()` | 41.9 | 6.2 | 6.8 |
| `calls()` | 84.9 | 24.9 | 3.4 |
| `sieve()` | 6.2 | 1.8 | 3.4 |
| `comprehension()` | 8.3 | 2.5 | 3.3 |
| `evaluator()` | 21.7 | 9.7 | 2.2 |
| `build(15)` | 76.7 | 39.4 | 1.9 |
| `sorting()` | 22.6 | 16.3 | 1.4 |
| `textual()` | 88.7 | 64.5 | 1.4 |
| `rewrite()` | 19.1 | 15.5 | 1.2 |
| `visits()` | 32.5 | 26.2 | 1.2 |
| `frequencies()` | 15.3 | 14.9 | 1.0 |

`visit`, regular expressions, and an update with `?` in the target run in the
evaluator. They gain little.

The checker needs about 333 ms in place of 392 ms for `Rich.rsc`, and 597 ms in
place of 688 ms for `Graph.rsc`.

## Wasm size and time

This measurement is older than the direct call path in `Evaluator::invoke`.

| Runtime | File | gzip | First check | Second check |
| --- | ---: | ---: | ---: | ---: |
| Interpreter | 9.2 MB | 2.5 MB | 183 ms | 68 ms |
| With the compiled checker | 29.0 MB | 6.6 MB | 264 ms | 65 ms |

The compiled checker is not in the SDK, because the gain is small for its size.

## Limits

- The browser cannot compile a module. A build needs the Rust compiler.
- An edited module loses its compiled code until the next build.
- Functions with type parameters, native functions, and functions that `extend`
  changes in a way that the compiler did not assume run in the evaluator.

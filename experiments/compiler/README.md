# Compiler from Rascal modules to Rust

See `CONTINUE.md` for the state of the work and the next steps.

The compiler (D69) reads Rascal modules and writes Rust source. A build links
this source with the interpreter. The compiler is optional. A build without
`RASCAL_COMPILED` contains only the interpreter.

## Use

```sh
cargo run --release --example compile_modules -- /tmp/modules.rs path/to/Module.rsc
RASCAL_COMPILED=/tmp/modules.rs cargo build --release
```

The input can also be a workspace file in JSON, with the field `modules`. The
tool prints the number of compiled functions, and the reason for each
interpreted function. Set `VERBOSE=1` for one record for each function.

A compiled function replaces the interpreted function only if the text of the
module is identical. The tool reports the modules that the parser rejects.

## Structure

| File | Purpose |
| --- | --- |
| `src/compiler/walk.rs` | Children, names, and node numbers of the syntax tree |
| `src/compiler/emit.rs` | Translation of a function to Rust |
| `src/compiler/mod.rs` | Module tables and reports |
| `src/session/compiled.rs` | Operations that the compiled code calls |
| `build.rs` | Link of the files in `RASCAL_COMPILED` and `RASCAL_LIBRARY` |

`handwritten.rs` is the experiment that came before the compiler. It is not built.

An operation of `compiled.rs` writes its value into a variable of the caller, and returns only
success or an error. [`size`](size/README.md) gives the reason and the measured sizes.

## One executable from a program

[`standalone`](standalone/README.md) makes one executable from a module with `main`. The
executable has no evaluator, no Rascal parser, and no module loader.

## Only the library functions in use

`RASCAL_LIBRARY` names a file with one `Module::function` on each line. The build then
contains only these library functions. Without the variable, all functions stay, and the
code is the same as before.

```sh
cargo run --release --example library_functions -- Module.rsc > /tmp/functions.txt
RASCAL_LIBRARY=/tmp/functions.txt cargo build --release
```

- The module is the one that declares the function, for example `List::size` or
  `util::Math::max`. The functions of `util::Webserver` have the module `Content`.
- `runtime::parser`, `runtime::regex`, `runtime::compression`, `runtime::content`, and
  `runtime::tests` are parts of the runtime that are not library functions. A standalone
  program with `Content` values needs `runtime::content`. `ParseTree::parse`,
  `ParseTree::parser`, `ParseTree::firstAmbiguity`, `util::Reflective::parseModule`, and
  concrete syntax need `runtime::parser`.
- A call of another function gives the error `NotLinked`, which contains the name. A
  Rascal program cannot catch this error.
- `Session::library_functions` makes the names from the modules of a program. It selects
  each function of an imported module if its name occurs in the program. It never selects
  `runtime::tests`. It selects `runtime::compression` only if a text contains `compressed+`.
- `build.rs` writes the names as a constant. The macro `require!` tests this constant at
  the start of each group of functions, so the Rust compiler removes the group. The
  large groups also have a test for some functions.

`library/run.py` tests a build with the functions of the differential modules, and a
build with five functions.

## Differential tests

The input is the 479 `.rsc` files in `stdlib/`, which include the upstream test
modules. The parser rejects 38 of them, as it does in the interpreter. The other
modules give 9,954 compiled functions. The only interpreted functions are the 114
functions with a native body. The checker has 2,848 compiled functions and 111 native
functions. The same suites then run on a binary with and without
this code:

```sh
RASCAL_COMPILED=/tmp/stdlib.rs python3 experiments/upstream-tests/run.py \
  --baseline experiments/upstream-tests/reference-01991b1c25-basic.json
RASCAL_COMPILED=/tmp/stdlib.rs cargo test --locked --release --no-fail-fast
```

Results on 2026-12-27:

- Upstream tests: 6,512 cases in five groups. The only different records are
  cases in `basic/Locations`: 20 to 26, because the tests use random values. They reach
  the work budget in the interpreter and pass in compiled code.
- Native tests: 901 of 901 pass with the compiled library.
- Rascal checker: 1,038 checks of 918 cases have no difference (`checker/README.md`).

The upstream suites do not show all errors. `differential/run.py` compares the
interpreter with compiled code on 62 small modules with 2,418 commands. The
comparison includes the output and the location of each error:

```sh
python3 experiments/compiler/differential/run.py
```

These modules, the random programs, and a review found 25 causes of wrong results after
the other suites passed. All are corrected. Add a module to `differential/agree` for each
new construct.

`random_programs.py` writes modules with random functions for the same comparison. Use
another seed for each run. Half of the functions use one name for more than one variable:

```sh
python3 experiments/compiler/differential/random_programs.py target/random 1 20
python3 experiments/compiler/differential/run.py target/random
```

`suites.py` runs all other suites of this section, with and without compiled code.

## Native time

`examples/kernel_probe.rs` gives the best of five runs. The times are in
milliseconds.

| Expression | Interpreted | Compiled | Ratio |
| --- | ---: | ---: | ---: |
| `loops()` | 35.6 | 4.3 | 8.3 |
| `calls()` | 79.7 | 21.6 | 3.7 |
| `sieve()` | 5.4 | 1.5 | 3.6 |
| `comprehension()` | 6.6 | 1.9 | 3.5 |
| `frequencies()` | 13.7 | 3.9 | 3.5 |
| `visits()` | 33.1 | 10.0 | 3.3 |
| `evaluator()` | 20.7 | 8.2 | 2.5 |
| `rewrite()` | 17.9 | 8.3 | 2.2 |
| `build(15)` | 68.8 | 38.7 | 1.8 |
| `textual()` | 93.5 | 63.8 | 1.5 |
| `sorting()` | 18.8 | 15.1 | 1.2 |

Regular expressions and library functions run in the runtime. They gain little.

The checker needs 324 ms in place of 427 ms for a repeated check of `Rich.rsc`, and 564 ms in
place of 742 ms for `Graph.rsc`.

## Wasm size and time

These are results for the checker and `Rich.rsc` in Node.js 24. [The checker experiment](checker/README.md)
has the other results. The standalone program has no evaluator:

| Runtime | File | gzip | Start | First check | Next check |
| --- | ---: | ---: | ---: | ---: | ---: |
| Interpreter | 9.2 MB | 2.5 MB | 913 ms | 1,259 ms | 616 ms |
| With the compiled checker | 35.7 MB | 8.4 MB | 936 ms | 1,210 ms | 478 ms |
| Standalone checker, `-Os` | 29.6 MB | 7.7 MB | 333 ms | 1,550 ms | 489 ms |

The compiled checker is not in the SDK.

## Limits

- The browser cannot compile a module. A build needs the Rust compiler.
- An edited module loses its compiled code until the next build.
- Native functions, and functions that `extend` changes in a way that the compiler did not
  assume, run in the evaluator.
- A variable that a closure or a nested function uses lives in a runtime scope,
  because the evaluator has one variable for all iterations. Such a variable is
  slower than a Rust variable.
- A name also lives in a runtime scope if the compiler cannot find its declaration
  statically. Examples are a pattern variable that hides another variable, a second
  declaration in one scope, and a variable of a condition that a later statement reads.
- Two constructs have no translation. The evaluator then interprets the function. No module
  in `stdlib/` has them.
  - A `break`, `continue`, `fail`, or `return` in an operand of `<==>`, if an operand
    contains a pattern.
  - A `break`, `continue`, `fail`, `append`, `insert`, or `return` in an index in the target
    of an assignment.
- If the interpreter does not support a construct, the compiled code gives the same error.
- A `break` or `continue` without a target in its own function leaves the function. The
  interpreter lets a loop in the caller catch it. A compiled caller does not catch it, and
  the call gives the error `UnexpectedControlFlow`. A `return` in the default of a keyword
  parameter also leaves the caller in the interpreter, but not in compiled code.
- A condition writes the code of its solution again for each operand of `||` that contains a
  pattern. The size of the code thus doubles for each such `||` in one condition.

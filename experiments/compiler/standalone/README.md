# One executable from a program with `main`

D70 in `docs/DECISIONS.md` describes the architecture.

```sh
./scripts/compile-standalone.sh [-O3 | -Os] OUTPUT MODULE.rsc [SOURCE_DIRECTORY]...
./scripts/compile-standalone.sh --wasm [-O3 | -Os] OUTPUT.wasm MODULE.rsc [SOURCE_DIRECTORY]...
```

The executable has the output and the exit status of `rascal MODULE.rsc`. It contains no
evaluator of syntax trees, no Rascal parser, and no module loader. A construct without a
translation is an error of the compiler with its file, line, column, and reason.
`compile_program` reports all these errors and then stops without a program.

| Part | File |
| --- | --- |
| Selection of the declarations, and the errors | `src/compiler/reach.rs` |
| The stored declarations | `src/image.rs`, `src/session/standalone.rs` |
| The files of one program | `examples/compile_program.rs` |
| The executable | `examples/standalone.rs` |

`compile_program` writes three files. `compiled.rs` contains the code. `library.txt`
contains the library functions that the program can call. `image.bin` contains the scopes,
functions, data types, aliases, imports, and grammars after the load of the modules, and
the types and patterns that the compiled code uses. The program reads the image at its
start. Then it computes the initial values of the module variables and calls `main`. The
image and the program must come from the same source revision. The script guarantees this.

## Which functions stay

The runtime finds a function only by a name in the program. The analysis starts at `main`,
at all declarations that are not functions, and at the names of the built-in constructors.
A name in a retained declaration keeps each function with that name in each module. String
literals do not count.

- All data, alias, syntax, and variable declarations stay.
- All imports stay, because their order selects between overloads.
- If a removed declaration contains an error that the interpreter reports, the compiler
  reports this error and stops.

`examples/reach_probe.rs stdlib` runs 220 library programs in the interpreter before and
after the removal.

## Limits

- A program that evaluates Rascal code from text (`util::Eval`) is an error.
- If a program reads the text of a library module at run time, it stops with a message.
- If a function assigns a module variable before the initialization of that variable, the
  program stops with an internal error. The interpreter makes a local variable.
- The defaults of the built-in `Content` constructors (`title` and the formatter) have no
  compiled code. A program that reads one stops with an internal error. The compiler does
  not report this.
- These constructs have no translation: a jump out of an operand of `<==>`, if an operand
  contains a pattern, and a `return` or a `fail` in an initial value outside a function.

## Checks

```sh
python3 experiments/compiler/standalone/check.py RASCAL COMPILE_PROGRAM PATTERN...
python3 experiments/compiler/standalone/bulk.py RASCAL COMPILE_PROGRAM DIRECTORY KIND
```

`check.py` compares each program in `inputs` with `rascal`: output, error text, and exit
status. `PATTERN` is the path of an executable, with `{}` for the program name. It also
checks that the compiler rejects each marked line in `inputs/rejected`. A library function
that is not in `library.txt` gives a different result, and thus fails.

`bulk.py` makes one program from the modules of `differential` or from the nullary tests
of the `library`. It removes the lines that the compiler rejects, and compares each call.

## Size and time

`-O3` selects speed and `-Os` selects small size. The default is `-O3` for a native program
and `-Os` for Wasm. Both use LTO, one codegen unit, `strip`, and `panic=abort`. `Shapes`
uses data types, patterns, a loop, and a reducer. `Calculator` has its own syntax, so its
executable contains the grammar parser.

Sizes in MB on 2026-12-27, and in parentheses after gzip:

| Program | Native `-O3` | `-Os` | `z` | Wasm `-O3` | `-Os` | `z` |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Hello | 1.40 (0.64) | 1.14 (0.54) | 1.03 (0.48) | 1.16 (0.35) | 0.82 (0.28) | 0.67 (0.24) |
| Shapes | 1.93 (0.87) | 1.52 (0.72) | 1.36 (0.63) | 1.69 (0.51) | 1.18 (0.41) | 0.97 (0.35) |
| Calculator | 2.62 (1.17) | 2.05 (0.96) | 1.83 (0.84) | 2.38 (0.74) | 1.68 (0.59) | 1.39 (0.51) |
| Kernels | 2.93 (1.20) | 2.37 (0.99) | 2.19 (0.89) | 2.55 (0.77) | 1.85 (0.62) | 1.60 (0.55) |

`Hello` with the evaluator was 6.79 MB native and 6.40 MB in Wasm, with `-O3`.

Times in milliseconds from the start to the end. Each number is the best of two series, and
the variants ran in turn. The Wasm times are without the compilation of the module, which
needs less than 1 ms in Node.js. Differences of less than 1 ms are not significant.

| Program | `rascal` | Native `-O3` | `-Os` | `z` | Wasm `-O3` | `-Os` | `z` |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Hello | 4.6 | 1.0 | 0.9 | 0.8 | 0.2 | 0.2 | 0.3 |
| Shapes | 9.4 | 1.0 | 1.2 | 0.7 | 0.5 | 0.4 | 0.6 |
| Calculator | 11.5 | 1.5 | 1.5 | 1.8 | 1.4 | 1.3 | 1.9 |
| Kernels | 227 | 97 | 127 | 165 | 128 | 152 | 217 |

`-Os` is `opt-level=s` of the Rust compiler. The column `z` shows `opt-level=z`. In Wasm, `z`
is 11 to 14 % smaller after gzip, but `Kernels` needs 43 % more time than with `s`. With `s`,
it needs 19 % more time than with `-O3`.

```sh
python3 experiments/compiler/standalone/measure.py PROGRAMS OUTPUT
python3 experiments/compiler/standalone/times.py RASCAL OUTPUT PROGRAM...
```

`PROGRAMS` contains one output directory of `compile_program` for each program.

# One executable from a program with `main`

D70 in `docs/DECISIONS.md` describes the architecture.

```sh
./scripts/compile-standalone.sh OUTPUT MODULE.rsc [SOURCE_DIRECTORY]...
./scripts/compile-standalone.sh --wasm OUTPUT.wasm MODULE.rsc [SOURCE_DIRECTORY]...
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

Sizes are in MB, on 2026-12-27. The default of the script is LTO, one codegen unit, `strip`,
and `panic=abort`. `z` is `CARGO_PROFILE_RELEASE_OPT_LEVEL=z`. `Shapes` uses data types,
patterns, a loop, and a reducer. `Calculator` has its own syntax, so its executable
contains the grammar parser.

| Program | Native | gzip | Native, `z` | gzip | Wasm | gzip | Wasm, `z` | gzip |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Hello | 1.40 | 0.64 | 1.03 | 0.48 | 1.16 | 0.35 | 0.67 | 0.24 |
| Shapes | 1.93 | 0.87 | 1.36 | 0.63 | 1.69 | 0.51 | 0.97 | 0.35 |
| Calculator | 2.62 | 1.17 | 1.83 | 0.84 | 2.38 | 0.74 | 1.39 | 0.51 |
| Kernels | 2.93 | 1.20 | 2.19 | 0.89 | 2.55 | 0.77 | 1.60 | 0.55 |

`Hello` with the evaluator was 6.79 MB native and 6.40 MB in Wasm.

The next table has the time from the start to the end in milliseconds. Each number is the
best of two series, and the variants ran in turn. The Wasm times are without the compilation
of the module, which needs less than 1 ms in Node.js. Other programs used the machine, so
differences of a few milliseconds are not significant.

| Program | `rascal` | Native | Native, `z` | Wasm | Wasm, `z` |
| --- | ---: | ---: | ---: | ---: | ---: |
| Hello | 5.2 | 0.8 | 0.9 | 0.3 | 0.4 |
| Shapes | 9.1 | 0.9 | 0.9 | 0.6 | 0.6 |
| Calculator | 12.9 | 1.9 | 2.3 | 1.5 | 2.3 |
| Kernels | 244 | 101 | 175 | 130 | 278 |

```sh
python3 experiments/compiler/standalone/measure.py PROGRAMS OUTPUT
python3 experiments/compiler/standalone/times.py RASCAL OUTPUT PROGRAM...
```

`PROGRAMS` contains one output directory of `compile_program` for each program.

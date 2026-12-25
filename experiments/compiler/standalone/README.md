# One executable from a program with `main`

This is a prototype. Its architecture needs a decision of the user.

```sh
./scripts/compile-standalone.sh OUTPUT MODULE.rsc [SOURCE_DIRECTORY]...
./scripts/compile-standalone.sh --wasm OUTPUT.wasm MODULE.rsc [SOURCE_DIRECTORY]...
```

`src/compiler/reach.rs` selects the declarations, `examples/standalone.rs` runs the
program, and `build.rs` removes the library texts. The executable still contains the
evaluator. `compile_program` prints each construct that needs it.

## Which functions stay

The evaluator finds a function only by a name in the syntax tree. The analysis starts at
`main`, at all declarations that are not functions, and at the names of the built-in
constructors. A name in a retained declaration keeps each function with that name in each
module. String literals do not count.

- All data, alias, syntax, and variable declarations stay.
- All imports stay, because their order selects between overloads. A module without
  other declarations loses its text.
- If a removed declaration contains an error that the interpreter reports, the compiler
  reports this error and stops.
- If the program reads the text of a library module at run time, the executable stops with
  a message. The build includes only the Rascal grammar, if the program needs it.

| Program | Functions that stay |
| --- | ---: |
| `inputs/Overloads.rsc` with `Graph` | 23 of 69 |
| `inputs/Calculator.rsc` | 8 of 10 |
| 220 library modules, one half of the nullary tests | 5,121 of 11,809 |
| Rascal checker | 1,943 of 2,532 |

`examples/reach_probe.rs stdlib` runs the 220 library programs before and after the
removal. The 3,166 calls give the same output, except for two modules with random values
(`basic/IO` and `util/Monitor`). `check.py` compares executables with `rascal`: output,
error text, and exit status.

## Size and time on 2026-12-25

The program is `Hello.rsc`. Each row includes the changes of the rows before it, but
`opt-level=s` and `opt-level=z` are alternatives. Sizes are in MB. The time is the best
of 20 processes, or of 10 instances in Node.js. Other programs used the machine, so
differences of a few milliseconds are not significant.

| Variant | Native | gzip | ms | Wasm | gzip | ms |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| `rascal`, and the browser runtime | 12.49 | 4.24 | 4.9 | 9.18 | 2.47 | |
| Program, complete library | 12.51 | 4.22 | 4.8 | 9.16 | 2.46 | 5.6 |
| Only the necessary texts | 10.24 | 3.72 | 9.5 | 6.85 | 1.96 | 10.5 |
| `strip` | 8.68 | 3.40 | 6.0 | 6.28 | 1.85 | 5.7 |
| LTO, one codegen unit | 7.78 | 3.22 | 6.2 | 6.40 | 1.91 | 5.9 |
| `panic=abort` (default of the script) | 6.79 | 2.77 | 4.9 | 6.40 | 1.90 | 6.0 |
| `opt-level=s` | 5.06 | 2.17 | 4.4 | 4.41 | 1.48 | 4.6 |
| `opt-level=z` | 4.70 | 1.96 | 4.3 | 3.82 | 1.31 | 5.2 |
| No Rascal parser | 6.39 | 2.68 | 1.2 | 6.05 | 1.86 | 0.6 |
| No Rascal parser, `z` | 4.56 | 1.92 | 1.2 | 3.75 | 1.30 | 0.7 |
| Also no optional parts | 5.59 | 2.33 | 0.8 | 5.22 | 1.60 | 1.1 |
| Also no optional parts, `z` | 3.99 | 1.66 | 1.2 | 3.24 | 1.11 | 0.8 |

`variants.py` makes the last four variants. The optional parts are JSON, `ValueIO`,
`Content`, compressed files, and random tests. The linker cannot remove them, because
the runtime selects a library function by a string.

`Kernels.rsc` needs 239 ms in `rascal`, 120 ms in the executable, and 189 ms with
`opt-level=z`. In Wasm, it needs 178 ms, and 297 ms with `opt-level=z`.

## An executable without the evaluator

A copy of the source replaced the evaluator functions with a panic. It is not in the
repository. The sizes are lower bounds: rows 2 to 4 do not register data types, syntax,
or module variables. `Hello` ran in all rows. From `Kernels`, only `loops()` ran, in rows
2 to 4. All its compiled functions are in the file.

| Variant, no Rascal parser | Hello, native | Hello, Wasm (gzip) | Kernels, native | Kernels, Wasm (gzip) |
| --- | ---: | ---: | ---: | ---: |
| 1. No evaluation of syntax trees | 5.52 | 5.14 (1.56) | 6.17 | 5.82 (1.75) |
| 2. Also no module loading | 3.93 | 3.51 (1.11) | 4.61 | 4.22 (1.31) |
| 3. Also only the library functions in use | 0.95 | 0.70 (0.21) | 2.58 | 2.20 (0.65) |
| 4. As 3, with the parser for user syntax | 1.84 | 1.59 (0.49) | 3.48 | 3.09 (0.93) |
| 3 with `opt-level=z` | 0.75 | 0.41 (0.15) | 1.96 | 1.38 (0.47) |
| 4 with `opt-level=z` | 1.46 | 1.03 (0.37) | 2.64 | 1.97 (0.68) |

The functions that evaluate syntax trees need about 0.9 MB. The largest parts are the selection of library
functions by a string, and the loading of syntax trees.

53 of the 220 library programs have no interpreted part in the library functions that
stay. This number does not include the initial values of module variables and the defaults
of keyword parameters, which the evaluator always computes at this time.

## Measure

```sh
python3 experiments/compiler/standalone/variants.py . /tmp/no-parser /tmp/no-parts
python3 experiments/compiler/standalone/measure.py . PROGRAMS OUTPUT \
  /tmp/no-parser "no Rascal parser" /tmp/no-parts "no optional parts"
```

`PROGRAMS` contains one output directory of `examples/compile_program.rs` for each program.

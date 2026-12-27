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

@TABLE@

```sh
python3 experiments/compiler/standalone/measure.py PROGRAMS OUTPUT
```

`PROGRAMS` contains one output directory of `compile_program` for each program.

# One executable from a program with `main`

D70 in `docs/DECISIONS.md` describes the architecture.

```sh
./scripts/compile-standalone.sh [-O1 | -O3 | -Os] OUTPUT MODULE.rsc [SOURCE_DIRECTORY]...
./scripts/compile-standalone.sh --wasm [-O1 | -O3 | -Os] OUTPUT.wasm MODULE.rsc [SOURCE_DIRECTORY]...
./scripts/compile-standalone.sh --application EXPRESSION [-O1 | -O3 | -Os] OUTPUT.wasm MODULE.rsc [SOURCE_DIRECTORY]...
```

The third form makes a [Salix application](#salix-applications) for the browser host.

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
| The entry module of an application | `src/application.rs` |
| The exports of an application | `src/wasm.rs` |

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
  The build variable `RASCAL_TEXTS` can keep selected texts for an
  [experiment](../checker/README.md).
- If a function assigns a module variable before the initialization of that variable, the
  program stops with an internal error. The interpreter makes a local variable.
- If an extending module declares the name of a local variable, the function finds this name
  at run time. The function is then slower.
- These constructs have no translation:
  - a jump out of an operand of `<==>`, if an operand contains a pattern;
  - a jump out of the target of an assignment or out of an expression in a string pattern;
  - a `return` or a `fail` in an initial value outside a function.

## Salix applications

D71 in `docs/DECISIONS.md` describes the architecture. For example:

```sh
./scripts/compile-standalone.sh --application 'counterWebApp()' counter.wasm \
  libraries/salix/src/salix/demo/basic/Counter.rsc libraries/salix/src
```

`EXPRESSION` makes the `Content` value in the context of `MODULE.rsc`. The file replaces the
interpreter file of the browser host. It contains the runtime, the library, the application,
and the grammars. Project files and assets stay separate. The build uses the feature
`browser-salix`.

**Entry module.** The compiler makes a small module that imports the module and declares a
function with the expression. If the expression contains a name that the module does not
declare, the entry module also has the imports of the module. These errors stop the build
with exit status 1. The source `application:///expression` shows the position in the expression:

- a syntax error, or an input that is not one expression;
- a call of a function that does not exist, or that is private in the module;
- a call of a function whose result cannot be `Content`.

Other errors in the expression, for example an incorrect argument, occur at the start.

**Exports.** `memory`, `repl_input_resize`, `repl_output_ptr`, `repl_evaluate`,
`content_request`, and `resource_result_resize`. The requests, the answers, and the imports
are those of the interpreter. There is no `module_prepare`, `module_load_prepared`, or
`repl_reset`.

**Start.** `repl_evaluate` accepts only the compiled expression. White space around it and a
semicolon after it have no effect. Another expression gives the diagnostic
`UnsupportedOperation`, and a request with a `workspace` gives `UnsupportedFeature`. The
current application then continues.

- The first start initializes the module variables. Then it computes the expression.
- A second start computes the expression again, as in the interpreter. It makes a new
  application with a new handle. The old handle expires. Module variables keep their values.
- After an error in an initial value, the next start initializes all modules again.
- After an error in the expression, module variables keep their values, and an earlier
  application continues.

**Differences from the interpreter**

- Locations have the `file://` paths of the build machine. The interpreter in a browser gives
  the URLs of the modules. An error message of a public application thus shows these paths.
- If the expression gives a value that is not `Content`, and the compiler cannot find this,
  the start gives a diagnostic. The interpreter gives the value without a preview.
- The answer to a start has `null` for `module`.
- An interrupt during the start has the location of the running code. The interpreter can
  also stop in its parser.
- If the expression uses names of the module and names of its imports, a function of an
  import can be an alternative for a function of the module with the same name. In the
  interpreter, the function of the module comes first.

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

`content.cjs` compares applications with the interpreter in Node.js. Each request goes to the
two programs, and the JSON answers must be equal, with the locations and the project files
that the program reads. The requests are: starts, documents, 60 events with values, messages
in parts, invalid requests, interrupts, errors, and `dispose`. `Notes.rsc` reads project
files, exceeds the stack limit, and has an event without an end.

```sh
cargo build --locked --release --features browser-salix --target wasm32-unknown-unknown --lib
node experiments/compiler/standalone/content.cjs build -Os DIRECTORY [CASE]...
node experiments/compiler/standalone/content.cjs compare INTERPRETER.wasm DIRECTORY [CASE]...
node experiments/compiler/standalone/content.cjs measure INTERPRETER.wasm DIRECTORY... [-- CASE...]
```

On 2026-12-27, all 19 cases gave equal answers with `-Os`. The cases are Counter, plain QL,
`Notes.rsc` (four expressions), and 13 more applications from `libraries/salix`. The compiler
accepted each application in `salix/demo`. `alien/Prototype.rsc` contains no application. With `-O3`,
Counter, plain QL, and `Notes.rsc` were equal. `STUDIO=DIRECTORY` adds the application
`state-studio`, which was also equal with the two options.

- `Trees` stops at its first document in the two programs, because it reads a `cwd` folder.
- `compare` accepts a different location for an interrupt, because it depends on the time.
- This check does not use a browser.

## Size and time

`-O1` is a [quick build](#quick-build) for development. `-O3` selects speed and `-Os` selects small size. The default is `-O3` for a native program
and `-Os` for Wasm. Both use LTO, one codegen unit, `strip`, and `panic=abort`. `Shapes`
uses data types, patterns, a loop, and a reducer. `Calculator` has its own syntax, so its
executable contains the grammar parser.

Sizes in MB on 2026-12-27, and in parentheses after gzip:

| Program | Native `-O3` | `-Os` | `z` | Wasm `-O3` | `-Os` | `z` |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Hello | 1.39 (0.63) | 1.14 (0.54) | 1.02 (0.48) | 1.15 (0.35) | 0.82 (0.28) | 0.67 (0.24) |
| Shapes | 1.92 (0.87) | 1.52 (0.72) | 1.36 (0.63) | 1.69 (0.51) | 1.18 (0.41) | 0.97 (0.35) |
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

### Quick build

`-O1` uses many codegen units, no link-time optimization, and the incremental mode of Cargo. The
behavior of the program is the same. These are results for plain QL in Wasm:

| | `-Os` | `-O1` |
| --- | ---: | ---: |
| First build of the program, without the build of the compiler | 57 s | 28 s |
| Build after an edit of one function | 57 s | 7 to 9 s |
| File, gzip | 1.33 MB | 1.40 MB |
| Start | 29 ms | 34 ms |
| One event | 4.3 ms | 5.7 ms |

With `-O1`, one event is not faster than in the interpreter (5.8 ms). Use `-Os` or `-O3` for a
release. `-O1` uses level 3 of the Rust compiler, because level 1 makes a larger and slower
file in the same time.

### Applications

Node.js 24, `content.cjs measure`, on 2026-12-27. Each time is the best of five processes, in
milliseconds. `event` is the median of 200 events. The slowest event
is usually the first one. The interpreter has `-O3` and no link-time optimization, as in the
released package. Its start does not include the HTTP requests for the modules, which only
the interpreter needs.

| Application | Variant | MB | gzip | Compile | Start | `/` | `init` | Event | Max |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Counter | Interpreter | 9.21 | 2.51 | 16.3 | 405 | 12.8 | 9.9 | 1.8 | 6.4 |
| Counter | `-Os` | 3.77 | 1.26 | 9.8 | 19.5 | 13.0 | 13.1 | 1.7 | 5.9 |
| Counter | `-O3` | 4.55 | 1.38 | 11.1 | 24.5 | 16.3 | 14.3 | 2.0 | 6.2 |
| Plain QL | Interpreter | 9.21 | 2.51 | 18.1 | 459 | 21.7 | 13.9 | 5.8 | 10.8 |
| Plain QL | `-Os` | 4.14 | 1.33 | 10.3 | 29.2 | 26.0 | 14.0 | 4.3 | 8.4 |
| Plain QL | `-O3` | 5.02 | 1.47 | 11.9 | 36.3 | 30.6 | 15.6 | 3.5 | 9.4 |
| `Notes.rsc` | Interpreter | 9.21 | 2.51 | 16.2 | 418 | 14.4 | 12.9 | 3.2 | 9.5 |
| `Notes.rsc` | `-Os` | 3.87 | 1.28 | 9.1 | 22.0 | 15.4 | 14.8 | 2.5 | 8.7 |
| `Notes.rsc` | `-O3` | 4.67 | 1.40 | 10.0 | 27.4 | 18.3 | 16.2 | 2.0 | 9.3 |
| `state-studio` | Interpreter | 9.21 | 2.51 | 16.0 | 748 | 53.5 | 42.3 | 15.6 | 37.7 |
| `state-studio` | `-Os` | 5.15 | 1.58 | 11.1 | 23.9 | 68.2 | 29.3 | 10.1 | 23.5 |
| `state-studio` | `-O3` | 6.23 | 1.75 | 14.4 | 28.6 | 77.7 | 30.8 | 8.8 | 23.5 |

- The start is 16 to 31 times faster with `-Os`. V8 compiles each function at its first use.
  This is probably a large part of the start and of the first requests.
- The first document of `state-studio` is slower than in the interpreter. The probable
  cause is that the interpreter already executed the same functions of the runtime.
- One event is 1.1 to 1.5 times faster with `-Os`, and `-O3` is not always faster than `-Os`.

The table and the profile below are older than the changes in [`../speed`](../speed/README.md),
which make one event 1.4 to 1.8 times faster.

A profile of the 200 events with `-Os` shows why the gain for one event is small. The
compiler removes only the walk over syntax trees. The operations of the runtime stay:

| Part of the time | Plain QL | Counter |
| --- | ---: | ---: |
| Compiled Rascal functions, without their calls | 6 % | 5 % |
| Memory: allocate, copy, and release values and types | 19 % | 14 % |
| Compilation of regular expressions | 8 % | 20 % |
| Collection of unused scopes after each request | 4 % | 3 % |
| Resolution of pattern names | 3 % | 4 % |
| Other operations: calls, names, types, fields, operators | 59 % | 53 % |

Each request compiles regular expressions of `webApp` in `salix::App` again.

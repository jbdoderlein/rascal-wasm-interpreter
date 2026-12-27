# Continue the compiler work

State on 2026-12-27. Read this file first in a new session or on a new machine. Update it
when the state changes, and delete it when the work is complete.

Read also `AGENTS.md`, decisions D69 and D70 in `docs/DECISIONS.md`, and `README.md` in this
directory. They contain the approved design and the rules.

## What the user wants

1. An optional compiler next to the interpreter. The interpreter must keep its behavior,
   speed, and size.
2. Linked mode: compiled modules run in the interpreter.
3. Standalone mode: one small executable or Wasm file from a program, without the evaluator.
   A construct without a translation is a compile error with its location.
4. `-O3` and `-Os`, as in gcc. The default is `-O3` for native and `-Os` for Wasm.
5. Next target: a Salix application as one small and fast Wasm file.

The user wants several agents to work in parallel, and short reports. Each agent gets its own
worktree and its own files. Review the work of an agent before the merge.

## Branches

| Branch | Content | State |
| --- | --- | --- |
| `main` | Interpreter, and the first compiler version | Released state, not changed by this work |
| `compiler` | Closures, library selection, random tests, suites | All suites passed at the last merge (`a8e4817`) |
| `compiler-closures` | All remaining constructs compile | Not reviewed, not merged |
| `compiler-standalone` | Standalone programs without the evaluator | Not reviewed, not merged |

`compiler-closures` contains `compiler` up to `92b142e`. `compiler-standalone` contains
`compiler` up to `a8e4817`.

## Next steps

### 1. Finish and merge `compiler-closures`

- `./scripts/check.sh` passes.
- The comparison with its 56 modules passed: 2,340 commands, 0 differences. In the reports,
  only native functions stay interpreted (library: 114, checker: 111).
- Run `suites.py` to the end. The last run was stopped.
- Run new seeds of `random_programs.py`.
- Review the changes in `src/compiler/emit.rs` and `src/session/compiled.rs`, and merge.
- Update the numbers in `README.md` of this directory.

### 2. Finish and merge `compiler-standalone`

- Merge `compiler` into it, after step 1. Expect conflicts in `emit.rs` and `compiled.rs`.
- Possible error, not confirmed: the defaults of the built-in `Content` constructors (`title`
  and the formatter) have no compiled code. A program that reads one possibly compiles and
  then stops with an internal error. This breaks the rule in D70. Build such a program. Then
  compile these defaults, or report a compile error. A Salix application uses `Content`.
- Run `check.py` and `bulk.py` (see `standalone/README.md` on that branch), the native tests,
  and `suites.py`. Make sure that the normal `rascal` binary keeps its size and speed.
- Review and merge.

Sizes in MB, from `standalone/README.md` on that branch:

| Program | Native `-O3` | Native `-Os` | Wasm `-O3` | Wasm `-Os` |
| --- | ---: | ---: | ---: | ---: |
| Hello | 1.40 | 1.14 | 1.16 | 0.82 |
| Shapes | 1.93 | 1.52 | 1.69 | 1.18 |
| Calculator, with its own syntax | 2.62 | 2.05 | 2.38 | 1.68 |
| Kernels | 2.93 | 2.37 | 2.55 | 1.85 |

### 3. Compile a Salix application

The example is `state-studio`: 923 lines, entry `statestudio::App` with the expression
`studioWebApp()`. With `compiler` at `a8e4817`, 127 of its 128 functions compile, and 738 of
741 functions of `libraries/salix`. The constructs of step 1 should cover the others.

- The program has no `main`. The browser calls the entry once, keeps the `Content` value with
  its callback, and then sends requests. See `content_request` in `src/wasm.rs` and `browser/`.
- Proposal, not confirmed by the user: keep the JavaScript host, and replace only the Wasm file.
  Record the design in `docs/DECISIONS.md` and ask the user before the implementation.
- Project files (`readFile` of a `project://` location) and the CSS must stay available.
- The application has its own syntax. It thus contains the grammar parser.
- Measure the file size, the load time, and the time of one event, interpreted and compiled.
  The interpreter file in the current package is 8.8 MB.
- Catch: the build needs the Rust compiler. The Maven plugin must call it.

### 4. Later

- Browser tests before the next SDK release. They did not run in this work.
- Measure the Wasm size and time of the compiled checker again.

## Prepare a machine

```sh
git clone https://github.com/jbdoderlein/rascal-wasm-interpreter.git
cd rascal-wasm-interpreter
git worktree add ../rascal-wasm-compiler compiler
git worktree add ../rascal-wasm-compiler-closures compiler-closures
git worktree add ../rascal-wasm-compiler-standalone compiler-standalone
rustup target add wasm32-unknown-unknown
```

The work used Rust 1.89.0, Node.js 24, and Python 3.

These inputs are not in the repository:

- **The checker files** for `suites.py` (37 MB): copy `dist/runtime/checker` from the old
  machine. `python3 scripts/package.py --checker` can also make them, but it needs a build of
  Rascal in `references/rascal`. An older version is sufficient, because `suites.py` prepares
  the modules again.
- **`state-studio`**: it is not a Git repository. Copy the directory.

The Maven plugin is on branch `maven-plugin`. It is not merged. Its entry D69 in
`docs/DECISIONS.md` has the same number as the compiler decision. Give it a new number in the
merge.

## Memory

One `rustc` needs about 8.5 GB for the compiled library. Several of them at the same time
stopped a machine with 32 GB. Start each build and each suite with `heavy.sh`, also in agents:

```sh
experiments/compiler/heavy.sh python3 experiments/compiler/suites.py CHECKER_DIRECTORY
```

On a larger machine, set `RASCAL_BUILD_MEMORY`, for example to `48G`. Use about 10 modules for
each run of `random_programs.py`. A random program can run for a very long time. `run.py`
stops it after 300 seconds.

## Test files that change

Test runs rewrite `experiments/module-sequences/wasm-terminal.json` and
`experiments/spacetime-dsls/message-native-results.json`. Do not commit them.

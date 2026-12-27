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
| `compiler` | All constructs, library selection, random tests, suites | All suites except the checker passed at the last merge (`caf8c28`) |
| `compiler-standalone` | Standalone programs without the evaluator | Not reviewed, not merged |

## Next steps

### 1. Compare the checker again

`compiler-closures` is reviewed and merged. The random programs, the upstream tests, and a
review found eleven errors in it. All are corrected, or are in the limits in `README.md`. The
checker comparison of `suites.py` did not run after this, because its files were not on the
machine.

### 2. Finish and merge `compiler-standalone`

- Merge `compiler` into it. Its agent resolved the first conflicts in `emit.rs`.
- The defaults of the built-in `Content` constructors (`title` and the formatter) had no
  compiled code, and a program that read one stopped. Commit `c3dcda7` corrects this. Review
  it.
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
- The user confirmed the design on 2026-12-27. See D71 in `docs/DECISIONS.md`.
- Without `state-studio`, use `examples/plain-ql/modules/plainql/App.rsc`. It has reference
  answers in `experiments/plain-ql`.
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

`heavy.sh` needs a systemd user session. Without one, start the commands directly, and limit
the number of library builds. On a larger machine, set `RASCAL_BUILD_MEMORY`, for example to `48G`. Use about 10 modules for
each run of `random_programs.py`. A random program can run for a very long time. `run.py`
stops it after 300 seconds.

## Test files that change

Test runs rewrite `experiments/module-sequences/wasm-terminal.json` and
`experiments/spacetime-dsls/message-native-results.json`. Do not commit them.

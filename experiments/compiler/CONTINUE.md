# Continue the compiler work

State on 2026-12-27. Read this file first in a new session or on a new machine. Update it
when the state changes, and delete it when the work is complete.

Read also `AGENTS.md`, decisions D69, D70, and D71 in `docs/DECISIONS.md`, and `README.md` in this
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
| `compiler` | All constructs, library selection, random tests, suites, standalone programs, compiled Salix applications, Maven plugin | All work branches are reviewed and merged |

## Next steps

### 1. The compiled checker

The pinned Rascal checker compiles as a standalone program, native and Wasm. The comparison has
918 cases and 1,038 checks. Linked and standalone programs had no difference from the
interpreter. A check of the merged source with `-O1` and 160 of these cases also had none.
`checker/README.md` has the commands, the numbers, and the profile.

- Repeated checks of large modules need 21 to 32 % less time. The start is faster.
- The download is two times larger after gzip. The first check is slower, but the start is faster.
  Together, the first result comes 9 to 26 % sooner in Chromium (`checker/README.md`).
- The runtime uses most of the time, mainly to copy and remove values. The generated code uses
  only 5 %.

The checker is not a part of the SDK. The user must decide D73 first.

### 2. Standalone programs

`compiler-standalone` is reviewed and merged. `standalone/README.md` has the checks, the sizes,
and the limits. The review also ran eight modules of `random_programs.py` (seeds 7501 and 7502)
as standalone programs: 1,917 calls, 0 differences. Only a compiled Salix application can read
`project://` files.

### 3. Compiled Salix applications

D71 is implemented: `compile-standalone.sh --application`, the browser host, and the option
`compiled` of the Maven plugin (`docs/MAVEN_PLUGIN.md`). `standalone/README.md` has the checks,
the numbers, and the differences from the interpreter.

After the last merge, all 901 native tests passed. The Maven plugin built its example and
`state-studio` in compiled mode. The example passed `tests/maven-plugin.cjs` in Chromium. A
temporary script did the same 13 actions in `state-studio` with the interpreter and with the
compiled file. The 14 DOM states, one CSS colour, and the page errors (none) were equal. It
used a local server without delay:

| `state-studio` in Chromium, median | Interpreter | Compiled, `-Os` |
| --- | ---: | ---: |
| Wasm file after gzip, MB | 2.48 | 1.55 |
| Page load, ms | 1,996 | 948 |
| Text change until the last DOM change, ms | 59 | 45 |
| Other events, ms | 52 | 35 |

Open points:

- **Scope of the expression.** The entry module imports the application module. An expression
  that uses a private function is thus an error, and an import can compete with a function of
  the module. An entry function in a copy of the application module is exact and simpler. It
  changes D71, so the user must confirm it.
- **Time of one event.** Caches for regular expressions, resolved names, and type names make an
  event 1.3 to 1.75 times faster than before (`speed/README.md`). The other costs are divided
  over many operations. The next large step is to fix the called function when the image loads.
- **Allocator.** The branch `compiler-allocator` makes events 6 to 9 % faster, with `unsafe`
  code. The user must decide.
- Errors of a published application show the `file://` paths of the build machine.

### 4. Current studies

`compiler-speed` (caches) and `compiler-values` (types that share their parts, fewer copies of
values) are reviewed and merged. `speed/README.md` and `values/README.md` have the numbers.
After each merge, all parts of `suites.py` passed, new random programs had no difference, and
the 20 applications of `content.cjs compare` had none. In 24 upstream records (`Locations.rsc`), the
interpreter reaches the step limit and the compiled code passes. Seven applications also had none in a long
run of up to 1,500 events against the interpreter from before the two changes.

These studies are open:

- `compiler-size`: smaller generated code, for faster builds and smaller files.
- `compiler-calls`: faster calls, and a faster selection between alternatives of a function.

### 5. Later

- Browser tests before the next SDK release. On 2026-12-28, `npm test` (3,027 checks) and all browser
  tests passed in Chromium after the merge of the caches. After the merge of the values study,
  only the Maven tests ran again, and they passed. Firefox did not run.

## Prepare a machine

```sh
git clone https://github.com/jbdoderlein/rascal-wasm-interpreter.git
cd rascal-wasm-interpreter
git switch compiler
rustup target add wasm32-unknown-unknown
```

The work used Rust 1.89.0, Node.js 24, and Python 3.

These inputs are not in the repository:

- **The checker files** for `suites.py` (37 MB): copy `dist/runtime/checker` from the old
  machine. `python3 scripts/package.py --checker` can also make them, but it needs a build of
  Rascal in `references/rascal`. An older version is sufficient, because `suites.py` prepares
  the modules again.
- **`state-studio`**: it is a separate repository.

The Maven plugin is in `maven-plugin/`. Its decision is D72 in `docs/DECISIONS.md`.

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

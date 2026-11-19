# Module reference fixtures

These files record 11 ordered observations from the pinned Rascal JVM interpreter.
Reference revision: `92135ec11c531a9d92697ba4ea158f16a496d119`.

`ModuleBasics.rsc` checks initialization order, aliases, an ADT, qualified calls, mutual recursion, library calls, and visibility.
`module-cases.json` contains the commands. `module-results.json` contains the raw JVM results.
All 11 recorded expectations pass.

The Wasm check supplies the fixture as an editor module instead of executing the first explicit import command.
The other commands execute in their recorded order.
The separate reload checks test the approved editor behavior. They do not claim JVM reload equivalence.

The source copies in the interpreter repository are under `experiments/reference/`.
Its `ide-module-environment.json` records the source hashes, Java version, and pinned revision.

# Experiments and recorded comparisons

Normal native and Wasm builds use the owned `stdlib/` sources.
Optional Salix sources and assets are in `libraries/salix/`.
Shared Wasm fixtures are in `tests/wasm/fixtures/`.
These builds do not require a JVM or reference checkout.

## Optional reference checkouts

Old JVM comparison tools require separate, detached Git checkouts:

| Checkout | Pinned revision |
| --- | --- |
| `references/rascal` | `92135ec11c531a9d92697ba4ea158f16a496d119` |
| `references/salix-core` | `3a803dfd11ede584201f43a741a9ef56b62da5c2` |

Run this command from the repository root to fetch both checkouts:

```sh
python3 scripts/fetch-references.py
```

Pass `rascal` or `salix-core` to fetch only that reference.
The command requires Git and network access. It does not initialize submodules or build Java classes.
It accepts an existing checkout only if its origin, revision, detached HEAD, and clean status match.
It refuses other existing paths and does not reset or remove them.
Ignored build output does not make a checkout dirty.
The command checks existing destinations before it fetches missing checkouts.

JVM tools require Java, Maven, and Maven dependencies in addition to these sources.
Compile the reference before executing a comparison tool.
For example, these commands build the evaluator and the common probe without executing comparisons:

```sh
mkdir -p experiments/reference/build
mvn -B -f references/rascal/pom.xml \
  -Drascal.compile.skip -Drascal.tutor.skip -DskipTests -Dlicense.skip=true \
  compile dependency:build-classpath \
  -Dmdep.outputFile="$PWD/experiments/reference/build/classpath.txt"
javac --release 11 \
  -cp "references/rascal/target/classes:$(cat experiments/reference/build/classpath.txt)" \
  -d experiments/reference/build experiments/reference/ReferenceProbe.java
```

`experiments/reference/run.py` also builds the reference, then executes its comparison cases and writes results.
Some experiment runners require additional probe classes or resources described in their local README files.
SpaceTime studies can still require the original sibling SpaceTime checkout and its recorded revision.
The fetch command does not fetch SpaceTime or BetterOCaml.

## Historical records and current paths

Existing README commands, result JSON, manifests, source URIs, and hash records describe the original runs.
Those runs used the former root `rascal/` and `salix-core/` submodules and the former BetterRascal directory.
Preserve those records as evidence. Do not rewrite their paths to imply that the recorded runs used the new layout.

Executable Python and Java tools now use `references/rascal/` and `references/salix-core/` for JVM comparisons.
Native fixture generators use `stdlib/` and `libraries/salix/src/` where the owned source is available.
Upstream benchmark extraction and the Git-based inventory still require the optional Rascal reference.
Their snapshot provenance retains the original upstream paths and revisions.
Virtual Rascal source URIs remain unchanged.

Many runners write results or generated fixtures when executed.
Read each runner before execution. Use a separate worktree if you must preserve the current recorded outputs.
Moving executable paths does not establish a new JVM comparison result.

## Packaging path checks

The packaging update changes only executable Python and Java paths, this README, and the explicit fetch command.
No historical result JSON, snapshot manifest, or virtual source URI is changed by this update.
The fetch refusal checks use temporary local Git repositories and require no network.
No large JVM comparison is part of the packaging path audit.

# Pinned JVM resource-read cases

Run from the repository root:

```sh
python3 experiments/project-resources/reference/run.py
```

The 28 cases use the existing pinned `rascal/target/classes` and dependency classpath.
The script compiles only `ResourceReadProbe.java` in this directory.
It does not rebuild or edit the reference.

Read the [study report](../../../docs/tasks/RESOURCE_READ_REFERENCE.md) for values, source evidence, checks, and coverage limits.
`cases.json` contains fixed expectations. `results.json` contains actual values and exact diagnostic locations.
`environment.json` contains commands, hashes, fixture bytes, revision, and reference worktree status.
`jvm.json` records class origin and the default charset.
`build/probe.log` records the final JVM output.

The fixture resolver maps only `project://resource-reference/` to `fixtures/` during this process.
It is a study fixture, not a production resource provider.

# Native operations in source modules

Status: confirmed and implemented on 2026-11-17.

## Original blocker

The SpaceTime source group passed relation closure, then stopped at this declaration
in `analysis::graphs::Graph` at line 210:

```rascal
@javaClass{org.rascalmpl.library.Prelude}
public java list[&T] shortestPathPair(Graph[&T] G, &T From, &T To);
```

`Graph.rsc` also defines its `Graph` alias and ordinary Rascal functions.
Keep those declarations and execute their source through the interpreter.
The existing Relation and ValueIO facades remain as currently documented.

## Binding path

1. Parse the selected native function declaration and its `javaClass` tag.
   Keep the original source and locations.
2. Use a fixed internal table to match the module name, function name, class tag,
   and supported signature to a Rust operation.
   Start with `analysis::graphs::Graph::shortestPathPair` only.
   Reject an unknown mapping or unsupported signature explicitly.
3. Represent the accepted declaration as a regular interpreter function with a native body.
   Retain its declared result, typed parameters, defining scope, and source syntax.
   Use the existing argument binding, generic substitution, return checks, and collector.
4. Invoke the selected Rust operation from that function body with its bound arguments.
   Native operations check interruption and return existing typed values or execution errors.
   Do not construct or evaluate Rascal source to perform the call.

The first subset accepts fixed positional typed parameters with distinct names.
Wildcard parameter names, keyword declarations, and varargs remain unsupported.
Validate the declaration during the existing module preparation and initialization sequence,
before its module globals execute. Failed loading keeps the last valid module group
and blocks the new command under the existing reload contract.

## Scope

The table identifies known standard-library operations supplied by the Rust runtime.
The class tag is source metadata used to select that operation.
No Java class is loaded. No external code, plugin, host callback, or Wasm module is loaded.
General FFI remains future work.

No public session API, worker message, Wasm export, new value owner, resource backend,
or browser permission is added.
The existing module loader still supplies source on demand.
Unknown native declarations remain unsupported; they do not become dummy functions.

## Acceptance checks

- Import the original `Graph.rsc` with its alias and ordinary source functions.
- Compare `shortestPathPair` with the pinned Prelude for unique paths, cycles,
  self paths, missing endpoints, no path, and empty input.
  Record reference failures explicitly. Do not replace them with approximate results.
- Check typed and first-class calls, generic result types, and source locations.
- Check unknown class tags, unknown mappings, and incorrect signatures.
- Check failed reload, retained functions, reset, interruption, and collection.
- Run the SpaceTime source group and record its next actual failure.

This addition uses the module function binding confirmed in D20.

## Implementation and results

The original `Graph.rsc` now loads from the bundled standard-library source.
Its aliases and ordinary Rascal functions are retained.
`FunctionBody::Native` selects the fixed Rust operation while the normal function frame
binds parameters, resolves generics, checks the return type, and retains the defining scope.
The declaration's class tag, source syntax, and locations remain part of source processing.
The existing documentation-tag subset now also accepts `benefits` and `pitfalls`, as used by Graph.

Native declarations require a complete static signature match before invocation, as the pinned `JavaFunction` does.
A graph declared as `value` cannot select this native signature.
Failed ordinary function dispatch now throws `CallFailed` with its evaluated argument list;
this also permits the native call failure to be caught by the normal Rascal pattern.

The graph primitive uses directed unweighted shortest paths and the existing collection equality.
Its result includes both endpoints. Missing paths return an empty list.
For a nonempty graph, equal endpoints return a singleton path, even if that endpoint is absent from the graph.
The pinned empty-graph failure is preserved as `Java("IllegalArgumentException","")`.
This is a Rascal exception value. No JVM executes the call.
Only the two-field Java exception constructor is added to the selected RuntimeException schema.

When several shortest paths exist, either implementation can choose a path through unordered graph edges.
The comparison checks membership in the valid shortest paths rather than one fixed tie choice.
The primitive preserves Prelude's initial distance limit: a path with 10000 or more edges is not relaxed.
The runtime also limits input to 100000 edges and checks interruption during indexing and traversal.
No persistent native state or cache is added.

The [comparison cases](../experiments/source-native/cases.json) contain 27 pinned JVM observations.
Native Rust and production Wasm pass these cases.
They include ordinary Graph source functions, its alias, qualified and first-class calls,
argument type checks, paths, cycles, missing endpoints, ties, and empty-graph errors.
Additional tests check failed reload before module globals, invalid mappings and signatures,
retained functions and wrappers after reload, reset, generic parameter renaming, and interruption.

A separate JVM function-type inspection probe exceeded 120 seconds without a result.
It is recorded in [reference-limits.json](../experiments/source-native/reference-limits.json),
separately from passing observations. Native-function type reflection is outside the verified comparison scope.

The next actual SpaceTime failure is `@memo=maximumSize(16)` in `spacetime::view::Layout`.
Memoization remains unsupported. Do not discard that annotation to claim application support.
General FFI, file resources, and trusted browser widgets remain separate work.

Commands:

```sh
python3 experiments/source-native/run.py
cargo test --release --test source_native
bash scripts/build-repl.sh --features browser-salix
node experiments/source-native/wasm.cjs
```

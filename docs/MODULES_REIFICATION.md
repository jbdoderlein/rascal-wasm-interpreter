# Module dependencies and type reification

Implemented: 2026-11-09. [Decision D13](DECISIONS.md#d13-workspace-module-dependencies) records the approved workspace behavior.
This increment adds local source dependencies and reification for the current runtime types.
It does not make the complete Salix framework executable.
This report records D13. The later [traversal increment](TRAVERSAL.md) adds map generators, accumulating statements, and current-value visit.

## Editor modules

Each open BetterRascal tab supplies one module source.
Names come from module declarations. Filenames do not determine semantic module names.
The active module and its imports form the loaded group.
An explicit REPL import can add another open module and its dependencies.
Unreachable editor files can contain incomplete source without blocking the active module.

Create a tab with this module:

```rascal
module Example::Values

data Message = number(int n);
int answer() = 42;
```

Create a second tab and keep it active:

```rascal
module Main
import Example::Values;
int twice() = answer() * 2;
```

Enter `twice();` in the REPL. The result is `84`.
Edit the dependency to return `10`. The next `twice();` returns `20`.
Enter `import Example::Values;` to access its exports directly from the REPL.

Unchanged source keeps initialized globals. A changed reachable source rebuilds the loaded group before the command.
A dependency shared by several imports initializes once per rebuild.
Dependencies initialize before their importers. Cycles permit calls after their functions are declared.
An initializer cannot call a function that the cycle has not declared yet.
A failed or interrupted rebuild keeps the last valid group and blocks the command.
Completed initialization output remains in the response.
Unrelated REPL bindings remain available. Retained callbacks keep their original dependency scopes and globals.

## Import semantics

Ordinary imports expose direct public functions and variables. They do not re-export imported bindings.
Functions are public by default. Globals are private by default.
The pinned JVM permits qualified access to private functions and globals through a directly imported module.
The runtime follows that observed behavior. Unqualified private access remains unavailable.

Direct imports supply unqualified type names. Indirect imports do not supply unqualified type names.
Qualified type names can refer to modules already loaded in the group.
Imported function clauses with different argument types form one overload set.
Candidate-order ties between imported clauses with identical argument types are explicitly unsupported.
Conflicting imported variables or constructor bindings also report an unsupported operation.

A module can add constructors to an imported ADT.
The type keeps Rascal's nominal name. Its available definitions depend on the importing context.
For example, an empty base ADT has fewer reified definitions than a module that imports two extensions.
A callback from the base module retains the base definitions.

These observations follow [the pinned reference report](tasks/MODULE_REIFICATION_REFERENCE.md).
The report separates source behavior from the approved workspace reload policy.
The workspace policy keeps failed candidates unpublished. It does not reproduce the JVM shell's printed-error recovery behavior.

## Type values

The runtime supports these forms:

- `#T` and `type[T]` for current scalar, container, function, alias, and ADT types.
- Generic, recursive, and mutually recursive ADT definitions.
- Map and tuple field labels.
- `symbol` and `definitions` fields.
- `type(symbol, definitions)` reconstruction for supported symbols.
- Typed matching, equality, sets, and map keys containing type values.

```rascal
alias Numbers = list[int];
type[list[int]] t = #Numbers;
t == #list[int];
type(t.symbol, t.definitions) == t;
type[int] bound := type(#int.symbol, ());
#Message(str).definitions == #Message.definitions;
```

All four Boolean expressions return `true` when `Message` is visible.
The reconstruction expression has static type `type[value]`. Its dynamic type reflects the represented symbol.
This distinction permits a typed pattern to return `false` when the represented type does not match.
Aliases use their resolved types. `#Numbers` equals `#list[int]`.
Generic ADT roots contain concrete arguments. Their definitions use the open declaration.
Definition maps and alternative sets compare structurally, without display-order requirements.
Constructor defaults are not evaluated during reification.

`import Type;` supplies the built-in Symbol, Production, and related constructors.
This is a selected native binding. It does not execute the complete upstream Type module.
The special `type(...)` expression does not require that import.
The pinned structural pattern `type(s,d)` returns `false` for the checked specialized type values.
Use `type[T] value := expression` for typed matching.

Use unqualified built-in Symbol constructors after `import Type;`.
Qualified Type-library calls remain outside this binding.
Current limits include unsupported numeric kinds, user grammar types, constructor type symbols, overloaded function type symbols, and function keyword types.
Reification of more than one constructor keyword field remains unsupported because its reference ordering needs further checks.
Type-value field updates report `UnsupportedOperation`. Reconstruction retains its input definition map but does not install module declarations.
General `typeCast`, JSON decoding, grammar parsing, traversal, and complete Type library support remain separate work.

## Transport and ownership

The Wasm request uses this shape:

```json
{
  "source": "repl:///command/1",
  "code": "twice();",
  "workspace": {
    "active": "workspace:///Main.rsc",
    "modules": [
      {"source": "workspace:///Main.rsc", "code": "module Main import Values; int twice()=answer()*2;"},
      {"source": "workspace:///Values.rsc", "code": "module Values int answer()=42;"}
    ]
  }
}
```

The old single-module request field is removed.
Native callers supply `ModuleSource { source, code }` records to `evaluate_workspace_with_interrupt`.
The response retains the optional `module: {name, reloaded}` status.
Ordinary command requests without a workspace remain available.
The scope store owns module scopes. Import links and retained values keep dependency scopes reachable for the collector.
Type values use the existing immutable constructor representation. No parser engine, VM, or memory owner is added.

## Checks and remaining work

The JVM reference records 124 observations and two printed load diagnostics.
A separate four-command JVM check covers map field labels.
Native dependency tests compare 46 selected module observations, including exact checked diagnostic spans.
The type-value suite compares 39 reference commands. It keeps unsupported scalar and relation forms separate.
Production Wasm repeats the type-value checks and seven dependency cases.
Native and browser checks also cover reloads, failure, interruption, retained callbacks, and REPL bindings.
Executed checks:

- 320 native tests pass in default debug, default release, and Content-enabled debug builds.
- The terminal Wasm runtime passes 960 checks in each configuration.
- BetterRascal passes 241 Wasm checks in each configuration.
- Chromium passes 90 default checks and 92 Content-enabled checks, without page errors.
- The parser Wasm example passes 25 checks.
- Formatting and Clippy with warnings denied pass.
- The unchanged 82-case exercise has 43 passes and 39 explicit unsupported cases in native Rust and production Wasm.

The reference modules used by the shared-ADT integration test omit one unsupported descendant-pattern function.
The original source fixtures remain unchanged. The adapter does not claim unchanged framework support.
Module parameters, `extend` semantics, grammar imports, source search paths, and general constructor overloading remain outside this increment.
Alias dependencies that require an uninitialized import cycle are not established by these checks.
The next Salix requirements include traversal, map enumeration, accumulating statements, selected libraries, callback identity, and the browser event host.

# Reflective parsing adapter

Date: 2026-11-23.
Reference: Rascal `92135ec11c531a9d92697ba4ea158f16a496d119`.

## Implemented scope

The fixed native registry recognizes the pinned util::Reflective declarations and validates their signatures.
Three operations now execute:

- getLineSeparator returns CRLF on native Windows and LF on the other targets.
- inCompiledMode returns false, as in the pinned interpreter.
- parseModuleWithSpaces reads a resource and parses start[Module] with the fixed official Rascal grammar.

The parser returns a public UPTR tree. It does not evaluate declarations or import the parsed module.
The ordinary Rascal parseModule wrapper selects the top Module tree from that result.
The parser reuses the session-owned fixed grammar data that bootstrap concrete fragments already use.
Grammar preparation and parse-error conversion use the existing shared engine and exception path.
No parser backend, host import, resource scheme, or new ownership model was added.

The reference source is library/util/Reflective.java.
Its resource reader applies an optional source region before parsing. The Rust adapter retains this behavior.
URIResolverRegistry.java::getCharacterReader supplies the reference region reader.
Parse errors remain catchable as ParseError. Missing resources remain catchable as IO.

Other Reflective operations remain explicit unsupported-operation errors when called.
These include nested command evaluation, classpath and project resolution, project configuration, fingerprints, value hashes, diffs, version reporting, and raw Java exceptions.
These calls do not return approximate values.

Reflective uses qualified syntax types in its source wrapper.
The existing qualified-type alias table now also registers closed syntax types from their defining modules and extensions.
An unknown module qualifier still produces UndeclaredType.
The loader also accepts the inert deprecated documentation tag used by Reflective.
No upstream source snapshot or pin changed.

## Dependency limit and reduced test module

The unchanged Reflective module still cannot initialize.
Its import of lang::manifest::IO stops at the missing readManifest native binding.
The dedicated original-import test records this dependency diagnostic and session recovery.

ReflectiveApi.rsc is a reduced native test module named util::Reflective.
It retains the selected native declarations and the original qualified parseModule wrapper.
It also declares evalCommands to check the explicit unsupported-call diagnostic.
It removes unrelated imports and source helpers. Production module loading does not use this reduction.
The JVM comparisons use the unchanged pinned Reflective module.
The native comparisons supply the reduction through the existing explicit module-source API.
This isolates the new adapter without claiming that the complete Reflective module executes.

ReflectiveChecks.rsc uses project resource locations in native tests.
The JVM runner copies the same input bytes to a temporary directory and changes only that fixture resource root.
The checks compare each tree URI with its own input URI. They do not equate different temporary and project URIs.

## Executed checks

```sh
python3 experiments/reflective-library/reference.py
cargo test --locked --release --test reflective_library --test bootstrap_concrete --test resources --test module_dependency_reference
cargo build --locked --release --example checker_probe
cargo fmt --all -- --check
git diff --check
```

Ten reduced JVM observations pass and match native Rust with the reduced API module.
They cover line separators, interpreter mode, surrounding layout, the direct Module wrapper, source regions, parse errors, missing resources, Unicode lengths, and parsing without execution.
The runner checks the pinned revision and evaluator class location.
The input with a failing initializer parses successfully. Its initializer does not execute.
The region-restricted input checks the exact URI, error offset, and zero error length.
These observations do not compare complete public UPTR trees beyond the previously verified Module corpus.

Twenty distinct focused native tests pass across the four targets.
The Reflective target contains four tests, including unsupported calls, unknown qualifiers, and the original dependency failure.
The final additional test was followed by a rerun of that target only.
The existing bootstrap tests check fixed-grammar cache interruption, reset, and retained closures.
Resource and module-dependency tests check the affected neighboring behavior.
No Wasm, browser, full suite, gallery, or complete checker inventory ran for this increment.
Wasm execution of the adapter remains unverified until the next feature checkpoint.

## Original checker preparation

The original checker workspace advances beyond the Reflective declaration gate.
The bounded preparation probe completed in about 13.0 seconds after 57,722,596 interruption polls.
Its bounds were 60 million polls, 30 seconds, and 2 GiB address space.
checker-preparation.json records the new first blocker:
`@memo={expireAfter(minutes=5),maximumSize(500)}` at ModuleLocations.rsc line 105.
No static module source was missing. No checker initializer or type-checking call ran.

The pinned NamedFunction.java implements memo as a function-result cache.
The tag cannot be discarded as inert documentation.
The next checker preparation task must implement its measured semantics.
The separate manifest dependency still blocks a direct full Reflective import.

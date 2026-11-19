# ADT-qualified constructor checks

Date: 2026-11-16.
Pinned Rascal revision: `92135ec11c531a9d92697ba4ea158f16a496d119`.

The bounded implementation changes only name resolution in `src/session.rs`.
The new helper checks ADT visibility before module lookup.
It selects an existing constructor declaration by datatype and constructor name.
It checks own bindings and exported bindings from direct imports along the scope chain.
It does not expose a dependency through an importing module's exports.
It retains the existing constructor Arc and its defining scope.
It adds no value variant, module interface, memory owner, or parser change.

The helper checks datatype names before module names.
This order follows `rascal/src/org/rascalmpl/interpreter/env/ModuleEnvironment.java:485–525`.
A type alias does not create an ADT namespace in the pinned JVM.
The recorded `alias-qualified` case checks this rule.

## Executed JVM checks

Run from the repository root:

```sh
python3 experiments/spacetime-ql/qualified/run.py
```

The runner uses the existing compiled `ReferenceProbe` and its dependency classpath.
It does not change the shared harness.
ReferenceProbe checks that Evaluator loads from `rascal/target/classes`.
`cases.json` contains the inputs and expected values or error classes.
`results.json` contains **56 passing observations** from the final run.
The results retain JVM error locations.

The cases establish these behaviors:

- Local and imported ADTs permit qualified constructor calls and constructor values.
- Generic constructors remain callable through their ADT name.
- Returned constructor values remain callable.
- Open `Msg` declarations expose `selfMessage` and `subMessage` in an importing module.
- Two ADTs with a constructor named `shared` remain distinct.
- A visible ADT takes priority over a module with the same name.
- Missing constructors report `UndeclaredVariable`. An unknown prefix reports `UndeclaredModule`.
- An indirect import does not expose the ADT namespace in the recorded case.
- `Request::get`, `Response::jsonResponse`, and `Content::content` are valid.
- `Content::get`, `Response::get`, and `Content::response` report `UndeclaredVariable`.
- `Content::html` and `Response::response` are valid helpers in their return-type namespaces.

`Response::jsonResponse` takes the constructor's three positional arguments: status, headers, and value.
It is not the one-argument `response(value)` helper.
The Content native path returns the existing internal `Builtin("Content::member")` only after the datatype check.
The internal prefix identifies the native implementation. It does not change the source namespace rules.

The JVM also accepts a `private data Secret` declaration and exposes `Secret::secret` in the recorded import case.
The current runtime rejects private type declarations. This task does not change that existing restriction.

## Executed native checks

```sh
cargo test --locked --test qualified_constructors
cargo test --locked --test qualified_constructors --test content_runtime --test module_dependencies
rustfmt --edition 2021 --config skip_children=true --check src/session.rs tests/qualified_constructors.rs
```

The final focused constructor run passes **10 tests**.
The regression run passes seven Content runtime tests and seven module dependency tests.
That regression run used the first nine constructor tests. The final constructor run adds the tenth test.
The Content runtime suite includes the original Counter request cycle.
The tests check diagnostic sources, offsets, and name lengths for selected errors.

The reload test retains a constructor returned through an imported module.
Its keyword default reads a variable in the defining module.
After reload, the retained constructor reads `1` from its original scope.
The new constructor reads `9` from the new scope.
This test uses the existing module replacement and collector behavior.
The JVM fixture suite checks returned constructors, but it does not execute a source reload.

The duplicate-declaration test requires an explicit `UnsupportedOverloading` result.
The implementation does not select one imported constructor's keyword defaults silently.

## Existing assertion that requires coordinator review

The following command also ran:

```sh
cargo test --locked --test qualified_constructors --test content --test content_runtime --test module_dependencies
```

It stopped in `tests/content.rs` with five passing tests and one failing test.
The failing test is `imports_preserve_user_declarations_and_are_atomic`, near line 163.
The constructor, Content runtime, and dependency suites ran separately afterward.

That existing test declares a user `Content` ADT and attempts a native Content import.
The current runtime rejects the import with `RedeclaredType` and keeps the user declaration.
The test then expects `Content::html("x")` to report `UndeclaredModule`.
The new ADT lookup correctly finds the retained user ADT and reports its missing member as `UndeclaredVariable`.
The JVM case `user-content-missing-helper` confirms that missing-member rule before any native import.

The coordinator must change that expected error only for the `data Content = mine();` loop case.
The other declarations in that loop leave no `Content` ADT and still require `UndeclaredModule`.
`tests/content.rs` is outside this task's write scope. This task leaves it unchanged.
The coordinating task received the failure details.

The JVM permits a later native Content import to add declarations to the user ADT.
The current runtime's rejection of that import is an existing native import restriction.
The `user-content-merge-import` and `user-content-after-merge` observations record that difference explicitly.
This task does not change native import behavior.

## Limits and changed files

Qualified constructor patterns are unchanged.
Their existing matcher does not use the new value resolver.
Do not infer pattern support from successful constructor calls.

Multiple visible constructor declarations remain explicitly unsupported.
The helper does not add general constructor overload values.
ADT-qualified ordinary Rascal helper functions remain outside this bounded constructor path.
Existing module-qualified function lookup remains available when the prefix is not a visible ADT.
Selected native Content helpers use their existing return-type signatures.
Private type declarations and grammar execution remain outside this task.

No Wasm build, browser check, Spacetime import, or broad test suite ran for this change.
The main task owns the complete QL workspace and its native, Wasm, and JVM application checks.

Changed files:

- `src/session.rs`: ADT-qualified value resolution and the call before module lookup.
- `tests/qualified_constructors.rs`: ten focused native tests.
- `experiments/spacetime-ql/qualified/run.py`: bounded runner for the existing ReferenceProbe.
- `experiments/spacetime-ql/qualified/cases.json`: 56 reference cases.
- `experiments/spacetime-ql/qualified/results.json`: final executed observations.
- `experiments/spacetime-ql/qualified/modules/*.rsc`: 13 small reference modules.
- This README: results, limits, and the existing assertion conflict.

All other files, including `../spacetime`, remain unchanged by this task.

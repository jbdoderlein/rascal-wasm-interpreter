# Callable equality and Salix encoding

Implemented: 2026-11-09.
This increment uses the existing callable values, module scopes, and tracing collector.

## Supported behavior

Functions and constructors can occur in lists, sets, map keys, tuple keys, and constructor fields.
A function key retains its defining scope through the existing collector.
Changing a captured variable does not change that key.
A retained function key continues to refer to its original module after a reload.

The pinned interpreter has separate rules for direct comparison and collection equality:

| Operation | Supported behavior |
| --- | --- |
| Direct `==` between single Rascal functions | Compare function object identity. An alias compares equal to its source function. |
| Single Rascal functions inside collections | Compare declaration syntax and defining scope. Ignore source positions, layout, comments, and identifier escapes. Preserve parameter names, literal spellings, and brackets. |
| Constructor values used as functions | Compare constructor types. Include positional field labels and type parameters. Exclude keyword defaults and defining scope. |
| Direct overloaded `==` | Compare the ordered primary and default alternatives separately. |
| Direct `!=` with a declared function on the left | Return `true`, including when `==` returns `true`. This is observed pinned behavior. |
| Direct comparison through declared `value` | Use the pinned value dispatch. This can differ from comparison through a declared function type. |

The parser retains callable syntax before type resolution.
The evaluator uses this syntax only for collection equality.
Direct single-function equality uses the retained function object.
No new scope owner or collection store is added.

```rascal
int(int) a=int(int n){return n+1;};
int(int) b=int (int n) { return n + 1; };
a==b;                   // false
[a]==[b];               // true
(a:7)[b];               // 7
a==a && a!=a;           // true in the pinned interpreter
```

Do not infer that direct `!=` is the negation of `==` for callable values.
Use `!(a==b)` when a test needs that negation.
A noncallable value on the left of `!=` and a declared function on the right can produce `UnsupportedOperation`. For example, `1!=a` is rejected.
A list or set membership check needs a declared `value` operand for a function.
The pinned interpreter rejects the corresponding declared-function operand.

## Salix check

[The test adapter](../experiments/salix-encoding/SalixEncoding.rsc) extracts `Encoding`, state declarations, application switching, `_encode`, `_partial`, and all four `partial` overloads from the pinned `salix::Core` source.
The selected declarations and function bodies remain unchanged.
The adapter replaces the module header and omits imports, documentation tags, and unrelated declarations.
[The adapter manifest](../experiments/salix-encoding/adapter.json) records the source hash and exact adaptation.
Run `python3 experiments/salix-encoding/prepare.py` to regenerate it.

The checks confirm that repeated partial application reuses the cached handler.
A different captured argument produces a different handler.
Switching application state isolates the cache. Returning to the first application restores its cached handlers.
Returned handlers retain their captured values.
This test does not load the complete Core module or execute Counter.

## Explicit limits

Collection operations that need equality between overloaded function values report `UnsupportedOperation`.
The pinned implementation has additional wrapper and hash behavior for these values.
The current runtime does not substitute single-function equality for that behavior.
Equality between native library function values also remains unsupported.
Function composition remains outside this increment.
Conflicting imported constructor declarations remain a separate module limitation.

## Reference and checks

[The reference task report](tasks/CALLABLE_REFERENCE.md) records the pinned JVM observations.
The common fixture selects 69 native and Wasm checks, including the Salix adapter sequence and three expected errors with source positions.
It lists 25 excluded observations separately.
The JVM report contains 131 checks in total; it includes setup commands and supplementary Java hash checks.
Run `python3 experiments/callable-equality/prepare-checks.py` to regenerate the native and Wasm fixtures.

Reference implementation points:

- `rascal/src/org/rascalmpl/interpreter/result/AbstractFunction.java`: `equals(Object)` compares AST and declaration environment.
- `rascal/src/org/rascalmpl/interpreter/result/RascalFunction.java`: `equalToRascalFunction` compares object identity.
- `rascal/src/org/rascalmpl/interpreter/result/ConstructorFunction.java`: constructor equality compares constructor types.
- `rascal/src/org/rascalmpl/interpreter/result/OverloadedFunction.java`: direct equality compares candidate lists.
- `rascal/src/org/rascalmpl/interpreter/result/Result.java`: the inherited function inequality returns `true`.
- `rascal/src/org/rascalmpl/interpreter/result/ValueResult.java`: declared-value comparison uses separate dispatch.

Executed verification on the final code:

| Check | Result |
| --- | --- |
| `cargo test --all-targets --all-features` | 369 tests passed |
| Common native and Wasm callable fixture | 69 checks passed, including three expected errors with exact source positions |
| BetterRascal Wasm checks | 486 passed |
| Terminal Wasm checks | 1,205 passed |
| Chromium checks | 107 passed; no page errors |
| LanguageExercise | 54 passed, 28 unsupported; all 82 native and Wasm outcomes match |
| Formatting and Clippy with all features | Passed |
| Pinned JVM runner | 131 checks matched |

The default Wasm artifact is 2,008,020 bytes.
Both browser interfaces contain the same artifact.
`browser-content` remains disabled in that build.
The preserved LanguageExercise source and both reference submodules remain unchanged.

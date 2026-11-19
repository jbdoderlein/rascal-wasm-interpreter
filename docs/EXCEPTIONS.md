# Exception handling

Implemented: 2026-11-16.

The evaluator supports `try`, ordered catch handlers, and optional `finally` statements.
A thrown value retains its datatype, fields, and captured scopes.
Catch patterns use the existing matcher. A failed typed handler can try another match or handler.
Typed handler bindings have a separate scope. Returned closures retain that scope.

```rascal
int checked() {
  try { throw 7; }
  catch str _: return 0;
  catch int n: return n + 1;
  finally { println("done"); }
}
```

Import `IO` before this example to use `println`.

## Reference behavior

The pinned interpreter establishes these results:

- A typed catch discards a normal statement value. A default catch retains that value.
- A `return`, `throw`, `break`, or `continue` from `finally` replaces the previous outcome.
- A normal `finally` value does not replace the previous outcome.
- Static errors do not match catch handlers. The interpreter still evaluates `finally`.
- A try statement requires at least one catch handler.
- A bare variable or function declaration cannot be the final statement. A block can contain declarations.
- A function can declare a comma-separated `throws` list. This list does not restrict thrown values or resolve exception types.
- Explicit thrown values also participate in definedness and fallback expressions.

The implementation retains terminal diagnostic kinds and source locations.
A runtime exception carries its Rascal value internally. No public response field changes.

## Native runtime exceptions

Structured failures cover list and string indexes, missing map keys, integer division and remainder by zero, and assertions.
The existing `EmptyList`, `EmptySet`, and `UnavailableInformation` failures also carry constructor values.
`Type::typeCast` throws its existing `typeCastException` value.

`import Exception` supplies selected `RuntimeException` declarations:
`IndexOutOfBounds`, `ArithmeticException`, `NoSuchKey`, `EmptyList`, `EmptySet`, `UnavailableInformation`, and `IO`.
These declarations permit typed exception bindings and field access.
A module needs its own import to resolve the type.

This is a partial Exception module.
Full `#RuntimeException` reification reports `UnsupportedOperation` because its constructor definitions are incomplete.
`Type::typeOf` can still report the accurate datatype symbol.
Overloaded `AssertionFailed` construction remains unsupported. Constructor catch patterns can match generated assertion failures.
Other native failures can still use the older diagnostic path.
An attempted catch of such a failure reports `UnsupportedOperation`. It does not invent an exception payload.

## Host limits

Interruption and resource limits remain host diagnostics. Catch handlers cannot consume them.
A `finally` return cannot replace these diagnostics. This follows the approved cooperative interruption contract.
The evaluator permits at most eight active try statements.
This bound prevents recursive try statements from exhausting the native stack.
The existing function recursion bound remains unchanged.
Completed writes remain in session state after interruption.

## Checks

All 423 native tests pass with all targets and features.

The [reference suite](../experiments/exceptions/cases.json) contains 58 JVM observations.
The implementation matches 57 observations. One native library failure remains explicitly unsupported.
Nine separate reference records check errors. Seven records include exact source spans, which native tests compare.
The two parse-error records have no JVM source span.

Native and Wasm checks cover handler order, matching, backtracking, captured closures, nested exceptions, control flow, and host limits.
Browser checks execute typed catches, finally overrides, and runtime constructor patterns through the production worker.
Earlier reference cases for throwing match guards, caught type casts, and quantifier cleanup now execute successfully.
LanguageExercise advances from 59 to 61 passing cases. The remaining 21 cases are unsupported.
Native and Wasm exercise results agree on values, diagnostics, locations, and stopping phases.

## Remaining Salix work

At this increment, App passed its try statement and stopped at the regex pattern on line 147.
The later [regex increment](REGEX.md) removes that blocker and reaches string interpolation in a pattern on line 159.
See [the source observation](../experiments/exceptions/next-blocker.json).
Regex patterns and remaining imported declarations are the next language and library requirements.
This observation does not establish all later App requirements.
The original Counter request/reply cycle and the browser event/DOM interface remain later targets.
OPFS remains on the approved backlog.

## Reference sources

Rascal revision: `92135ec11c531a9d92697ba4ea158f16a496d119`.
Salix revision: `3a803dfd11ede584201f43a741a9ef56b62da5c2`.

- [Throw and try evaluation](../rascal/src/org/rascalmpl/semantics/dynamic/Statement.java:990).
- [Function throws signatures](../rascal/src/org/rascalmpl/semantics/dynamic/Signature.java:54).
- [Runtime exception constructors](../rascal/src/org/rascalmpl/exceptions/RuntimeExceptionFactory.java).
- [Integer arithmetic](../rascal/src/org/rascalmpl/interpreter/result/IntegerResult.java:140).
- [Exception declarations](../rascal/src/org/rascalmpl/library/Exception.rsc).
- [App source](../salix-core/src/main/rascal/salix/App.rsc:146).

## Reproduce

```sh
python3 experiments/exceptions/run-reference.py
cargo test --test exceptions --test matching --test salix_libraries --test string_generators
cargo run --quiet --example module_parse_probe -- salix-core/src/main/rascal/salix/App.rsc
npm run build --prefix betterrascal
cp betterrascal/src/rascal_wasm_interpreter.wasm web/rascal_wasm_interpreter.wasm
node betterrascal/tests/wasm.cjs
node scripts/repl-wasm-smoke.cjs
node betterrascal/tests/browser.cjs
python3 experiments/language-exercise/run.py --check
```

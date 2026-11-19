# Plain QL execution report

Updated: 2026-11-18.
Status: native, Wasm, and standalone browser execution pass the selected QL checks.
Build commands: [the example](../../examples/plain-ql/README.md).

The source group contains 15 modules and no spacetime import.
The application retains the QL evaluator, concrete patterns, grammar, and original tax program.
Only the source entry, factory dependencies, and program resource input are adapted.
The reference check uses no project resource resolver or SpaceTime harness.

## Executed checks

- All 29 JVM observations pass. These include initialization, model updates, invalid integer input,
  forward references, and Content message replies.
- Native Content callbacks return the boot page, initialization patch, and three event replies without diagnostics.
- Boot HTML matches the JVM when attribute order is excluded from comparison.
- Initialization, show, price, and debt JSON objects match the JVM.
- The same five Content operations pass in Wasm.
- A new grammar module loads into the same Wasm instance and parses 123.
- Chromium renders the real Wasm application and calculates 120 - 20 = 100.
- Two input events in one browser task reach the expected final value 140.
- Hiding and restoring numeric questions preserves answers and the computed value.
- The frame remains opaque to its parent and uses sandbox=allow-scripts.
- Under D22, the original Salix client and application startup script execute. Closing the application removes the frame.

browser.cjs is a separate adapter check with recorded JVM replies.
standalone.cjs runs the real Wasm interpreter and Content callbacks.
Do not treat these checks as interchangeable.

## Artifacts

- reference-results.json, reference.log, and environment.json: JVM observations and source identity.
- source-report.json and loaded-closure.json: collected and executed source groups.
- boot-html.html, init-json.json, show-json.json, price-json.json, and debt-json.json: JVM responses.
- native-results.log, native-results.json, native-comparison.json, and native-* payloads: native observations.
- wasm-results.json and wasm-* payloads: Wasm observations.
- standalone-results.json and standalone.png: real browser results and screenshot.
- browser-results.json: recorded-reply adapter results.

## Implementation

Runtime grammar declarations use the existing shared parser.
Reified grammar definitions remain ordinary immutable values.
Retained parser values keep their definitions across later declarations.
Mixed grammar/function modules and extension use the existing module scopes.
The collector follows extension scopes and retained parser values.

The language path includes selected lexical conditions, complemented classes, grammar tags,
field labels, precedence, associativity groups, typed concrete holes, syntax-list captures,
descendant matching, syntax-list enumeration, tree fields, and concrete string yield.
Concrete equality skips layout where the pinned interpreter does so.
Collection keys keep structural tree equality.

The host adds the table and input operations required by QL.
It captures decoded values when input events occur.
It decodes stale queued handlers again and protects newer queued input from older property patches.
It uses the existing Content protocol, worker, iframe, and feature flag.

The source audit predates this implementation. Its earlier blockers are historical observations.
Remaining limits are listed in the example README.

Additional checks: the full native all-feature suite passed 493 tests before the final focused additions.
The final focused checks cover concrete equality and original dependency error spans.
BetterRascal passes 1603 Wasm checks with browser-salix enabled.
The selected grammar JVM study passes 16 observations in experiments/grammar-ql.

## File-based loading

The standalone page now fetches three QL files and seven Salix files from src/ and lib/.
Its five Rascal source dependencies resolve inside the Wasm runtime.
The generated modules.json remains a native/Wasm reference fixture. It is not a distribution dependency.
The separate module-loading browser study checks later imports, failures, and interruption.

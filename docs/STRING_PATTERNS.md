# Interpolated string patterns

Implemented: 2026-11-16.

String patterns can use the existing interpolation and template evaluator.
The evaluator builds a literal matcher from the resulting string.
The matcher requires exact string equality. It does not search for a substring or treat the string as a regex.
This implementation uses the existing AST evaluator, matcher, scopes, and collector.
No new architecture decision, runtime value, dependency, or host interface is required.

```rascal
str id = "counter";
"/<id>/init" := "/counter/init";
whole:"/<id>/msg" := "/counter/msg";
```

Both matches return `true`. The second pattern binds `whole` to the complete matching string.
The App forms `get("/<app.id>/init")` and `get("/<app.id>/msg")` work in the module fixture.
The fixture changes the application ID between calls and checks both routes and a miss.

## Supported behavior

Interpolated string patterns work in matches, conditions, comprehensions, generators, function formals, and catch handlers.
They also work inside tuples, lists, sets, constructors, and general node patterns.
An interpolated string can supply the name in a general node pattern.
All five existing template forms are available: if, if/else, for, while, and do/while.
Existing escapes, string margins, indentation, nested interpolation, and Unicode handling remain available.

The subject evaluates before matcher construction.
An interpolated literal evaluates once when its matcher is constructed.
List-pattern backtracking and enumeration reuse that value.
A generator also constructs its literal matcher once before matching the collection elements.
Function calls construct their formal matchers again. They can observe a changed outer variable.

Interpolation reads existing values. It does not bind names from string fragments.
A variable introduced earlier in the same structural pattern is not available during matcher construction.
The interpreter reports the reference `UndeclaredVariable` error for that case.
Captured strings remain available through returned closures after collection between commands.

## Cached-context limit

Interpolated patterns in switch and visit report `UnsupportedOperation`.
This includes an interpolated pattern nested inside a structural pattern in those contexts.

The pinned `Cases.DefaultBlock` retains its matcher after the first construction.
A later switch or visit can therefore reuse the first interpolated value.
The current evaluator does not retain case matchers across calls.
It must not re-evaluate such patterns and return different results.
Persistent case-matcher ownership and collection remain separate work.
This increment does not introduce a cache or choose that ownership design.

The reference inventory includes a switch called before and after its outer variable changes.
It returns `<1,0>` in the pinned interpreter because the first pattern value remains in use.
The visit checks also record the number of template evaluations.
These checks remain explicitly unsupported in the native and Wasm subset.

## Diagnostics and interruption

Pattern evaluation preserves the existing error kinds and thrown values.
The reference runner records six exact error spans. Native tests compare all six.
The AST retains text-chunk spans so a type error can identify the final template chunk, as the reference does.

Interruption during a pattern template preserves completed writes and restores evaluator scopes.
Native and Wasm checks cover sticky and one-shot interruption signals.
The checks also execute a new command after interruption.

## Executed checks

The [reference inventory](../experiments/string-patterns/cases.json) contains 51 observations.
All 51 recorded outcomes and six diagnostic records pass JVM verification.
The implementation matches 46 observations. Five switch or visit observations are explicitly unsupported.

The shared production Wasm fixture includes the complete inventory and module fixture.
Browser checks cover an App-style tuple field, a becomes pattern, a for template, and the visit limit.
LanguageExercise remains at 63 passing cases and 19 unsupported cases.
Its values, diagnostics, source positions, and stopping phases agree between native Rust and Wasm.
See [the task report](tasks/STRING_PATTERNS.md) for complete check counts.

## Remaining Salix work

The complete unchanged App source now parses.
Loading App with the known source dependencies stops at the missing `util::Webserver` module.
See [the dependency observation](../experiments/string-patterns/dependency-blocker.json).
Supplying the pinned Webserver source then stops at `extend Content` on line 4.
See [the supplied-source observation](../experiments/string-patterns/webserver-source-blocker.json).
The Webserver source also declares Java-backed `serve` and `shutdown` operations.

The next bounded task is the selected Webserver/Content dependency needed by App.
Separate its declarations and pure operations from actual server and interactive browser operations.
The browser host interface remains unselected. Do not infer a host design from these source checks.
The original Counter exposes `counterApp()` separately from `counterWebApp()`.
Its `counterApp()` entry point can supply the request/reply target before a browser host is available.
The unchanged source still requires App and its declarations to load.
OPFS remains on the approved backlog.

## Reference sources

Rascal revision: `92135ec11c531a9d92697ba4ea158f16a496d119`.
Salix revision: `3a803dfd11ede584201f43a741a9ef56b62da5c2`.
Both reference submodules remain unchanged.

- [String literal matcher construction](../rascal/src/org/rascalmpl/semantics/dynamic/Literal.java:221).
- [Literal equality matching](../rascal/src/org/rascalmpl/interpreter/matching/LiteralPattern.java).
- [RHS-before-pattern ordering](../rascal/src/org/rascalmpl/interpreter/matching/MatchResult.java:51).
- [Formal matcher preparation](../rascal/src/org/rascalmpl/interpreter/result/RascalFunction.java:463).
- [Retained switch and visit matchers](../rascal/src/org/rascalmpl/interpreter/utils/Cases.java:241).
- [App route conditions](../salix-core/src/main/rascal/salix/App.rsc:159).
- [Webserver declarations](../rascal/src/org/rascalmpl/library/util/Webserver.rsc).

## Reproduce

```sh
python3 experiments/string-patterns/run-reference.py
cargo test --test string_patterns
cargo run --quiet --example module_parse_probe -- salix-core/src/main/rascal/salix/App.rsc
npm run build --prefix betterrascal
cp betterrascal/src/rascal_wasm_interpreter.wasm web/rascal_wasm_interpreter.wasm
node betterrascal/tests/wasm.cjs
node scripts/repl-wasm-smoke.cjs
node betterrascal/tests/browser.cjs
python3 experiments/language-exercise/run.py --check
```

For the full supplied dependency probe, add Node, Core, Diff, HTML, Index, util/LCS, and vis/Text as file arguments.
Add `rascal/src/org/rascalmpl/library/util/Webserver.rsc` to reproduce the extension-syntax observation.

# Core matching

Implemented: 2026-11-08.
The user requested this increment. It uses the confirmed AST evaluator, typed results, scope store, and collector.
The [reference report](MATCHING_REFERENCE.md) records the pinned Rascal behavior.

## Supported forms

- Typed and untyped bindings, wildcards, and supported scalar literals.
- Tuples, nested lists and sets, positional constructors, and typed map bindings.
- List prefix and suffix splices, multiple list splits, set element selection, and set partitions.
- Repeated variables, initialized variable checks, and typed shadowing.
- Positive and negative matching in Boolean conditions, comprehensions, generators, quantifiers, and reducers.
- Comma-separated `if` conditions with bindings available to later conditions and the body.

```rascal
<int n,str s,_> := <3,"x",true> && n == 3
[<prefix,suffix> | [*int prefix,*int suffix] := [1,2]]
{1,int other,*int rest} := {1,2,3} && rest == {2,3}-{other}
{ int result=0; if(int n := 3,n>2) result=n; result; }
```

## Scope and search

The matcher requests one alternative at a time. It does not construct all set partitions before returning a result.
Guards can request another alternative. Matcher branches, collection scans, and equality checks poll interruption.
Closures retain captured match bindings through the existing scope collector.
Interruption restores temporary scopes and preserves completed ordinary writes.

A standalone expression statement removes its match bindings when it ends.
A declaration initializer can retain a partial binding even when matching fails.
Typed repeated names can replace an earlier binding. Untyped repeated names compare values.
Initialized untyped variables read their current values during search. Fixed set elements use the reference snapshot behavior.
Negative matching can expose a partial binding. Boolean negation removes inner bindings.
The reference also exposes failed final continuations to `all`. It returns `false` for an empty generator.
These behaviors follow the pinned interpreter. See the reference cases before changing them.

## Limits

Regex, descendant, becomes, anti, concrete syntax, and keyword-field patterns remain unsupported.
Generic ADTs, function dispatch by patterns, and `visit` remain separate work.
Literal map patterns such as `()` and `("a":x)` parse, as in the pinned interpreter.
A formal parameter with a map pattern has the type of `Expression.Map.typeOf`, for example
`bool f({()})` has the signature `bool f(set[map[void,value]])`.
A match of a map pattern reports `ImplementationError` "Map in pattern not yet implemented",
as `Expression.Map.buildMatcher` does. A `catch` does not handle it. A call reports it also
when another overload matches. A typed map binding is supported.
Boolean equivalence (`<==>`) compares the results of matching or enumeration.
It restarts the right operand when the left operand advances.
General exception statements are unsupported. One reference guard case requires them and has a separate unsupported check.
This increment does not establish complete matching support for every statement or language construct.

## Executed checks

- 121 ordered JVM value/error targets agree with native Rust and production Wasm. One additional exception case is explicitly unsupported.
- All 35 available reference error spans agree, including source identity, offsets, lengths, lines, and columns.
- Native checks cover captured closures, interruption during guards and set partition search, recovery, and recursive Boolean guards.
- The full native suite passes 226 tests in default debug, default release, and feature-enabled debug builds.
- Production Wasm passes 764 checks in each configuration. The parser Wasm example passes 25 checks.
- Chromium passes 208 checks with the default build and 213 with Content enabled. Both runs have no page errors.
- The unchanged 82-case exercise has 35 passes and 47 explicit unsupported cases in native Rust and production Wasm. All 82 pass on the recorded JVM run.

The default artifact is 1,332,934 bytes. The Content-enabled artifact is 1,338,788 bytes.
Both artifacts require only `host.interrupt_requested`.

## Files and interfaces

`src/command.rs` adds patterns, matching expressions, pattern generators, and condition clauses.
`src/session/patterns.rs` supplies incremental structural search and partial bindings.
`src/session/matching.rs` resolves patterns, installs bindings, and controls Boolean search through existing scopes.
`src/session.rs` uses these paths and removes the obsolete typed-wildcard-only implementation.
The matcher receives a live variable lookup callback. It does not change evaluator scopes.
Its step counter distinguishes exhausted search from a failed continuation.
No browser protocol or memory owner changes are required.

`tests/matching.rs`, the Wasm checks, and the browser checks verify the increment.
The reference JSON files preserve JVM observations. The exercise expectations now require all eight new passes.

## Reproduce

```sh
cargo test --all-targets
cargo test --release --all-targets
cargo test --all-targets --all-features
cargo clippy --all-targets --all-features -- -D warnings
python3 experiments/language-exercise/run.py --check
node scripts/repl-wasm-smoke.cjs
node experiments/browser-checks/run.cjs
./scripts/build-repl.sh --features browser-content
BROWSER_CONTENT_EXPECTED=1 node scripts/repl-wasm-smoke.cjs
BROWSER_CONTENT_EXPECTED=1 node experiments/browser-checks/run.cjs
./scripts/build-repl.sh
```

## Known difference: variables after a match

A match in an expression can set a variable that was declared without a value. The
pinned JVM discards that write when the expression ends. This runtime keeps it.

| Command | JVM | This runtime |
| --- | --- | --- |
| `{ int x; bool b; b = x := 3; <b, x>; }` | `UninitializedVariable` | `<true,3>` |
| `{ int x; bool b; b = {x} := {1, 2}; <b, x>; }` | `UninitializedVariable` | `<false,2>` |

A program that is valid on the JVM does not read such a variable.

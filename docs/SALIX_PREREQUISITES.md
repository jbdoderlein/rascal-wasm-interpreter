# Salix language prerequisites

Implemented: 2026-11-08. [Decision D12](DECISIONS.md#d12-salix-language-prerequisites) records user approval.
All four approved prerequisites are implemented for the current runtime value types.
The interpreter still executes a documented Rascal subset.
This report records D12. The later [module and reification increment](MODULES_REIFICATION.md) completes two subsequent requirements.

## Implemented behavior

| Prerequisite | Implemented forms |
| --- | --- |
| Generics | Type parameters and bounds, recursive substitution, generic functions and callbacks, generic aliases and ADTs, and instantiated field types. |
| Keyword parameters | Named arguments, function defaults in declaration scope, earlier-parameter dependencies, constructor-specific and common keyword fields, lazy constructor defaults, field updates, and keyword patterns. |
| Varargs | Empty and nonempty tails, required positional prefixes, compatible list tails, generic tails, and keyword defaults that read the tail. |
| Function dispatch | Ordered overloads, constructor-pattern indexing, typed and structural formal patterns, becomes patterns, guarded clauses, default fallback, and failure retry. |

Switch selects cases through the same matcher. Uncaught throw statements can occur in function bodies.
General exception handling remains separate work.
The implementation uses the existing generalized parser, AST evaluator, typed values, scopes, and tracing collector.
It adds no VM or separate memory owner.

```rascal
alias Pair[&T] = tuple[&T left, &T right];
data Maybe[&T] = nothing() | just(&T val);
&T identity(&T x) = x;
int sum(int xs..., int initial=0) = (initial | it+x | x <- xs);
str classify(just(int n)) = "positive" when n>0;
default str classify(value _) = "other";
```

## Reference details

The pinned interpreter determines the behavior. The reference slice has 120 commands and the follow-up has 16 commands.
Native Rust and production Wasm agree with 134 value/error targets.
Two additional checks explicitly handle a JVM internal default-type failure and a switch syntax rejected by the pinned grammar.
They do not reproduce the JVM class-cast failure.

Generic binding first uses the complete tuple of static argument types. A failed static match does not reject a candidate before its formal patterns test runtime values.
Integer-backed `num` expressions retain their declared type through arithmetic and negation.
Function defaults run per call after positional matching. They can read positional values and earlier keyword values.
Constructor defaults run on field access. They use the declaration scope and can read positional fields or earlier keyword fields.
Repeated field reads can repeat default side effects. Explicit keyword values skip their defaults.
`has` includes declared keyword fields. Definedness checks explicitly stored keyword fields.
Absent keywords and explicitly stored default values remain distinct for equality.

The recorded reference accepts unknown function keywords and discards their values after evaluation.
It retains unknown constructor keywords. Repeated actual keywords evaluate in source order and keep the last value.
The runtime follows those observed results. It does not yet emit the corresponding reference warnings.
Varargs accept one compatible list as the complete tail. A list among several tail arguments remains one element.
Ordinary overloads retain declaration order. Constructor-indexed clauses precede ordinary clauses, in indexed argument order.
Default clauses run after primary clauses. Failure retries parameter alternatives before later clauses.

[The reference report](tasks/SALIX_PREREQUISITES_REFERENCE.md) records the 120-command slice and its source evidence.
The additional JSON fixtures are under `experiments/reference/salix-prerequisites-extra-*`.
Error checks verify diagnostic kinds, source identity through submitted sources, valid Unicode spans, and recovery.
This increment does not claim exact parity for every new reference error span.

## Ownership and limits

A function value contains its alternatives and their declaration scopes.
Constructed values retain their constructor declaration for lazy defaults.
The collector traces these scopes and functions stored in explicit keyword fields.
Module replacement preserves retained callbacks and their original imports, aliases, globals, and type environment.
Interruption unwinds temporary scopes and preserves completed ordinary writes.

At this increment, the expanded call path used a limit of 32 nested function calls.
The later [stack increment](EVALUATOR_STACK.md) reduces frame sizes and raises the call/default limit to 64.
Recursive generic, keyword, collection, and pattern calls reach `ResourceLimit` and recover in the executed checks.
This replaces the previous 64-call limit after debug recursion checks exposed stack exhaustion.

The following Salix requirements remain outside step 1:

- Multiple source modules and shared imported ADT extension.
- Reified types, visit, map enumeration, and accumulating statements.
- Function identity as collection keys and cached partial-application identities.
- Additional library operations and the interactive browser event/patch host.

Numeric kinds other than integers and general node construction also remain unsupported.
Division and remainder on an explicit `num` declaration remain outside the supported numeric subset.
Constructor overloading, general exception handling, and complete annotation/module syntax are not established by these checks.
Native library wrappers retain their documented signature subset. This increment does not add complete callable type metadata for every built-in.
The original Salix application is not yet executable in Wasm.

## Executed checks

- 286 native tests pass in default debug, default release, and Content-enabled debug builds.
- The 136-command prerequisite fixture passes in native Rust and production Wasm, with the two reference limitations separate.
- The terminal Wasm transport passes 900 checks in each configuration.
- BetterRascal passes 181 Wasm checks in each configuration.
- Chromium passes 74 BetterRascal checks by default and 76 with Content enabled, with no page errors.
- The parser Wasm example passes 25 checks.
- The unchanged complete exercise has 42 passes and 40 explicit unsupported cases in native Rust and production Wasm.
- Formatting and Clippy with warnings denied pass.

The integration checks cover a generic editor module, captured keyword-default closures after module replacement, interruption during defaults and formal partition search, and recursive-call recovery.
Both reference submodules and the original exercise source remain unchanged.

## Files and interfaces

`src/command.rs` defines the extended AST and grammar.
`src/generics.rs` and `src/types.rs` implement binding, substitution, and type operations.
`src/session/functions.rs` implements call binding, dispatch, and switch.
`src/session/declarations.rs` implements aliases, constructors, and lazy defaults.
The value, field, scope, module, and matcher implementations use these interfaces.
The coordinating contributor reviewed and integrated all contributor changes.

The browser worker protocol remains unchanged.
The default build keeps Content display disabled.

```sh
cargo test --all-targets
cargo test --release --all-targets
cargo test --all-targets --all-features
cargo clippy --all-targets --all-features -- -D warnings
python3 experiments/language-exercise/run.py --check
npm run build --prefix betterrascal
npm test --prefix betterrascal
```

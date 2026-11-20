# Evaluator stack use

Current limit, 2026-11-20: 96 active call/default levels, approved for Meta Logo.
The selected 162-observation suite passes in release Rust on 2 MiB and in Wasm with the existing allocation.
Debug Rust requires a 4 MiB thread stack for this suite. The native regression uses that allocation.
A 2 MiB debug run aborts in nested collection, loop-block, and closure recursion.
See `experiments/evaluator-stack/results/dsl-96-*`. Earlier measurements below retain their original limits.

Updated: 2026-11-18.
Status: implemented. Selected native and Wasm stack checks pass.

## Scope

The user requested work on the 32-call limit after SpaceTime reached it during view construction.
This increment reduces stack use within the approved recursive AST evaluator.
It does not introduce a new virtual machine or a heap evaluation stack.
Function scopes and closures retain their existing session-owned storage and tracing collector.

## Investigation

An isolated native release build recorded the actual SpaceTime call path.
With a temporary guard of 256, boot and initialization both completed.
The greatest recorded function depth was 48, in `salix::Core::top`.
The sampled stack addresses spanned 709,232 bytes across the complete run.
This measurement includes tracing instrumentation. It is not a maximum stack requirement for arbitrary programs.
The temporary build remained outside production sources.

The original debug executable reserved large frames for common dispatch functions.
One Rascal call passes through several Rust functions, so these reservations accumulate.
The following frame reservations were read from x86-64 debug machine code with `llvm-objdump`.
They exclude pushed registers, return addresses, callees, and other stack use.

| Function | Original reservation | After common-path separation |
| --- | ---: | ---: |
| `expr` | 7,856 bytes | 264 bytes |
| `call_with_keywords` | 6,792 bytes | 2,712 bytes |
| `call_expr` | 3,608 bytes | 1,608 bytes |
| `stmt_with_label` | 16,200 bytes | 472 bytes |

Statement execution now uses separate helpers and direct delegation for recursive control statements.
The exact frame sizes depend on the compiler, target, and build profile.
The measured compiler was rustc 1.89.0 on Linux x86-64.

The production Wasm build uses a 1 MiB linear-memory stack.
JavaScript also maintains the engine's Wasm call stack.
Neither stack has a fixed limit of 32 Rascal calls. That number was an interpreter guard.

## Implementation

- Keep name resolution, calls, ordinary binary expressions, and collection dispatch in a small expression entry function.
- Move other expression work and closure construction to separate functions.
- Keep statement dispatch small. Delegate blocks, returns, loops, conditions, switch, and exception handling.
- Separate native builtin dispatch from ordinary function dispatch.
- Finish argument packing and type inference before a function body starts.
- Check return types after body evaluation, in a separate function.
- Separate while and do-while execution storage without changing their control rules.
- Keep the function call guard and lazy keyword guard consistent through `FUNCTION_CALL_LIMIT`.

The selected limit is 64 active call/default levels.
The existing interruption checks, error locations, scope restoration, and retained writes remain in effect.
The new helpers preserve evaluation order. They do not cache or replay evaluation.
`inline(never)` keeps the separated work out of recursive dispatch frames in optimized builds.

## Limits

An earlier 128-call debug experiment exhausted a 2 MiB native thread stack during pattern recursion.
Higher production limits were not validated after the final refactor.
An earlier 64-call attempt also exhausted that stack inside recursive loops.
Those failures required separation of loop dispatch, block execution, and loop execution frames before verification could complete.
A successful SpaceTime run alone is insufficient evidence for a new limit.

The runtime still uses the Rust call stack. The 64-call guard is an explicit implementation limit.
It does not establish stack safety for every possible expression shape or every host thread configuration.
A future heap evaluation stack would be a separate architectural change.
It must preserve function dispatch, backtracking, exceptions, visitors, interruption, and synchronous resource reads.
No such architecture is selected by this increment.

## SpaceTime comparison

The actual Wasm factory, boot reply, and initialization reply now succeed.
The selected replies match the pinned JVM through `compare-content.py`.
HTML attributes and the selected independent CSS properties are compared without map order.
Cyto set and relation arrays are compared without set order.
Edits for distinct extra names are compared without their map iteration order.
Other lists, stylesheet rules, handler identifiers, scripts, text, and tree positions retain their order and values.
The comparison does not execute browser events or the graph widget.

At the time of this stack increment, the restricted frame rejected `data-st-toggle`.
D22 now executes the complete application document and its original client.
See [the current SpaceTime checks](SPACETIME_FRAME.md).


## Verification

The [case report](tasks/EVALUATOR_STACK_CASES.md) records all commands and scope.
Each native profile passes 250 checks on an explicit 2 MiB thread stack.
Production Wasm passes the same 250 checks. The JVM passes 171 finite semantic observations.
The checks include the guard, error locations, interruption at depth, retained captures, and subsequent commands.
A permanent native test checks 48 calls, 64 recursive loop calls, limit failure, and recovery on a 2 MiB thread.
The [frame reservations](../experiments/evaluator-stack/results/final64/frame-reservations.json) record the executable hashes and machine-code prologues.

The default-off `browser-content` feature remains off in the browser artifacts.
The web, BetterRascal, Counter, and plain QL copies contain the same `browser-salix` build.
The artifact has 6,308,678 bytes and SHA-256
`48f44ac3c0cd4d1d96a24f00086142b5fd1f8209c33112a17ec12747a1864f76`.


All 530 native tests pass in 68 suites with all features enabled.
The selected debug control, exception, prerequisite, and depth tests also pass.
The production terminal suite passes 2323 Wasm checks. BetterRascal passes 1603 Wasm checks.
Formatting passes. Clippy passes with the three existing lint categories allowed:
`nonminimal_bool`, `needless_borrows_for_generic_args`, and `items_after_test_module`.
No source lint allowances were added.

The complete SpaceTime integration runner passes both JVM entries and its selected native/Wasm comparisons.
The actual Chromium check fetches 25 external module files and only `tax.myql` as a project input.
Its factory, boot, and initialization succeed. No page errors occur.
That complete browser run takes about 75 seconds. It is not a controlled performance comparison.
These original stack checks did not establish a working graph widget or complete application page.
The later D22 checks now cover the original graph widget and a selected SpaceTime event sequence.
Reference submodules and the sibling SpaceTime worktree remain unchanged.

## D22 regression check

The generic function correction preserves the 64-call limit.
Debug and release native runs each pass 250 checks on a 2 MiB thread stack.
Wasm passes the same 250 checks.
Reports: `experiments/evaluator-stack/results/d22-debug`, `d22-release`, and `d22-wasm`.
The D22 browser build has 6,315,622 bytes and SHA-256
`165a1234395f610e88dc26e839bf5b7788127d09dafcf74c6b15b49ceb20f194`.
The terminal and BetterRascal copies and all three standalone packages use that artifact.

## D23 regression check

Shared payloads, parsed-module reuse, prefix interning, and integer-state hashing preserve the 64-call guard.
The final native debug, native release, and Wasm suites each pass 250 observations.
Reports are under `experiments/evaluator-stack/results/d23-final-debug`, `d23-final-release`, and `d23-final-wasm`.
The final Wasm artifact has 6,303,706 bytes and SHA-256
`5a97a0ea4279fd2cb26792f788c39a371059a9f17d2648aef46ec92adaacec8f`.

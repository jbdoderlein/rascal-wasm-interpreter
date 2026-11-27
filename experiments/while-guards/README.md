# Multiple while guards

A while statement accepts a nonempty list of comma-separated guards.
The evaluator checks each guard from left to right.
A later guard and the loop body can use bindings from earlier guards.

The evaluator searches for the first sequence of bindings that satisfies all guards.
After the body completes, it starts a new search with the current variable values.
A matching `continue` starts a new search.
A matching `fail` searches for the next binding in the current iteration.
Writes that occur before `fail` remain in effect.
These rules follow `Statement.While.interpret` in the pinned Rascal source.

The fixture uses Rascal revision `92135ec11c531a9d92697ba4ea158f16a496d119`.
It covers the checker list pattern, enumeration, guard order, fail, break, continue, return, and accumulation.
The non-Boolean guard case checks the diagnostic kind, source, offset, and length.

```sh
python3 experiments/while-guards/reference.py
cargo test --locked --release --test while_guards --test accumulation --test interruption --test enumeration
cargo test --locked --release --lib pattern_generators_and_if_conditions_use_clauses
cargo build --locked --release --example checker_probe
```

The bounded checker probe passes Layout.rsc.
It stops at the missing `lang::manifest::IO::readManifest` binding in IO.rsc at line 18.
It completes in about 15.6 seconds and uses 1.11 GiB of peak resident memory.
The checker has yet to initialize. See [the preparation record](checker-preparation.json).

# Map ordering

The sixteen cases compare key-and-value inclusion with the pinned JVM.
Strict ordering also requires different sizes.
Map entry order does not affect inclusion. Nested set values use value equality.

Run `python3 experiments/map-ordering/run.py` from the repository root.
This command also repeats the reduced generic function checks.
See `reference-environment.json` for the reference revision, command, and input hash.
Native tests and both Wasm smoke suites use the same cases.

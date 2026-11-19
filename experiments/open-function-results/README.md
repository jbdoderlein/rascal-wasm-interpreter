# Open function result types

These six cases record the pinned JVM's higher-order result types and self-application behavior.
The two `Payload` result calls fail with `UnexpectedType` in the JVM. Preserve these errors.
They are not successful application cases.

Run `python3 experiments/map-ordering/run.py` to repeat the JVM checks for this suite and map ordering.
`tests/open_function_results.rs` and `betterrascal/tests/generic-types.cjs` use the same cases.
See `reference-environment.json` for the reference revision, command, and input hash.

# SemVer native bindings

The original `util::SemVer` module loads through the fixed native registry.
The version comparisons and range operations follow the pinned `SemVer.java`.
TypePal uses `equalVersion` to compare a stored TPL version with `2.0.0`.

The comparisons preserve the pinned behavior for partial versions, wildcards, prereleases, and build metadata.
For example, version equality includes build metadata. Range matching can ignore it.
Invalid versions and ranges produce catchable IllegalArgument values.
The fixtures check which argument the pinned wrapper reports and verify the empty message field.

The three Rascal version accessors return the metadata from the pinned source build.
That build sets each value to `0.0.0`.
The Java version accessor reports UnsupportedOperation because the runtime has no JVM.
A numeric prerelease comparison that exceeds the Java integer range also reports UnsupportedOperation.

The fixtures use revision `92135ec11c531a9d92697ba4ea158f16a496d119`.
They include the commands from the pinned `SemVerTests.rsc` and additional cases for TypePal and error payloads.

```sh
python3 experiments/semver/reference.py
cargo test --locked --release --test semver --test location_library --test reflective_library
cargo build --locked --release --example checker_probe
```

All 134 JVM comparisons and six focused native tests passed.
The original checker load probe passed SemVer and stopped at a local documentation tag in TypePal Solver.rsc at line 685.
See [the load record](checker-load.json).

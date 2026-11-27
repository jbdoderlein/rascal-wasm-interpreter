# Location library bindings

The original `Location` module loads through the fixed native registry.
The binding for `relativize(loc, loc)` follows `URIUtil.relativize` in the pinned reference.
It removes trailing slashes for comparison and checks the scheme, authority, and path boundary.
A relative result has no query, fragment, or source region.
A location outside the parent returns with its original metadata.

The unchanged source module supplies the list overload and `resolve`.
The native registry also supplies `jarify`, `isSameFile`, and the three range predicates.
The file comparison ignores fragments and regions, as in Prelude.isSameFilePure.
The range predicates use the reference rules for zero-length regions and whole-resource locations.
A call to `mavenize` produces an explicit UnsupportedOperation diagnostic.
That operation requires JVM repository discovery and logical URI resolution.

The fixtures use Rascal revision `92135ec11c531a9d92697ba4ea158f16a496d119`.
All 28 JVM cases and 10 focused native tests passed.
The native fixture also checks the kind and declaration range for the unsupported Maven call.

```sh
python3 experiments/location-library/reference.py
cargo test --locked --release --test locations --test location_library --test module_preparation
cargo build --locked --release --example checker_probe
```

The bounded checker probe passed Location. It stopped at line 54, column 65 in `lang::rascalcore::agrammar::definition::Layout`.
The source uses a pattern match followed by a second condition in a while guard.
It used about 1.11 GiB of peak resident memory. See [the preparation record](checker-preparation.json).
Checker initialization and execution remain unverified.

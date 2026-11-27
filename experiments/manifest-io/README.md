# Manifest IO binding

The native binding for `lang::manifest::IO::readManifest(loc)` reads a complete project resource.
It returns the main attributes and validates the subsequent named sections.
It accepts CR, LF, and CRLF line endings. It joins folded values before UTF-8 decoding.
Duplicate keys are case insensitive. The last value wins and the first spelling remains.

The pinned Rascal implementation delegates to `java.util.jar.Manifest`.
The fixtures use Rascal revision `92135ec11c531a9d92697ba4ea158f16a496d119` and JDK 11.
They compare whole-file reads from a region, folded text, duplicate keys, and catchable IO errors.
The native error check also verifies the diagnostic source.
The binding uses the existing resource byte limit and interruption checks.
Available URI schemes depend on the existing resource provider.

```sh
python3 experiments/manifest-io/reference.py
cargo test --locked --release --test manifest_io --test resources --test inline_parsing
cargo build --locked --release --lib --target wasm32-unknown-unknown
node experiments/manifest-io/wasm.cjs
cargo build --locked --release --example checker_probe
```

The original checker load probe passes the manifest declaration.
It stops before initialization at the unregistered `util::SemVer::satisfiesVersion` declaration.
The probe uses about 1.11 GiB of peak resident memory. See [the load record](checker-load.json).

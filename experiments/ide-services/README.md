# Headless IDE services

The native registry binds the declarations from the original `util::IDEServices` module.
The pinned JVM uses BasicIDEServices when the monitor supplies no IDE.
In headless mode, `browse` and `edit` print a desktop notice and return void.
Message, log, and diagnostic calls print formatted messages.
Unregistering diagnostics and applying an empty list of edits return void.

The Rust runtime sends this text to its existing evaluation output.
The pinned JVM sends it to standard error.
Nonempty file edits and interactive content return UnsupportedOperation.
Those calls require editor or content host services.

The JVM runner imports the original module and records its headless behavior.
The native test removes the ExecuteTextEdits import and supplies a small TextEdits schema.
It imports Content instead of extending the native module.
The original dependencies still require DateTime native operations and overloaded TextEdits constructors.
The full checker probe uses the unchanged source graph.
The native test checks output and the diagnostic kind and source for unavailable host operations.

```sh
python3 experiments/ide-services/reference.py
cargo test --locked --release --test ide_services --test dsl_messages --test module_extensions --test local_tags
cargo build --locked --release --example checker_probe
```

Eight JVM cases and ten focused native tests passed across the service and visibility changes.
The [load record](checker-load.json) shows that the original checker passes IDE service declaration checks.
No browser or Wasm checks ran for this increment.

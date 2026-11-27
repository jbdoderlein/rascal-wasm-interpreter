# DateTime library support

The runtime imports the original `DateTime` module. It binds `now()`,
`createDate`, the explicit-offset forms of `createTime` and
`createDateTime`, `joinDateAndTime`, and `splitDateTime`.
The functions use the existing datetime value representation.
`now()` uses the existing wall clock and returns a UTC value.

Constructors support years 0 through 9999. The overloads that use the
host default timezone return `UnsupportedOperation`. Date arithmetic,
format-based parsing and printing, and random dates also return
`UnsupportedOperation` when called.
The invalid-input cases in the fixture use Rust diagnostics in place of
the JVM's wrapped Java exceptions.

The reference runner sets the JVM timezone to Europe/Paris. The Wasm test
supplies fixed clock values and checks the UTC timestamp, including a
value before the Unix epoch.

```sh
python3 experiments/datetime-library/reference.py
cargo test --locked --release --test datetime_library --test datetime
cargo build --locked --release --lib --target wasm32-unknown-unknown
node experiments/datetime-library/wasm.cjs
```

See the [checker load record](checker-load.json) for the result of the
unchanged workspace probe.

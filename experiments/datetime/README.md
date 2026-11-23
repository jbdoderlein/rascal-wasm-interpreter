# Datetime scalar support

Date: 2026-11-23.
Reference: Rascal `92135ec11c531a9d92697ba4ea158f16a496d119`, with vallang 1.1.1.

## Implemented scope

The runtime now has a datetime primitive type and scalar value.
It supports declarations, function parameters and results, typed patterns, containers, datatype fields, and type reification.
Datetime is not represented as a user-defined node or a placeholder named type.

Supported source literals include:

```rascal
datetime day = $2024-02-29$;
datetime stamp = $2024-02-29T12:34:56.789+02:30$;
```

Dates use the Gregorian calendar. Timestamps retain their explicit numeric offset.
Calendar validation rejects invalid dates, times, and offsets.
The supported timestamp text has three fractional digits and a numeric offset with hours and minutes.
Source grammar recognition follows the pinned DatePart, TimePartNoTZ, and TimeZonePart shapes.
The evaluator retains the pinned rejection of several forms that its source grammar accepts.
These include compact dates, time-only source literals, Z offsets, and absent or short millisecond fractions.

Field reads support year, month, day, century, hour, minute, second, millisecond, and both offset components.
The isDate, isTime, and isDateTime flags and the justDate and justTime projections are implemented.
A missing component produces UnsupportedOperation. An unknown field produces UndeclaredField.
The projections can produce time-only values even though the pinned time-only source literal path rejects its input.
ValueIO can read canonical date, explicit-offset datetime, and explicit-offset time values.

Datetime comparison operators use instant ordering for timestamps and require matching date/time kinds.
Collection-key equality retains the component and offset representation.
Two timestamps with different offsets can therefore compare equal while remaining distinct set entries.
The same distinction applies to memo keys through the existing value-key comparison.
Reification uses the existing datetime Symbol constructor.
No host import, resource scheme, library snapshot, or ownership model changed.

## Reference evidence

The pinned semantics/dynamic/JustDate.java, DateAndTime.java, and JustTime.java delegate literal conversion to StandardTextReader.
JustTime also removes colons before that conversion.
DateTimeResult.java defines field reads, component projections, comparison rules, and mixed-kind rejection.
The vallang 1.1.1 DateTimeValues classes use java.time LocalDate and OffsetDateTime for their underlying values.
The installed bytecode was inspected with javap. No dependency source or revision changed.

The original checker needs map[MODID,datetime] and the explicit-offset startOfEpoch literal in CheckerCommon.rsc.
This increment supports those forms. It does not establish execution of that complete module.

## Executed checks

```sh
python3 experiments/datetime/reference.py
cargo test --locked --release --test datetime --test value_io --test basic_language --test type_reification
cargo build --locked --release --example checker_probe
cargo build --locked --release --target wasm32-unknown-unknown --lib
node experiments/datetime/wasm.cjs
cargo fmt --all -- --check
git diff --check
```

All 25 reduced JVM observations pass and match native Rust and production Wasm.
The runner checks the pinned revision and evaluator class location.
Cases cover field values, projections, offset equality, distinct keys, value-typed comparisons, map and datatype fields, reification, text values, and calendar boundaries.
Rejected cases compare diagnostic kinds, input URIs, offsets, and lengths.
An invalid signed offset in text input remains catchable as ParseError.

Twenty-one distinct focused native tests pass across the four listed targets.
After the final datetime reader validation change, only datetime and value_io were repeated.
Twenty-seven selected Wasm checks pass. They include the reference cases, the explicit default-timezone limit, and session recovery.
The smoke script includes the new helper for a future broader checkpoint.
No full suite, browser, gallery, language-exercise refresh, or deployment ran for this increment.

## Remaining limits

Literals and text input that require the host default timezone return UnsupportedOperation.
They do not silently use UTC.
Named-zone conversion, the DateTime library's native operations, datetime arithmetic, and field updates are not implemented by this increment.
Additional lexical forms and complete date/time error-message parity are not established.
The verified source ranges are retained separately from message text.

## Checker preparation

The first bounded probe used 60 million interruption polls, 30 seconds, and 2 GiB address space.
It passed the original datetime declaration but exhausted the poll budget later in CheckerCommon.rsc.
checker-preparation-initial.json retains that budget result. It is not a new language failure.

A second probe raised the poll bound to 90 million and kept the other bounds.
It completed after 60,896,251 polls in about 12.7 seconds.
checker-preparation.json records the next syntax blocker at CheckerCommon.rsc line 272, column 30:

```rascal
Module dummyModule = [Module] "module DummyModule";
```

Inline typed parsing is the next source syntax gate.
No static module source was missing. No checker initializer or checking function ran.
Earlier unresolved native and resource services remain outside this preparation result.

# D21 resource-read reference study

Date: 2026-11-17. Status: complete for 28 selected JVM cases.
Reference revision: `92135ec11c531a9d92697ba4ea158f16a496d119`.
The final verification passed all 28 cases.
No Rust, browser, reference-source, or public interface files changed.

The study followed `PLAN.md`, the confirmed D21 decision, and the text, parser, and library sections of `DISCOVERY.md`.
The JVM loaded `Evaluator` from the existing `rascal/target/classes` directory.
The script did not run Maven or rebuild the reference.
The reference worktree was clean before and after the run.
Java was Corretto 11.0.33. Its default charset was UTF-8.

Run this command from the repository root:

```sh
python3 experiments/project-resources/reference/run.py
```

The command requires the existing classes and `experiments/reference/build/classpath.txt`.
It compiles only the local Java harness.
It recreates thirteen byte fixtures within the permitted experiment directory.
The grammar module uses `lexical S = [a-z\U01F600\r\n]+;`.
A process-local logical resolver maps `project://resource-reference/` to that fixture directory.
The resolver returns a file URI without region data. The reference registry transfers region data to that URI.
The resolver exists only for this fixture root. It is not a production path-validation implementation.

The [cases](../../experiments/project-resources/reference/cases.json) contain commands and fixed expected results.
The [results](../../experiments/project-resources/reference/results.json) retain exact JVM values and diagnostic locations.
The [environment record](../../experiments/project-resources/reference/environment.json) contains commands, fixture bytes, hashes, revision, and worktree status.
The [JVM record](../../experiments/project-resources/reference/jvm.json) identifies the loaded classes and default charset.
The [run log](../../experiments/project-resources/reference/build/probe.log) contains the JVM output.

**Selected read signatures and options**

The pinned [IO declaration](../../rascal/src/org/rascalmpl/library/IO.rsc#L575) is:

```rascal
str readFile(loc file, str charset="UTF-8", bool inferCharset=!(charset?))
```

The study checks four forms on empty, Unicode, and UTF-8 BOM files:

```rascal
readFile(file)
readFile(file, charset="UTF-8")
readFile(file, inferCharset=false)
readFile(file, charset="UTF-8", inferCharset=false)
```

All four forms give the same value for each selected file.
An explicit `charset` disables inference unless the caller also sets `inferCharset=true`.
When inference is true, the Java implementation ignores the supplied charset.
The selected `charset="ISO-8859-1", inferCharset=true` case returns the correct UTF-8 text.
This case does not establish general ISO-8859-1 support in the new runtime.
These are keyword options. The study does not claim positional charset overloads.
Source: [Prelude.readFile](../../rascal/src/org/rascalmpl/library/Prelude.java#L1172).

**Decoded values**

The Unicode fixture has eight codepoints, nine UTF-16 code units, and eleven UTF-8 bytes.
Its value is `"a😀\r\nb\rc\n"`.
The JVM preserves CRLF, lone CR, lone LF, and the astral character.
All four option forms read the empty file as `""`.
All four forms remove the initial UTF-8 BOM.
The BOM does not contribute to the string length or parse positions.

The malformed fixture bytes are `61 c3 28 62 74 61 69 6c`.
Both default inference and explicit UTF-8 with `inferCharset=false` return `"a\ufffd(btail"`.
The malformed sequence occurs within the 32-byte detection sample.
A second fixture contains 40 ASCII `a` bytes, then `ff 7a`.
Both paths return 40 `a` characters followed by `"\ufffdz"`.
Thus, these malformed byte sequences cause replacement, not rejection, on this JVM.

Three additional cases check replacement grouping for encoded surrogate bytes.
Each case calls `readFile(loc, charset="UTF-8", inferCharset=false)` on the exact bytes below.

| Fixture | Bytes | Exact decoded value | Decoded codepoints |
| --- | --- | --- | --- |
| `surrogate.txt` | `ED A0 80` | `"\ufffd"` | `U+FFFD` |
| `surrogate-truncated.txt` | `ED A0` | `"\ufffd"` | `U+FFFD` |
| `surrogate-ascii.txt` | `ED A0 41` | `"\ufffdA"` | `U+FFFD U+0041` |

The first case replaces all three bytes with one replacement character.
The second case replaces both bytes with one replacement character at EOF.
The third case replaces the first two bytes with one replacement character and preserves ASCII `A`.
The native decoder must match these replacement groups exactly.
Replacement-character presence alone is not a sufficient check.
These fixed values provide checks for an implementation that differs from Rust `from_utf8_lossy` grouping.
This study did not execute a Rust decoder comparison.

Default inference can use the JVM charset when detection fails. This run used UTF-8.
Do not generalize the default-inference result to a different JVM charset or resolver metadata.

The UTF-16LE BOM fixture returns `"ab"` with default inference.
Explicit UTF-8 with `inferCharset=false` throws `IO(...)` for the conflicting BOM.
This is a decode failure after a successful file open, not `PathNotFound`.
Source: [UnicodeInputStreamReader](../../rascal/src/org/rascalmpl/unicode/UnicodeInputStreamReader.java#L63).
Its Java `InputStreamReader` instances use replacement decoding.
Detection uses a 32-byte sample in [UnicodeDetector](../../rascal/src/org/rascalmpl/unicode/UnicodeDetector.java#L37).

The initial implementation targets UTF-8; other encodings remain outside this increment.
Record that limit separately from the JVM's broader encoding support.
The malformed UTF-8 replacement observations above remain reference evidence for the shared decoder.
This study changes no decoder or host interface.

**Regions and parser source locations**

`readFile` counts region offsets and lengths in decoded Unicode codepoints.
It does not count UTF-8 bytes or UTF-16 code units.
For the Unicode fixture, the selected results are:

| Region | Value |
| --- | --- |
| `(1,1)` | `"😀"` |
| `(2,3)` | `"\r\nb"` |
| `(1,0)` | `""` |
| `(7,9)` | `"\n"` |
| `(99,2)` | `""` |

A region that extends beyond EOF returns the available text.
An offset beyond EOF returns empty text.
Source: [URIResolverRegistry.getCharacterReader](../../rascal/src/org/rascalmpl/uri/URIResolverRegistry.java#L900)
and [UnicodeOffsetLengthReader](../../rascal/src/org/rascalmpl/unicode/UnicodeOffsetLengthReader.java#L24).

`parse(#S, loc)` uses the same character-reader path. It parses the selected region only.
It retains the logical project URI, even when the resolver opens a physical file.
Tree and error positions start at zero within the decoded region.
They do not include the input location's original region offset.

| Case | Exact value or exception payload |
| --- | --- |
| Parse `ascii.txt`, containing `ab` | `\|project://resource-reference/ascii.txt\|(0,2,<1,0>,<1,2>)` |
| Parse Unicode text | `\|project://resource-reference/unicode.txt\|(0,8,<1,0>,<4,0>)` |
| Parse the BOM copy | `\|project://resource-reference/bom.txt\|(0,8,<1,0>,<4,0>)` |
| Parse `region.txt`, containing `xxa😀bzz`, at `(2,3)` | Text `"a😀b"`, source `\|project://resource-reference/region.txt\|(0,3,<1,0>,<1,3>)` |
| Parse `region-error.txt`, containing `xxa😀?zz`, at `(2,3)` | `ParseError(\|project://resource-reference/region-error.txt\|(2,1,<1,2>,<1,3>))` |
| Parse empty input with nonempty grammar `S` | `ParseError(\|project://resource-reference/empty.txt\|(0,0,<1,0>,<1,0>))` |
| `parser(#S)(errorLoc, errorLoc)` on `a😀\n?` | `ParseError(\|project://resource-reference/error.txt\|(3,1,<2,0>,<2,1>))` |

The Unicode result also establishes three line breaks for CRLF, CR, and LF in the selected parser input.
The parser ends at line 4, column 0.
The region error establishes one offset unit for the astral character.

The [ParseTree location overload](../../rascal/src/org/rascalmpl/library/ParseTree.rsc#L487) calls `parser(begin)(input, input)`.
The implementation calls `getCharacterReader(loc)`, not an unsliced `getInputStream(loc.top())`.
It passes only `location.getURI()` to the parser. This removes the original region coordinates from the parser origin.
Source: [RascalFunctionValueFactory.readAll and location parse](../../rascal/src/org/rascalmpl/values/RascalFunctionValueFactory.java#L571).

`parser(#S)(loc, origin)` requires `origin == loc` for location input.
The selected unequal-origin case throws Java `IllegalArgumentException`.
Its exact message is `input and origin should be equal: <input> != <origin>`.
The message contains literal placeholders. It is not a Rascal `IO` or `ParseError` constructor.
String input with a separate origin is outside this study.

**Missing files and unsupported schemes**

| Operation | Compared result |
| --- | --- |
| `readFile(missingLoc)` | Exact `PathNotFound(\|project://resource-reference/missing.txt\|)` |
| `parse(#S, missingLoc)` | Constructor `IO` |
| `readFile(unsupportedLoc)` | Constructor `IO` |
| `parse(#S, unsupportedLoc)` | Constructor `IO` |
| Explicit UTF-8 on the UTF-16 BOM fixture | Constructor `IO` |

The missing parse value contains `IO("IO error: java.io.FileNotFoundException: ...")`.
Its physical path and operating-system message remain in `results.json`.
The check compares the constructor instead of that platform-dependent message.
The unsupported scheme is `resource-reference-unsupported`.
Its `readFile` value contains `Unsupported scheme`.
Its parse value also identifies `org.rascalmpl.uri.UnsupportedSchemeException`.
No unsupported read returns empty text.
Source: [Prelude error mapping](../../rascal/src/org/rascalmpl/library/Prelude.java#L1180)
and [parser error mapping](../../rascal/src/org/rascalmpl/values/RascalFunctionValueFactory.java#L594).

The results retain two distinct location forms.
`ParseError(loc)` contains the input diagnostic location.
The separate `errorLocation` field records the Java `Throw` object's location.
For selected parse errors, that field is the declaration span:

```text
|file://{CLASSES}/org/rascalmpl/library/ParseTree.rsc|(24104,3103,<491,0>,<522,239>)
```

For selected `readFile` errors, it is:

```text
|file://{CLASSES}/org/rascalmpl/library/IO.rsc|(18622,1660,<547,0>,<576,24>)
```

The missing-file and unsupported-scheme parse errors have `errorLocation = |rascalfillinlater:///|`.
The harness retains that observed marker. It does not invent an input location for those `IO` values.
`{CLASSES}` expands to the actual absolute `rascal/target/classes` path during checks.
The results contain the complete expanded paths.

**Completion record**

Changed files are limited to this report and `experiments/project-resources/reference/**`:

- `ResourceReadProbe.java`: bounded evaluator harness and fixture-root resolver.
- `run.py`: fixture creation, local harness compilation, JVM execution, and provenance capture.
- `cases.json`, `results.json`, `environment.json`, and `jvm.json`: inputs, fixed checks, actual values, and provenance.
- `fixtures/ResourceGrammar.rsc` and thirteen fixture files: selected grammar and exact input bytes.
- `build/probe.log`: final JVM output. Local `.class` files are generated build artifacts.

Executed check: `python3 experiments/project-resources/reference/run.py` completed with exit code 0 and 28/28 passing cases.
The checks compare exact successful values, exact `PathNotFound` and `ParseError` payloads, and selected exception locations.
They compare `IO` constructors where messages depend on paths or the platform.
They compare the Java exception class for the unequal-origin case.

Unresolved coverage: other JVM default charsets, resolver charset metadata, other charset names, and other malformed byte sequences.
Line/column coordinates supplied on an input region, filters, ambiguity, recovery, and string-input parser origins were not tested.
These limits do not change the observed behavior of the selected cases.
Interface changes: none. The byte-provider and shared native/browser decoder remain the main task's responsibility.

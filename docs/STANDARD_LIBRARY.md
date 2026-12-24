# Selected standard library

Implemented: 2026-11-08.

Import the required module before a call. Both unqualified and qualified calls are supported.
These imports select Rust implementations. They do not load or execute the original library source files.
No operation in this subset requires a JVM or a runtime server service.
This increment extends the existing library bindings under decision D5.

```rascal
import List;
import Map;
import Set;
List::reverse([1,2,3]);
mapper([1,2,3], int(int x) { return x * 2; });
domain(("a":1,"b":2)) == {"a","b"};
invert(("a":1,"b":1)) == (1:{"a","b"});
sort({3,1,2});
intercalate("/", ["a","b","c"]);
```

The results are `[3,2,1]`, `[2,4,6]`, `true`, `true`, `[1,2,3]`, and `"a/b/c"`.

## List

| Functions | Supported signatures |
| --- | --- |
| Size | `size(xs)`, `isEmpty(xs)` |
| Ends | `head(xs)`, `getFirstFrom(xs)`, `last(xs)`, `head(xs,n)`, `tail(xs)`, `tail(xs,n)`, `prefix(xs)` |
| Selection | `elementAt(xs,index)`, `slice(xs,start,length)`, `take(n,xs)`, `drop(n,xs)`, `takeOneFrom(xs)` |
| Updates | `delete(xs,index)`, `insertAt(xs,index,element)`, `remove(xs,index)`, `push(element,xs)` |
| Indexes | `index(xs)`, `indexOf(xs,element)`, `lastIndexOf(xs,element)` |
| Structure | `reverse(xs)`, `concat(xss)`, `dup(xs)`, `toSet(xs)`, `toRel(xs)`, `permutations(xs)`, `split(xs)`, `headTail(xs)`, `pop(xs)` |
| Text and counts | `intercalate(separator,xs)`, `intersperse(separator,xs)`, `distribution(xs)`, `toString(xs)`, `itoString(xs)` |
| Callbacks | `mapper(xs,function)`, `reducer(xs,function,unit)` |
| Order and sum | `min(xs)`, `max(xs)`, `sort(xs)`, `sum(xs)` |

`head(xs,n)` returns the first `n` elements. `tail(xs,n)` returns the last `n` elements.
Both require enough elements. `take` and `drop` permit a count above the list length.
`slice` takes a start index and a length. The complete selected region must exist.
`elementAt` accepts negative indexes. `delete` and `insertAt` require nonnegative indexes.
`remove` leaves the list unchanged when the index does not exist.
`dup` removes repeated values and preserves the first occurrence.
`takeOneFrom` returns the selected element and the remaining list.
`toRel` returns the set of adjacent pairs. `permutations` returns a set of lists.
Updates return new values. They do not change the input binding.

## Map

| Functions | Supported signatures |
| --- | --- |
| Size | `size(m)`, `isEmpty(m)` |
| Keys and values | `domain(m)`, `range(m)`, `delete(m,key)` |
| Restrictions | `domainR(m,keys)`, `domainX(m,keys)`, `rangeR(m,values)`, `rangeX(m,values)` |
| Conversion | `invert(m)`, `invertUnique(m)`, `toList(m)`, `toRel(m)`, `toString(m)`, `itoString(m)` |
| Callbacks | `mapper(m,keyFunction,valueFunction)` |

`R` retains selected entries. `X` excludes selected entries.
`invert` collects original keys into sets. `invertUnique` requires unique original values.
`toRel` pairs each key with its value. When the declared value type is a list or set, it pairs the key with each member.
A map field label selects the set of keys or values for that label.
Map `mapper` applies separate functions to keys and values.
If transformed keys are equal, a later entry replaces the earlier entry.
Map iteration order does not specify which unequal value survives that collision.

## Set

| Functions | Supported signatures |
| --- | --- |
| Size | `size(s)`, `isEmpty(s)` |
| Conversion | `toList(s)`, `union(sets)`, `toMap(pairs)`, `toMapUnique(pairs)`, `toString(s)`, `itoString(s)` |
| Selection | `takeOneFrom(s)` |
| Callbacks | `mapper(s,function)`, `reducer(s,function,unit)` |
| Order and sum | `min(s)`, `max(s)`, `sort(s)`, `sum(s)` |

`mapper` removes repeated results. `union` combines a set of sets.
Sets and maps do not promise an iteration order.
Enumeration of sets of 32-bit integers and maps with 32-bit integer keys
follows the pinned JVM trie order.
Use `sort` when a list with a specified order is required.
For set reducers, use an operation that does not depend on iteration order.

## Additional collection functions

List also supports `sort(xs,less)`, `takeWhile(xs,predicate)`, `merge(left,right)`, `merge(left,right,lessOrEqual)`, `mix(left,right)`, `upTill(n)`, `toMap(pairs)`, and `toMapUnique(pairs)`.
`toMap` collects values for repeated keys into lists. `toMapUnique` requires distinct keys.
`takeWhile` stops at the first false predicate.
`dropWhile` is not a function in the pinned List source.

List also supports `isSorted(xs)`, `isSorted(xs, less=f)`, `shuffle(xs)`, `shuffle(xs,seed)`,
`group(xs,similar)`, `unzip2(pairs)`, `unzip3(triples)`, and `top(xs)` (D50).
`shuffle(xs,seed)` gives the same order as the JVM. It uses `java.util.Random` and the vallang integer hash.
`shuffle(xs)` uses the runtime entropy source. `top([])` throws `CallFailed([[]])`.

Set also supports `sort(s,less)`, `power(s)`, `power1(s)`, `getSingleFrom(s)`, `group(s,similar)`,
`classify(s,getClass)`, and `index(s)` (D50).
`getSingleFrom` throws `CallFailed([s])` when `s` does not have exactly one element.
`group` sorts with `similar(a,b) ? false : a < b` and takes runs, as Set.rsc does.
That comparator is not a total order when `similar` is not compatible with `<`.
Then the groups depend on the set iteration order, and they can differ from the JVM groups.
`index` numbers the elements in the set iteration order.
`power1` excludes the empty subset.
The power-set result grows exponentially. Each construction loop checks interruption.
Negative or oversized `upTill` counts produce `UnsupportedOperation`.
The implementation does not reproduce the reference's private cache-dependent negative-count behavior.

Comparator sorting uses a merge sort and checks interruption during comparisons.
The comparator must return a Boolean and must not compare an element as less than itself.
The reference List sort shuffles its input before sorting. Callback and tie order are not fixed by this API.
Source evidence: [Prelude.java](../rascal/src/org/rascalmpl/library/Prelude.java:1674).

## String

The String bindings support these functions:

- `size`, `isEmpty`, `reverse`, `charAt`, `chars`, `stringChar`, `stringChars`, and `isValidCharacter`.
- `contains`, `startsWith`, `endsWith`, `findAll`, `findFirst`, and `findLast`.
- `squeeze(str, str)` and `squeeze` with a reified character class.
- `replaceAll`, `replaceFirst`, `replaceLast`, and two- or three-argument `substring`.
- `split`, `trim`, `removeWhitespace`, and `escape`.
- One- or two-argument `toInt`.
- Two- or three-argument `left`, `right`, and `center`.
- `capitalize`, `uncapitalize`, and `toLowerCase`.
- `wrap(str, int)` and `toLocation(str)` (D50).

`wrap` follows Prelude.wrap and uses `\n` as the line separator.
When only spaces remain after a break and they are longer than the width, the JVM fails with an index error.
The runtime reports `UnsupportedOperation` for that case.
`toLocation` uses the first line that contains `://` and splits it at its last `://`.
The JVM regex match uses `find`, and `.` does not match a line terminator.
Without `://`, the result is `|cwd:///s|`.

Character indexes count Unicode scalar values. Search includes overlapping matches.
An empty search string matches every boundary. Replacement with an empty search string leaves the input unchanged.
`split(separator,input)` removes trailing empty fields, as the pinned Java implementation does.
`trim` removes boundary characters through U+0020. It does not use Rust's broader whitespace trim.
`escape` replaces individual characters. It does not replace arbitrary substrings.
`squeeze` collapses consecutive copies of a selected character.
The reified overload keeps line terminators, as its Rascal regex does.
The string overload supports character ranges, negation, and Unicode digit classes.
It reports unsupported syntax for nested regex classes and class operations.
`toInt` recognizes the reference decimal, octal, and hexadecimal forms. Its second argument selects a radix.
Capitalization uses generated scalar case tables from the pinned JDK.
Generate the tables with `experiments/reference/UnicodeCaseTables.java`.
`toLowerCase` uses the pinned JDK's case mappings for the English (US)
reference locale.
It reports `UnsupportedOperation` for capital Greek sigma, which needs
Java word-boundary rules for contextual lowercasing.

Isolated UTF-16 surrogates cannot be stored in Rust strings.
`stringChar` and `stringChars` report `UnsupportedOperation` for such construction.
An empty-separator split that would divide a surrogate pair reports `UnsupportedOperation`.
Non-ASCII integer text remains unsupported. Empty padding reports an explicit limit when padding must grow.
These limits remain separate from matching reference behavior.

## Boolean and Node

`import Boolean;` supplies `arbBool()`, `fromString(str)`, `toInt(bool)`, `toReal(bool)`, and `toString(bool)`.
`fromString` accepts exactly `"true"` and `"false"`. Other strings raise `IllegalArgument`.
`toReal` returns `1.0` or `0.0`, as the Rascal source does.

`import Node;` supplies `arity`, `getName`, `getChildren`, `getKeywordParameters`, and `toString` for general nodes and supported ADT values.
`unset` removes explicit keyword values by name or by a set of names.
`unset(x)` removes all explicit keyword values. Declared defaults still apply.
`getChildren` returns `list[value]`.
`getKeywordParameters` returns only explicit keyword values. It does not evaluate ADT defaults.
String calls construct general nodes. Functional updates can add and replace their keywords. See [general nodes](NODES.md).
Additional Node library operations remain unsupported.

## Content and the complete library

[Content values and local callbacks](CONTENT_RUNTIME.md) support the selected App dependency.
[Static Content](CONTENT.md) has a separate optional browser display feature.
The [complete source inventory](STDLIB_PORTABILITY.md) covers all 479 library source modules.
That inventory records dependencies. It does not establish runtime support.
Many source-only modules require generic ADTs, advanced patterns, relations, visits, or general module loading.
Those language requirements must be implemented before their complete library modules can run.

## Types, errors, and limits

The selected operations retain the applicable declared element types and tuple labels.
Callbacks use the existing function evaluator, captured scopes, and collector.
Callbacks can return closures or use data constructors. Function parameter patterns check runtime values.
A broad argument type does not prevent a match when its value has the required type.
Callback type compatibility follows the pinned function overlap rules.
Interruption preserves the REPL context and completed assignments.
An interrupt remains visible through fallback expressions.

Only directly imported modules expose functions. Imports do not expose dependency functions.
A call with an unavailable signature reports `CallFailed`.
An unavailable qualified module reports `UndeclaredModule`.
Empty-list access reports `EmptyList`. Empty-set minimum and maximum report `EmptySet`.
Empty-list sum reports `EmptyList`. Empty-set sum reports `ArithmeticException`.
Invalid list regions report `IndexOutOfBounds`. `invertUnique` collisions report `MultipleKey`.
Fallback can handle these runtime errors.

Ordering supports integer and string collections. Sum supports integer collections.
Other Rascal numeric types remain unsupported.
Random selection, relation conversions, and other unlisted signatures remain unsupported.
Negative `take` and `drop` counts produce `UnsupportedOperation`.
Indexes outside the signed 64-bit range produce `UnsupportedOperation`.
The implementation does not reproduce Java integer truncation or internal Java failures.
The default sort uses insertion sort and checks interruption during comparisons.
Its worst-case work grows with the square of the collection size.
Library functions used as typed callback arguments remain unsupported. Use a Rascal closure as a callback.
General module loading and execution of library source remain separate work.

## Reference and checks

Reference revision: `92135ec11c531a9d92697ba4ea158f16a496d119`.
The [cases](../experiments/reference/stdlib-cases.json) and [results](../experiments/reference/stdlib-results.json) record JVM observations.
Tests compare unordered collections through Rascal equality and membership.
They do not require a set or map display order.
Errors check the language error kind, source identity, and valid location bounds.
Exact JVM location and message parity remain outside this suite.

Source evidence:

- [List.rsc](../rascal/src/org/rascalmpl/library/List.rsc): signatures, Rascal bodies, and overloads.
- [Map.rsc](../rascal/src/org/rascalmpl/library/Map.rsc): restrictions, conversion, and callback behavior.
- [Set.rsc](../rascal/src/org/rascalmpl/library/Set.rsc): set operations and the empty-set sum error.
- [Prelude.java](../rascal/src/org/rascalmpl/library/Prelude.java:1652): collection primitives and bounds.
- [OverloadedFunction.java](../rascal/src/org/rascalmpl/interpreter/result/OverloadedFunction.java:388): failed overload calls.

The complete implementation passes 226 native tests, 764 production Wasm checks, and 208 Chromium checks.
The enabled Content build passes the same 764 Wasm checks and 213 Chromium checks.
The parser Wasm example passes 25 checks. Formatting and Clippy with warnings denied pass.

The initial collection suite has 102 matching JVM observations.
The collection expansion has 86 matching observations.
The text suite has 96 observations. Native Rust and production Wasm match 92 cases and report four explicit limits separately.
The static Content suite has 19 matching observations.
Native Rust and production Wasm compare the same value/error targets.
The observations include empty inputs, bounds, integer/string distinctions, import visibility, tuple labels, callback types, and error fallback.
Additional tests cover closure retention, immutable input values, callback recursion, and interruption recovery.

Repeat the JVM comparisons with the existing compiled reference:

```sh
python3 - <<'PYTHON'
import json
from pathlib import Path
import subprocess
import tempfile

root = Path.cwd()
here = root / 'experiments/reference'
classpath = ':'.join([str(here / 'build'), str(root / 'rascal/target/classes'), (here / 'build/classpath.txt').read_text().strip()])
with tempfile.TemporaryDirectory(prefix='rascal-stdlib-') as directory:
    outputs = Path(directory) / 'results.json'
    subprocess.run(['java', '-Xmx2g', '-cp', classpath, 'ReferenceProbe', str(here / 'stdlib-cases.json'), str(here / 'modules'), str(outputs), str(root / 'rascal/target/classes'), str(root / 'examples')], check=True, timeout=180)
    observed = json.loads(outputs.read_text())
    assert len(observed) == 102
    assert all(case['passed'] for case in observed)
    print('102/102 standard-library reference comparisons passed.')
PYTHON
```

The additional fixtures are `text-library-cases.json`, `collection-library-cases.json`, and `content-cases.json` in the same reference directory.
Use the same ReferenceProbe invocation with the corresponding case and output paths.
The source-only inventory has its own reproducible check in [the portability report](STDLIB_PORTABILITY.md).

Run the implementation checks from the repository root:

```sh
cargo test --locked --test stdlib --test stdlib_extras --test text_library --test content
./scripts/build-repl.sh
node scripts/repl-wasm-smoke.cjs
node experiments/browser-checks/run.cjs
```

## Type declarations

`import Type;` supplies native Symbol, Production, and related constructors for the supported reification path.
Use the reification constructors without a module qualifier.
The selected `Type::typeOf` and `Type::typeCast` calls also accept a module qualifier.
`eq`, `lub`, `glb`, `intersects`, `comparable`, `equivalent`, and `make` are also supported (D50).
`eq` compares without number coercion. `lub` and `glb` accept two Symbols or two reified types.
`glb` follows the vallang 1.1.2 `glbWith*` rules. For two function types it takes the
`glb` of the results and the `lub` of the parameters.
A tuple glb keeps labels only when both tuples have the same labels. A void field makes the
tuple `void`, a map `map[void,void]`, and a parameterized ADT loses its parameters, as in the JVM.
`#map[K,V]` with a void field reifies to `map(void(),void())`, as `BasicType.Map` does.
`tests/stdlib_additions.rs` compares all 1521 pairs of 39 types with a JVM table.
The upstream lattice properties use `type[value]` parameters, which always receive `#value`.
See [upstream issue 17](UPSTREAM_ISSUES.md).
`make(#D, name, args)` and `make(#D, name, args, keywordArgs)` throw `IllegalArgument(#D)`
when no constructor of that name accepts the arguments.
`#T`, `type[T]`, and `type(symbol, definitions)` are language forms.
See [module dependencies and reification](MODULES_REIFICATION.md) for examples and limits.
The complete upstream Type module remains outside this binding.
See [the selected Salix library bindings](SALIX_LIBRARIES.md) for type inspection, casts, and limits.


## Optional values and numeric bounds

`import util::Maybe;` supplies `Maybe[&A]`, `nothing()`, and `just(&A val)`.
`import util::Math;` supplies two-argument `min` and `max` for current integer values.
Qualified calls and the qualified Maybe type are supported.
These imports also work in workspace source modules.
See [the implementation and reference checks](SALIX_LIBRARIES.md).


## String JSON operations

`import lang::json::IO;` supplies `parseJSON`, `asJSON`, `readJSON`, and `writeJSON`.
The reader and the writer follow the pinned implementation, with the differences of D53.
Both calls accept module qualifiers and work in importing workspace modules.
See [the JSON support record](JSON_LIBRARY.md) for null defaults, event-decoder checks, and explicit limits.


## Real-number additions

Selected `util::Math::min`, `max`, and one-argument `precision(num)` support current real values.
String JSON operations read and write current decimal values.
Real literals preserve scale and coefficient. Numeric equality and collection equality remain distinct.
See [real-number semantics and limits](REAL_NUMBERS.md).

## Diff dependency libraries

`import ListRelation` provides `carrier` for list relations with two through five columns.
The operation preserves row order and duplicates. It checks interruption while it flattens rows.

`import ParseTree` provides selected Tree constructor declarations and related type schemas.
Tree constructor signatures can pass through typed function arguments.
Tree construction, parsing, and Tree reification remain outside the implemented scope.
Three reification checks stop at the existing multiple-keyword ordering restriction.

The [Diff report](SALIX_DIFF.md) records the exact supported and unsupported cases.
The unchanged vis::Text node renderer and Salix Diff run against these selected interfaces.

## Exception

`import Exception` supplies selected `RuntimeException` declarations and field metadata.
Supported constructors are `IndexOutOfBounds(int)`, `ArithmeticException(str)`, `NoSuchKey(value)`,
`EmptyList()`, `EmptySet()`, `UnavailableInformation()`, `IO(str)`, `ParseError(loc)`, `Ambiguity(loc,str,str)`, and `Java(str,str)`.
`ParseTree::parse` and `ParseTree::parser` support `allowAmbiguity` and `maxAmbDepth`.
Parser callables retain their options. See [parse forests](../experiments/ambiguity/README.md).
The module does not supply all upstream constructors or overloaded declarations.
Full datatype reification reports `UnsupportedOperation` for this incomplete native schema.
See [exception handling](EXCEPTIONS.md) for generated failure values and catch limits.

## util::ParseErrorRecovery

The source module loads with Rust bindings for `hasParseErrors`,
`findAllParseErrors`, `disambiguateParseErrors`, and `pruneAmbiguities`.
These functions accept UPTR trees with `error` and `skipped` productions.
The shared parser generates these trees for selected malformed inputs
when `allowRecovery=true`. The [upstream recovery results](../experiments/upstream-tests/README.md)
record the remaining differences from the JVM.

## ValueIO

`import ValueIO` supplies typed and untyped `readTextValueString`.
It reads the selected value syntax without executing expressions.
It uses reified ADT definitions and preserves matching source constructor defaults.
`readBinaryValueFile` reads Vallang binary values from `memory:` and configured
project roots. It accepts uncompressed, gzip, and Zstandard files.
`writeBinaryValueFile` writes to `memory:`. It uses Zstandard by default.
Pass `compression=false` to write an uncompressed file.
See [text value input](VALUE_IO.md) for types, errors, limits, and comparison cases.

## Relation

`import Relation` supplies `index`, `carrier`, `carrierR`, `carrierX`, `domain`, `range`, `invert`, and `ident`.
These functions use Rust bindings. The other upstream Relation functions remain unsupported.
See [the Relation subset](RELATION_LIBRARY.md) for arities, typing, dispatch, and checks.

## Source modules with native declarations

The original `analysis::graphs::Graph` module now executes its aliases and ordinary functions from source.
Its `shortestPathPair` declaration maps to a fixed Rust operation through D20.
Unknown mappings and unsupported signatures reject module loading.
See [source native bindings](SOURCE_NATIVE_BINDINGS.md) for typing, comparison cases, and limits.

## ParseTree

`implode(type[T], Tree)` converts a parse tree to a value of the target type.
The runtime reads constructor definitions from the reified type.
It supports labeled constructors, nodes, tuples, lists, sets, optionals, and selected lexical conversions.
It retains source ranges and comments where the pinned JVM attaches them.

The runtime reports unsupported operations for same-arity constructor overloads,
non-ASCII numeric lexicals, and labeled trees without a source location.
Some malformed numeric formats have different diagnostics.
The conversion has a depth limit of 96.

The 21 cases in [the fixture](../experiments/implode/cases.json) agree on native Rust,
production Wasm, and the pinned JVM at `01991b1c25`.
Run the native comparison with `cargo test --locked --test implode`.
[Pinned implementation](../references/rascal/src/org/rascalmpl/library/Prelude.java#L2501)

## Project text files

`IO.readFile` and location input for `ParseTree.parse` now use an explicitly configured resource provider.
The native provider maps project names to filesystem roots. The browser maps them to relative HTTP roots.
Charset decoding (see "IO files and charsets"), BOM removal, codepoint regions, and error payloads match the pinned JVM.
Project file metadata, directory listing, and project writes remain unsupported.
See [D21](PROJECT_RESOURCES.md) for the implemented ABI and checks.

## IO files and charsets

Use `compressed+memory` or `compressed+tmp` to read or write a compressed
stream. The original location stores the encoded bytes. The recognized file
extensions are `.gz`, `.bz`, `.bz2`, `.xz`, and `.zst`.
The reader can also identify these formats from the file header.
Charset selection and source ranges apply to the decoded bytes and text.
Compressed append and filesystem operations on the wrapped location remain
unsupported. Use the original location for operations such as removal.
[Compressed streams decision](DECISIONS.md#d56-compressed-session-streams)

The `IO` module operates on session files with the `memory://` and `tmp:///` schemes (D31, D52).
Reads also accept bundled `stdlib:///` sources and project resources.
`src/session/io_library.rs` implements the functions. `src/unicode.rs` implements the charsets.

- Read: `readFile` (`charset=`, `inferCharset=`), `readFileEnc`, `readFileLines`,
  `readFileLinesEnc`, `readFileBytes`, `md5HashFile`, `readBase32`, `readBase64`,
  `toBase64`, and `uuencode`.
- Write: `writeFile` (`charset=`), `writeFileEnc`, `writeFileLines`, `writeFileBytes`,
  `appendToFile` (`charset=`, `inferCharset=`), `appendToFileEnc`, `writeBase32`,
  `writeBase64`, and `uudecode`.
- Files: `exists`, `isFile`, `isDirectory`, `isReadable`, `isWritable`, `mkDirectory`,
  `lastModified`, `created`, `setLastModified`, `touch`, `listEntries`, `remove`
  (`recursive=`), `rename`, `move`, `copy` (`recursive=`, `overwrite=`), `copyFile`,
  `copyDirectory`, and `find`.
- Print: `iprint` and `iprintln` (`lineLimit=`). `resolveLocation` returns its argument.

Charsets: UTF-8, UTF-16, UTF-16BE, UTF-16LE, UTF-32, UTF-32BE, UTF-32LE, US-ASCII, and
ISO-8859-1, with their JDK aliases. Another charset name gives `UnsupportedOperation`.
A write adds the byte order mark of `ByteOrderMarker`: `UTF-16` writes little-endian with
`FF FE`, and `UTF-32` writes big-endian with `00 00 FE FF`. UTF-8 has no mark.
An append does not write a mark. `appendToFile` without a charset uses the charset of the
existing file. A read with a charset checks the mark. A read without a charset infers it from
the mark or the content, as `UnicodeDetector` does.

A text write to a location with an offset and a length follows `Prelude.writeFileEnc`.
It reads the file with the charset and replaces the code points in the range with the text.
`appendToFile` keeps the range and inserts the text after it. A range past the end appends.
The result replaces the file. A missing file gives `PathNotFound` with the ranged location.
`writeFileBytes`, `writeTextValueFile`, and `writeBinaryValueFile` ignore the range and
replace the file, as `URIResolverRegistry.getOutputStream` does.

Differences from the JVM:

- `listEntries` gives the names in name order. The JVM order comes from a hash map.
- `resolveLocation(|tmp:///x|)` gives `|tmp:///x|`. The JVM gives a host `file:///` path.
- The `file:///` scheme, `watch`, `unwatch`, `registerLocations`, `unregisterLocations`,
  and `findResources` give `UnsupportedOperation` (D52).

`copy` within the `memory` scheme reproduces a JVM `MemoryResolver` defect.
An overwrite replaces the file and then gives `IO` (see UPSTREAM_ISSUES.md, entry 18).
An overwrite between `tmp` files succeeds. The `tmp` scheme uses wall-clock timestamps.
`tests/stdlib_additions.rs` compares the charsets and file operations with JVM results.

## util::Benchmark

Updated: 2026-11-23. This module uses the bundled unchanged Rascal source and fixed native bindings.
Native execution supports `realTime`, `getMilliTime`, and `getNanoTime`.
Native Linux also supports `cpuTime`, `userTime`, and `systemTime` for the current thread.
The source timing helpers and both `benchmark` overloads work with these clocks.
JVM heap statistics, heap dumps, and forced GC return explicit unsupported-operation errors when called.
Wasm supports the wall and monotonic clocks through the approved browser host bindings.
Wasm CPU timing helpers remain unsupported. Elapsed-time benchmark helpers work.
See [the implementation and checks](../experiments/benchmark-library/README.md).

## util::Monitor

Updated: 2026-11-23. The unchanged module source uses fixed bindings with the pinned NullRascalMonitor behavior.
Progress and warning events produce no output. `jobEnd` returns zero. `jobIsCancelled` retains the source declaration's void result.
The source job, voidJob, loopJob, and loopVoidJob helpers pass reduced JVM and native checks.
Cooperative interruption remains active. No progress UI or browser event protocol was added.
Wasm execution of this increment remains unverified.
See [the implementation and checks](../experiments/monitor-library/README.md).

## util::Reflective

Updated: 2026-11-23. Selected fixed bindings implement getLineSeparator, inCompiledMode, and parseModuleWithSpaces.
Module parsing uses the official fixed grammar, reads the configured resource, and returns public UPTR without executing declarations.
The source parseModule wrapper also works in the reduced API test module.
Both `getFingerprint` forms give the Java and Vallang hash codes of the pinned
interpreter for strings, numbers, Booleans, collections, tuples, nodes, and
constructors (updated 2026-12-23). Location, datetime, and function values, and
concrete applications with concrete patterns, give an explicit error.
Other Reflective calls remain explicit unsupported-operation errors.
The complete module import still needs lang::manifest::IO::readManifest. Wasm execution remains unverified for this increment.
See [the reduced comparisons and dependency limits](../experiments/reflective-library/README.md).

## util::Memo

Updated: 2026-11-23. The unchanged source provides expireAfter and maximumSize configurations.
Named module functions support bare memo tags and configuration expressions.
Caches retain successful results, use explicit argument keys, expire idle entries, and enforce configured size limits.
The session owns the caches. The scope collector traces cached closures only for reachable owners.
Retained functions keep their cache after reload. Reset removes all caches.
See [the memo record](../experiments/memo/README.md) for tested semantics, reference quirks, and remaining limits.

## Datetime language values

Updated: 2026-11-23. Datetime is now a primitive type with selected date and explicit-offset timestamp literals.
The runtime supports field reads, comparisons, projections, containers, reification, and canonical ValueIO text values.
Default-timezone conversion, field updates, arithmetic, and the DateTime module's native functions remain outside this increment.
See [the datetime checks and limits](../experiments/datetime/README.md).

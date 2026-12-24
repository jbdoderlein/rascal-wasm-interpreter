# Regex patterns for App

Implemented: 2026-11-16, under confirmed D17.

The interpreter supports a selected Java-compatible regex subset in native Rust and Wasm.
Regex literals use the shared parser. Searches use the existing pattern matcher and scope store.
The Rust `regex-syntax` and `regex-automata` crates parse the expanded regex and compile a Thompson NFA.
A private state interpreter executes that NFA with interruption checks and resource limits.
No Java, browser regex host, new Rascal value kind, or regex cache is required.

## Examples

```rascal
/^<word:[a-z]+>-<digits:[0-9]+>$/ := "item-42";
[digit | /<digit:[0-9]>/ := "a1b2"];
[<rest,ext> | /^\/salix\/<rest:.*?>\.<ext:[^.]*>$/ := "/salix/assets/main.js"];
```

The results are `true`, `["1","2"]`, and `[<"assets/main","js">]`.
Both App route forms also execute inside Request constructor patterns in the module fixture.
The fixture does not load the complete App module.

## Supported behavior

A regex searches the subject. It does not require a complete match unless anchors require it.
Matches occur in order and do not overlap. A later condition can request the next match.
A becomes pattern binds the complete subject, not the matching substring.
Regex patterns work in conditions, comprehensions, structural patterns, function formals, switch, and catch handlers.
A standalone regex expression reports `SyntaxError`.
A double slash starts a line comment. It does not provide an empty command regex.

The selected syntax includes literals, ordinary classes, alternatives, capturing and noncapturing groups,
greedy and reluctant repetition, named Rascal captures, and the outer `i`, `m`, `s`, and `d` modifiers.
Plain Unicode literals, ordinary Unicode classes, and nonempty Unicode dot matches are supported.
The `i` modifier and predefined character or boundary classes currently require ASCII subjects.
Unicode case matching also requires an explicit error when the expanded pattern contains non-ASCII characters.

Named captures use `<name:pattern>`.
The matcher skips whitespace immediately after the colon. It preserves
whitespace in the rest of the capture body.
An unmatched capture starts as an empty string.
During enumeration, an unmatched capture retains the value from the previous match.
For example, `/<x:a>|<y:b>/` over `abba` produces
`<"a","">`, `<"a","b">`, `<"a","b">`, and `<"a","b">`.
Closures retain captured strings after command collection.

`<name>` interpolates an existing value when that name is not an earlier capture.
At the top level, `<name>` matches the text of an earlier capture of that name.
The implementation follows the pinned interpolation escape set.
For example, an interpolated `a{2}` matches `aa`. Braces are not automatically escaped.
Interpolation inside a named capture and inside an ordinary class is supported.

The state interpreter implements the selected Java line-anchor rules.
`$` can match before a final line terminator.
CR, LF, CRLF, NEL, LS, and PS have reference checks.
The `d` modifier selects LF-only line handling. The `s` modifier permits line terminators in dot matches.

Leading `(?s)` enables dot matching across line terminators.
The extended matcher supports positive and negative lookahead without captures.
It also supports positive and negative lookbehind with a finite match length and no captures.
Both paths use the same search budget and interruption checks.

## Explicit limits

The 114-case reference inventory has 93 matching implementation observations and 21 explicit unsupported cases.
The unsupported cases cover these families:

- Multiple-digit numeric backreferences, nested lookaround, and lookaround with captures.
- Other inline flag forms, atomic groups, and possessive repetition.
- Java quoting, Java-specific properties, and unimplemented escapes such as `\Z`.
- Java class operations, nested classes, and a literal closing bracket at the start of a class.
- Capture and interpolation names outside the current alphanumeric expansion rule.
- Colliding generated names for anonymous captures.
- Repetition of a nullable expression. Java capture results can differ from the NFA result for this form.
- Unicode subjects with case matching or predefined character and boundary classes.
- Empty searches over supplementary characters and explicit surrogate escapes.

These cases report `UnsupportedOperation`. They do not return approximate match results.
String visits can rewrite the range of a regex match.
This subset does not claim complete Java regex compatibility.

## Host limits

A regex source and its expanded source permit at most 4096 bytes.
A single interpolated value also has a 4096-byte text limit.
A regex permits at most 32 captures and a syntax nesting depth of 64.
The compiled NFA permits at most 256 KiB.
A search cursor permits at most 1,000,000 state attempts.
The visited-state limit is 262,144. The pending-stack and capture-undo limits are 65,536 entries each.
Exceeding a bound reports `ResourceLimit`.

The state interpreter checks interruption at least every 64 attempts and before it returns a match.
It preserves ordered alternatives and capture restoration during search.
Enumeration retains one cursor and the previous capture values. It does not collect all matches first.
Interruption and resource limits preserve completed session writes.
A catch handler or finally return cannot replace these host diagnostics.

## Executed checks

The [reference suite](../experiments/regex/cases.json) records 114 pinned observations.
Eleven diagnostic records match, including ten exact source spans compared by native tests.
Each isolated command uses a fresh evaluator. Module checks retain their evaluator across commands.
The diagnostic runner applies the same session rule.

Native tests cover reference values and errors, captured closures, compilation bounds, search bounds, and interruption inside search.
Both production Wasm suites run the same reference inventory, module fixture, and resource checks.
Browser checks cover capture enumeration, App route extraction, case matching, catch patterns, and unsupported lookaround.

LanguageExercise advances from 61 to 63 passing cases. The remaining 19 cases are unsupported.
Native and Wasm exercise results agree on values, diagnostics, source positions, and stopping phases.
See [the task report](tasks/REGEX.md) for the complete check counts.

## Remaining Salix work

App now parses past both regex patterns.
At this increment, its next observed blocker was string interpolation in a pattern on line 159.
The later [string-pattern increment](STRING_PATTERNS.md) removes that blocker. App now parses in full.
See [the source observation](../experiments/regex/next-blocker.json).
This diagnostic does not establish all later App requirements.
The remaining imported declarations, original Counter cycle, and browser event/DOM interface are later targets.
OPFS remains on the approved backlog.

## Reference sources

Rascal revision: `92135ec11c531a9d92697ba4ea158f16a496d119`.
Salix revision: `3a803dfd11ede584201f43a741a9ef56b62da5c2`.

- [Regex expansion and interpolation](../rascal/src/org/rascalmpl/semantics/dynamic/RegExpLiteral.java).
- [Regex matching and captures](../rascal/src/org/rascalmpl/interpreter/matching/RegExpPatternValue.java).
- [Regex grammar](../rascal/src/org/rascalmpl/library/lang/rascal/syntax/Rascal.rsc:445).
- [Upstream regex checks](../rascal/src/org/rascalmpl/library/lang/rascal/tests/functionality/RegExp.rsc).
- [App route patterns](../salix-core/src/main/rascal/salix/App.rsc:147).

## Reproduce

```sh
python3 experiments/regex/run-reference.py
cargo test --test regex
cargo run --quiet --example module_parse_probe -- salix-core/src/main/rascal/salix/App.rsc
npm run build --prefix betterrascal
cp betterrascal/src/rascal_wasm_interpreter.wasm web/rascal_wasm_interpreter.wasm
node betterrascal/tests/wasm.cjs
node scripts/repl-wasm-smoke.cjs
node betterrascal/tests/browser.cjs
python3 experiments/language-exercise/run.py --check
```

# Documentation tags: pinned JVM observations

Date: 2026-11-09.
Status: complete. Reference inputs are stable for comparison checks.
Scope: reference observations only. No runtime architecture or language policy changes.

## Result and reproduction

The final run matches all 47 command observations.
The run includes 40 accepted commands and seven expected reference errors.
All 31 pure command checks return `true`.
A supplementary probe checks stored tag values for 16 of these cases.
It also checks one function redeclaration sequence.
These supplementary checks do not add 17 independent language cases to the 47-case inventory.

Run from the project root:

```sh
python3 experiments/reference/tags-run.py
```

The runner reuses `experiments/reference/build/ReferenceProbe.class`.
It does not rebuild the reference or change the shared harness.
It compiles only `tags-inspect.java` into `tags-build/`, then removes the generated class.
Both probes check the evaluator origin against `rascal/target/classes`.
The second search path is `salix-core/src/main/rascal`.

Pinned inputs:

| Input | Revision or value |
| --- | --- |
| Rascal | `92135ec11c531a9d92697ba4ea158f16a496d119` |
| Salix | `3a803dfd11ede584201f43a741a9ef56b62da5c2` |
| Java | Corretto OpenJDK 11.0.33 |
| Reference submodule changes | None |
| Salix submodule changes | None |

[tags-environment.json](../../experiments/reference/tags-environment.json) records commands, hashes, revisions, Java details, and the captured probe output.
[tags-cases.json](../../experiments/reference/tags-cases.json) contains the exact commands and diagnostic expectations.
[tags-results.json](../../experiments/reference/tags-results.json) contains the JVM command observations.
[tags-values.json](../../experiments/reference/tags-values.json) contains the stored tag values and function observations.

## Syntax and placement

The grammar defines three tag forms:

```rascal
@doc{brace text}
@Flag
@x=1+2
```

`Tags` is a sequence of zero or more tags.
Tags precede visibility and function modifiers.
`@doc{D} public int f()=1;` succeeds.
`public @doc{D} int f()=1;` fails to parse.
`@doc{D} test bool f()=true;` succeeds.
`test @doc{D} bool f()=true;` fails to parse.
Whitespace between `@`, the name, and the opening brace is accepted.

Source: [Rascal.rsc](../../rascal/src/org/rascalmpl/library/lang/rascal/syntax/Rascal.rsc), lines 150–151, 582–585, 601–602, 754–759, 786–789, and 898–901.

| Placement | Observed result | Case or fixture |
| --- | --- | --- |
| Before a module header | Accepted | `TagsFixture.rsc` |
| Module data, abstract data, alias, global, public function, private function | Accepted | `TagsFixture.rsc`, original `salix::Node` |
| REPL function, data, alias, global | Accepted | `tags-repl-*` |
| Local named function | Accepted | `tags-doc` and related cases |
| Local variable | Parse error | `tags-local-variable` |
| After visibility or the `test` modifier | Parse error | `tags-public-after`, `tags-modifier-after` |

Local function declarations use `FunctionDeclaration`, which includes tags.
Local variable declarations use `LocalVariableDeclaration`, which does not include tags.
Source: [Rascal.rsc](../../rascal/src/org/rascalmpl/library/lang/rascal/syntax/Rascal.rsc), lines 458–460 and 642–643.

The fixture checks public data, alias, global, and function use.
Its private function works inside the module.
An unqualified REPL call to that private function reports `UndeclaredVariable`.
Tags do not make that function public.

These REPL and local observations describe the JVM only.
They do not establish support in the project runtime.

## Tag values and evaluation

`NamedFunction.parseTags` stores tags in a map keyed by the tag name.
It removes the outer braces from brace text.
It does not decode escapes or remove internal whitespace.
A bare tag stores an empty string.
An expression tag stores its evaluated value.
A later tag with the same name replaces the earlier map entry.
Source: [NamedFunction.java](../../rascal/src/org/rascalmpl/interpreter/result/NamedFunction.java), lines 261–298.

The supplementary probe checks these stored values with vallang equality.
The following table uses JSON notation for strings.

| Source | Stored value |
| --- | --- |
| `@doc{hello}` | `"hello"` |
| `@license{BSD}` | `"BSD"` |
| `@contributor{A}` | `"A"` |
| `@synopsis{S}` | `"S"` |
| `@exercise{E}` | `"E"` |
| `@Flag` | `""` |
| `@x=1+2` | Integer `3` |
| `@doc{}` | `""` |
| Brace text with space, newline, tab, space | `" \n\t "` |
| `@doc{a {b {c}} d}` | `"a {b {c}} d"` |
| `@doc{a \{b\} c}` | `"a \\{b\\} c"` |
| `@doc{a\nb\\c}` | `"a\\nb\\\\c"` |
| Three lines of brace text | `"first\nsecond\nthird"` |
| `@doc{first} @doc{last}` | `"last"` |
| `@ doc { spaced }` | `" spaced "` |

The combined-tag case checks all seven names together.
Each stored-value check also checks that an absent tag returns `null` and `hasTag` returns `false`.

`TagString` permits nested braces, escaped braces, backslashes, and literal newlines.
Escaped braces retain their backslashes in the stored value.
A backslash followed by `n` remains two characters.
An actual newline remains a newline.
An unclosed brace string and an unmatched closing brace produce parse errors.
Source: [Rascal.rsc](../../rascal/src/org/rascalmpl/library/lang/rascal/syntax/Rascal.rsc), lines 568–569.

Function expression tags execute during declaration.
`tags-expression-side-effect` increments a captured counter once during declaration.
Two subsequent function calls do not increment it again.
An undeclared name in a function tag expression reports `UndeclaredVariable` at that expression.
This behavior follows `visitTagExpression` in `NamedFunction.parseTags`.

The same undeclared expression is not evaluated on the tested data, alias, or global declarations.
The global initializer still executes and returns `3`.
The module fixture also imports successfully with `@x=missingModuleTagName` in its header.
`Header.interpret` visits imports. It does not interpret generic header tag expressions.
`Module.interpret` declares types, interprets non-global declarations, then initializes globals.
Sources: [Header.java](../../rascal/src/org/rascalmpl/semantics/dynamic/Header.java), lines 37–46 and 59–62.
See [Module.java](../../rascal/src/org/rascalmpl/semantics/dynamic/Module.java), lines 58–82.
See [Declaration.java](../../rascal/src/org/rascalmpl/semantics/dynamic/Declaration.java), lines 41–109 and 123–151.

`TagsFixture.rsc` deliberately retains `@Flag` and its expression tag as JVM evidence.
An adapter that removes these header tags is a changed test input.
Such an adapter must identify the removed metadata in its own provenance record.

## Names with behavior in the pinned sources

This table records source behavior. It is not a list of implemented project features.
The probes do not execute every behavior in this table.

| Name | Source behavior and citation |
| --- | --- |
| `memo` | Enables memoization. A nonblank brace string produces a configuration warning. Configuration constructors include `expireAfter` and `maximumSize`. [NamedFunction.java](../../rascal/src/org/rascalmpl/interpreter/result/NamedFunction.java), lines 74–91 and 200–230 |
| `resource`, `resolver` | Read brace contents as schemes. These paths access `getContents`, rather than treating every tag form as interchangeable. [NamedFunction.java](../../rascal/src/org/rascalmpl/interpreter/result/NamedFunction.java), lines 47–48, 184–190, and 300–319 |
| `index` | An expression selects argument position 0–9 for indexing. This lookup ignores name case. [NamedFunction.java](../../rascal/src/org/rascalmpl/interpreter/result/NamedFunction.java), lines 234–254 |
| `javaClass` | Selects the Java implementation class for a Java function. [JavaBridge.java](../../rascal/src/org/rascalmpl/interpreter/utils/JavaBridge.java), lines 182–205 |
| `reflect` | Enables reflective access for a Java method. [JavaMethod.java](../../rascal/src/org/rascalmpl/interpreter/result/JavaMethod.java), lines 114–122 |
| `ignore`, `Ignore`, `ignoreInterpreter`, `IgnoreInterpreter` | Skip a test in the interpreter test runner. [TestEvaluator.java](../../rascal/src/org/rascalmpl/interpreter/TestEvaluator.java), lines 105–108 |
| `tries`, `maxDepth`, `maxWidth`, `expected` | Control generated test arguments or the expected exception. [TestEvaluator.java](../../rascal/src/org/rascalmpl/interpreter/TestEvaluator.java), lines 113–122. Constants: [QuickCheck.java](../../rascal/src/org/rascalmpl/test/infrastructure/QuickCheck.java), lines 36–39 |
| Module `deprecated` | Module loading reads the brace message and emits a warning. [Import.java](../../rascal/src/org/rascalmpl/semantics/dynamic/Import.java), lines 361–363 and 414–432 |
| Module `bootstrapParser` | The loader detects the literal substring `@bootstrapParser` in source and selects bootstrap parser behavior. This check is textual. [Import.java](../../rascal/src/org/rascalmpl/semantics/dynamic/Import.java), lines 485, 547–556, and 975–977 |
| Module `generated` | The external import path prefixes generated source with `@generated`. This insertion does not establish a separate generic tag evaluation rule. [Import.java](../../rascal/src/org/rascalmpl/semantics/dynamic/Import.java), lines 139–144 |

The tested `doc`, `license`, `contributor`, `synopsis`, `exercise`, and `Flag` names do not change the tested function results.
Generic function tag storage uses the exact name as the map key.
Do not infer that all behavioral lookups ignore case from the `index` implementation.

Documentation tooling has its own special names.
`ExtractInfo.isTutorTag` lists `doc`, `synopsis`, `syntax`, `types`, `details`, `description`, `examples`, `benefits`, `pitfalls`, and `deprecated`.
`getSynopsis` reads a synopsis section in `doc`, or the separate `synopsis` tag.
It also handles a `deprecated` message.
This tooling extracts text from syntax trees. It does not use function tag expression evaluation.
Source: [ExtractInfo.rsc](../../rascal/src/org/rascalmpl/tutor/lang/rascal/tutor/apidoc/ExtractInfo.rsc), lines 21–42 and 162–230.
`license`, `contributor`, and custom `exercise` are not members of that documentation-tool list.

## Original salix::Node checks

[TagsNode.rsc](../../experiments/reference/tags-modules/TagsNode.rsc) imports `salix::Node` from the original Salix source path.
It does not copy, remove tags from, or rewrite that module.
Its only data extension adds a fixture constructor to the abstract `Hnd` type.
All eight check functions return Boolean values.

| Function | Observed result |
| --- | --- |
| `attrsCheck()` | `true`. Classes `a` and `b` become `"a b"`. The `id` attribute remains. `null` and properties do not become attributes. |
| `singleClassCheck()` | `true`. One class remains `"a"`, with the `id` attribute. |
| `noClassCheck()` | `true`. The `id` attribute remains without an added class. |
| `propsCheck()` | `true`. The property remains. Attributes and `null` do not become properties. |
| `eventsCheck()` | `true`. The handler remains. Event options do not enter the handler map. |
| `htmlCheck()` | `true`. One attributed element and one text child produce `<div id="x">hello</div>`. |
| `textCheck()` | `true`. Text contents `<&raw>` pass through unchanged. |
| `bareCheck()` | `true`. Nested element nodes retain names, children, and attributes. Their other keyword values are removed. The text node retains its contents and id. |

The repeated-class case succeeds despite duplicate `"class"` keys in the initial map comprehension.
The Boolean enumerator condition succeeds when a class attribute exists.
The template then collects class values in list order.
The map addition supplies the merged class value.
This is observed behavior, rather than a rewrite of `attrsOf`.
Source: [Node.rsc](../../salix-core/src/main/rascal/salix/Node.rsc), lines 36–43.

`bareHtml` explicitly supplies `attrs=h.attrs` for each rewritten element.
The expected nested element therefore includes `attrs=()`.
A comparison against a nested constructor with that keyword omitted returned `false` during fixture preparation.
The final assertion preserves the explicit keyword from the reference implementation.
Sources: [Node.rsc](../../salix-core/src/main/rascal/salix/Node.rsc), lines 47–62, and `TagsNode.rsc::bareCheck`.
HTML checks use one attribute. They do not depend on map display order.

## Function identity and collection keys

`tags-tagged-identity` checks two references to one tagged named function.
Direct `==`, direct `!=`, list equality, set equality, and map lookup all return `true` in that check.
The simultaneous `==` and `!=` results retain the existing pinned-reference behavior.

`tags-tagged-distinct` checks differently named functions with different `doc` text and identical bodies.
Direct equality and list equality return `false`.
A value-typed second function is absent from the first function's singleton set.
A map lookup with that second function uses the fallback value.
The test returns `true` for all these assertions.
This case does not isolate tag text from function name or source syntax.

The supplementary probe declares `identity` with `doc` text `A`, then `B`, then `A` again.
The first retrieval is a `RascalFunction`.
Both later retrievals are `OverloadedFunction` values with two primary candidates.
The repeated `A` declaration does not increase that candidate count.
Each later retrieval differs from the first under Java equality, list equality, and map-key lookup.
These observations describe a redeclaration sequence. They do not establish that tag text alone controls function identity.

Sources: [AbstractFunction.java](../../rascal/src/org/rascalmpl/interpreter/result/AbstractFunction.java), lines 594–612.
Rascal direct function equality uses object identity in [RascalFunction.java](../../rascal/src/org/rascalmpl/interpreter/result/RascalFunction.java), lines 483–490.
See overload equality in [OverloadedFunction.java](../../rascal/src/org/rascalmpl/interpreter/result/OverloadedFunction.java), lines 481–520.

## Exact diagnostics

All seven diagnostics match the stored message, exception class, and complete source location on the final run.
Location columns and offsets below use the JVM's zero-based values.

### tags-public-after

```text
ParseError
Parse error
|test:///repl/tags-public-after|(7,1,<1,7>,<1,8>)
```

### tags-modifier-after

```text
ParseError
Parse error
|test:///repl/tags-modifier-after|(5,1,<1,5>,<1,6>)
```

### tags-local-variable

```text
ParseError
Parse error
|test:///repl/tags-local-variable|(21,1,<1,21>,<1,22>)
```

### tags-expression-missing

```text
UndeclaredVariable
Undeclared variable: missingTagValue
Advice: |https://www.rascal-mpl.org/docs/Rascal/Errors/CompileTimeErrors/UndeclaredVariable|
|test:///repl/tags-expression-missing|(3,15,<1,3>,<1,18>)
```

### tags-unclosed

```text
ParseError
Parse error
|test:///repl/tags-unclosed|(26,0,<1,26>,<1,26>)
```

### tags-unmatched-close

```text
ParseError
Parse error
|test:///repl/tags-unmatched-close|(8,1,<1,8>,<1,9>)
```

### tags-module-private

```text
UndeclaredVariable
Undeclared variable: hidden
Advice: |https://www.rascal-mpl.org/docs/Rascal/Errors/CompileTimeErrors/UndeclaredVariable|
|test:///repl/tags-module-private|(0,6,<1,0>,<1,6>)
```

## Changed files, checks, and limits

Changed files:

- `experiments/reference/tags-cases.json`
- `experiments/reference/tags-results.json`
- `experiments/reference/tags-environment.json`
- `experiments/reference/tags-run.py`
- `experiments/reference/tags-inspect.java`
- `experiments/reference/tags-values.json`
- `experiments/reference/tags-modules/TagsFixture.rsc`
- `experiments/reference/tags-modules/TagsNode.rsc`
- `docs/tasks/TAGS_REFERENCE.md`

Executed check: `python3 experiments/reference/tags-run.py`.
All 47 command observations match.
All 16 stored-value checks and the redeclaration check pass.
The runner checks all seven exact diagnostics.
Both reference submodules remain clean.

Runtime interfaces: none.
Reference fixture interfaces: `TagsFixture::fixtureCheck()` and eight public Boolean functions in `TagsNode`.
Each fixture requires its own import before its checks.
The case file records the necessary shared-session command order.

Unresolved limits:

- Behavioral names outside the executed cases have source citations only.
- The identity checks do not isolate tag text as the only changed property.
- General function tags, expression tags, and REPL acceptance in this report describe the JVM, not project support.
- No unsupported-semantics choice is proposed.
- No runtime, parser, shared harness, or reference submodule files changed.

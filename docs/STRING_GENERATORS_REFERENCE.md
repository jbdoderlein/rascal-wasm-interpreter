# String and generator reference

Status: executed on 2026-11-07.

The stable [case snapshot](../experiments/reference/string-generator-cases.json) contains 62 cases.
The stable [result snapshot](../experiments/reference/string-generator-results.json) contains the same 62 names in the same order.
All 62 JVM probe checks and all 62 JShell replay checks pass.
There are 50 successful values and 12 expected errors.
The replay checks 11 exact source spans and one Rascal exception value.
No JVM expectation mismatch remains.

The reference revision is `92135ec11c531a9d92697ba4ea158f16a496d119`.
The observations reuse the existing compiled classes, classpath, and `ReferenceProbe`.
Java is OpenJDK Corretto `11.0.33+10-LTS` on Linux amd64.
Each case starts a fresh evaluator session.

String observations:

| Cases | JVM observation |
| --- | --- |
| `sg-plain-escapes` | Unicode escapes produce `A😀C`. Quotes, apostrophes, backslashes, angle brackets, and control characters retain their string values. |
| `sg-margin-ascii` | After a newline, ASCII spaces and tabs before an unescaped apostrophe form a removable margin. Unmarked indentation and trailing spaces remain. |
| `sg-margin-unicode` | U+00A0 and U+2003 do not form that margin. Both whitespace characters and their following apostrophes remain. |
| `sg-margin-escaped-apostrophe` | An escaped apostrophe remains content. The preceding indentation remains. |
| `sg-interpolation-nested-quotes` | Nested quoted strings and interpolation produce `value=3; inner quoted`. |
| `sg-interpolation-collections` | The decoded strings are `[1,2]`, `{1}`, `(1:2)`, and `<1,"a">`. |
| `sg-interpolation-void` | Void interpolation gives Java `NullPointerException`. This case has category `reference-issue`. |
| `sg-interpolation-bounds-error` | Interpolation propagates language exception `IndexOutOfBounds(3)` through Java `Throw`. |

`StringTemplateConverter` computes indentation from preprocessed raw string chunks.
It removes the chunk delimiters and applies `StringUtils.unescapeBase` first.
It computes indentation before margin removal and final apostrophe/backslash unescaping.
The `Pre` and `Middle` kinds compute their own indentation.
`Pre` pushes it. `Middle` replaces it. `Post` removes it.
The converter retains spaces and tabs after the eligible apostrophe.
It replaces other Unicode code points with spaces.
It does not compute indentation from the accumulated output.
A visible prefix without an eligible apostrophe gives an empty fill.

`IndentingAppend` calls `IString.indent(fill,false)`.
The first line receives no fill.
Each internal newline receives fill before the next line, including an empty line.
A final newline receives no trailing fill.
These are actual decoded outputs, shown with escaped control characters:

| Case | Decoded output |
| --- | --- |
| `sg-indent-no-margin` | `abx\ny\n\nz\nend` |
| `sg-indent-margin` | `a\n  abx\n    y\n    \n    z\nend` |
| `sg-indent-mid` | `1\n  cx\n   y\n!` |
| `sg-indent-nested` | `a\n  b\n   cx\n    y\n!` |
| `sg-indent-tabs-unicode` | `a\n\t😀x\n\t \n\t y\n!` |

The cases store `expectedStringValue` or `expectedStringElements` where applicable.
The results store the decoded strings separately from Rascal display escaping.

The five supplied LanguageExercise templates produce `yes`, `no`, `v1v2`, `xx`, and `x1x0`.
They cover if, if/else, for, while, and do/while.
`sg-template-statements` checks before statements, interpolation, and after statements.
It produces `<"a1ba2b",[10,1,11,20,2,21]>`.
`sg-template-control` checks continue and break. It produces `<"v1v3",[1,3]>`.
Unselected branches do not evaluate undeclared names, division, or their before/after statements.
Template locals do not remain visible after the template.

Generator observations:

| Case | JVM observation |
| --- | --- |
| `sg-reuse-untyped` | Initialized parent `x=2` filters `[1,2,2,3]` to `[2,2]`. An uninitialized parent `y` permits inner bindings `[1,2]`. The stable result is `<[2,2],2,[1,2]>`. |
| `sg-reuse-typed` | Typed `int x <- [1,2]` creates inner bindings and preserves parent `x=9`. |
| `sg-comp-mismatches-wildcards` | Typed names and typed wildcards skip incompatible dynamic values. An untyped wildcard accepts all selected values. |
| `sg-map-duplicate-equal` | Repeated equal map entries succeed. |
| `sg-map-duplicate-different` | `(1:x \| x <- [1,2]) == (1:2)` is true. The last value wins. |
| List and set head/splice cases | Multiple heads and list/set splices execute for each complete generator branch. |
| Dependent generator cases | Later generators can use earlier bindings. Guards select complete branches. |
| `sg-comp-guard-shortcircuit` | A false guard prevents evaluation of the following undeclared guard. |
| `sg-comp-sideeffect-order` | Calls record `[1,3,30,40,400,4,40,400,50]`. |
| `sg-comp-scope-cleanup` | The comprehension binding is unavailable after evaluation. |

An earlier exploratory command checked `y?` after uninitialized parent reuse.
It returned `false`.
The stable case omits unsupported definedness syntax.
It returns only `<r,x,u>`.

`QualifiedNamePattern` distinguishes matcher-owned bindings from existing initialized bindings.
A matcher-owned binding receives later subjects.
An existing initialized name becomes a type-compatible value filter.
An existing uninitialized name permits an inner declaration.
`TypedVariablePattern` writes the current scope through `declareAndStoreInferredInnerScopeVariable`.

Quantifier observations:

| Case | JVM observation |
| --- | --- |
| `sg-quant-empty` | Typed and untyped empty generators give false for both quantifiers. |
| `sg-quant-mismatch` | The complete result is `<false,false,true,true,false>`. All-mismatch input uses static `list[value]`. |
| `sg-quant-static-mismatch` | A statically incompatible typed generator gives `UnexpectedType`. This differs from dynamic mismatch. |
| `sg-quant-all-false-lazy` | A false guard stops all and leaves later guards unevaluated. The result is `<false,[1]>`. |
| `sg-quant-any-shortcircuit` | The first complete successful branch stops any. The result is `<true,[1,2]>`. |
| `sg-quant-all-order` | The two-generator traversal gives `<true,[13,14,23,24]>`. |
| `sg-quant-any-order` | The two-generator traversal gives `<false,[13,14,24]>`. |
| `sg-quant-reuse-parent` | The final typed any binding replaces the parent. The result is `<true,true,true,true,1>`. |
| `sg-quant-all-scope` | All removes its temporary binding. |
| `sg-quant-any-scope` | Successful and unsuccessful any calls leave bindings visible. The final command returns `<1,2>`. |
| `sg-quant-cleanup-after-error` | The caught arithmetic error permits continuation with the parent value. Try/catch is outside the current implementation increment. |

`EnumeratorResult.hasNext()` initially returns true, including for empty input.
`next()` scans mismatches until it finds a match or exhausts the iterator.
`All.interpret` returns false immediately when an available backtracker returns false from `next()`.
Thus `["a",1]` can satisfy the selected typed all expression.
For `[1,"a"]`, a later next call consumes the remaining mismatch and returns false.
Leading or middle mismatches can be scanned before a successful match.
This describes enumerator state. It does not define all pattern backtrackers.

`Any.interpret` creates no scope and performs no environment unwind.
In the two-generator case, the first outer iteration leaves `y=4`.
The next inner matcher sees an initialized name and filters by that value.
It skips `3` and checks `4`, recording `24`.
Typed patterns also write directly into that current scope.
This explains parent replacement and binding leakage.
A walker that always creates clean scopes does not reproduce this behavior.

Capture and reducer observations:

| Case | Complete result |
| --- | --- |
| `sg-comp-captures` | `<[3,3,3],[<2,11>,<2,11>,<2,21>,<2,21>]>` |
| `sg-reducer-captures` | `<[1,2,3],[<2,10>,<2,11>,<2,20>,<2,21>]>` |
| `sg-reducer-it-captures` | `[0,1,3]` |
| `sg-reducer-basic` | `10` |
| `sg-reducer-empty-lazy-result` | `7` without resolving the missing result name |
| `sg-reducer-guard-it-missing` | `UnguardedIt` |
| `sg-reducer-guard-it-outer` | `3` |
| `sg-reducer-initial-it-outer` | `9` |
| `sg-reducer-nested-guard-it` | `[0,0,3,0]` |
| `sg-reducer-type-change` | `<"changed",["text"]>` |
| `sg-reducer-type-change-error` | `UnsupportedOperation` for string-plus-integer addition |
| `sg-reducer-order` | `<5,[0,10,20,2,30,3]>` |
| `sg-reducer-scope-cleanup` | `UnguardedIt` |
| `sg-reducer-mismatch-wildcard` | `<7,2,3>` |

Comprehensions reuse the active generator frame across head evaluations.
Their closures share the final binding for that frame.
Reducers and all refresh the leaf scope after a complete result or successful complete branch.
They do not refresh every intermediate generator frame after each leaf.
The nested capture probes show this limit explicitly.
The outer `x` frame remains shared, so every closure eventually sees `x=2`.
Reducer leaf `y` bindings remain distinct.
A recursive implementation that refreshes every binding on every iteration gives different results.

Reducers evaluate the initial expression before creating the first generator scope.
They store the accumulator only after a complete branch succeeds, immediately before the result expression.
There is no initial accumulator binding for guards.
Missing special `it` gives `UnguardedIt` in this JVM, not `UndeclaredVariable`.

The internal accumulator name is `<it>`.
`Environment.storeVariable` searches the current scope and then parent scopes.
It replaces the nearest existing binding.
It creates a current-scope binding only when no defining environment exists.
An inner reducer can therefore change an outer accumulator binding.
In the second outer result of the nested guard case, the first inner guard reads `3`.
The first inner leaf stores its initial accumulator `0` into that outer binding.
The next inner guard reads `0`.
This explains `[0,0,3,0]` and affects nested results as well as guard values.

Errors retain the Java class and message.
`rawJavaThrow` is a Boolean that identifies the Rascal `Throw` wrapper.
`exceptionValue` and `exceptionKind` identify its language exception.
For static errors, `languageError` is the exact static error class.
The void-interpolation failure has `languageError: null` and no Rascal source location.
Its Java stack identifies `StringTemplateConverter.java:128`.

Offsets and columns count Unicode code points and start at zero.
Lines start at one.
The bounds case contains a non-BMP character before the error.
Offset `7` and length `1` identify the index expression.

| Case | Java error / language error | Offset | Length |
| --- | --- | ---: | ---: |
| sg-interpolation-void | NullPointerException / None | unavailable | unavailable |
| sg-template-scope | UndeclaredVariable / UndeclaredVariable | 62 | 5 |
| sg-template-condition-error | UnexpectedType / UnexpectedType | 6 | 1 |
| sg-comp-scope-cleanup | UndeclaredVariable / UndeclaredVariable | 62 | 9 |
| sg-comp-nonenumerable | NotEnumerable / NotEnumerable | 10 | 1 |
| sg-comp-nonvoid | NonVoidTypeRequired / NonVoidTypeRequired | 35 | 3 |
| sg-quant-static-mismatch | UnexpectedType / UnexpectedType | 14 | 3 |
| sg-quant-all-scope | UndeclaredVariable / UndeclaredVariable | 45 | 1 |
| sg-reducer-guard-it-missing | UnguardedIt / UnguardedIt | 24 | 2 |
| sg-reducer-type-change-error | UnsupportedOperation / UnsupportedOperation | 24 | 1 |
| sg-reducer-scope-cleanup | UnguardedIt / UnguardedIt | 47 | 2 |
| sg-interpolation-bounds-error | Throw / IndexOutOfBounds(3) | 7 | 1 |

Set and map comparisons use Rascal `==`.
No collection comparison depends on unordered display order.
Collection interpolation checks text and uses singleton unordered collections.
Other expectations contain ordered values, Boolean facts, or exact errors.

Source evidence:

- [StringTemplateConverter.java](../rascal/src/org/rascalmpl/interpreter/StringTemplateConverter.java):104, 158, 204, 222, 265, 278, 293.
- [StringUtils.java](../rascal/src/org/rascalmpl/interpreter/utils/StringUtils.java):24, 61.
- [Evaluator.java](../rascal/src/org/rascalmpl/interpreter/Evaluator.java):471.
- [Expression.java](../rascal/src/org/rascalmpl/semantics/dynamic/Expression.java):152, 264, 761, 1385, 2228, 2274.
- [EnumeratorResult.java](../rascal/src/org/rascalmpl/interpreter/matching/EnumeratorResult.java):51.
- [AndResult.java](../rascal/src/org/rascalmpl/interpreter/matching/AndResult.java):53.
- [QualifiedNamePattern.java](../rascal/src/org/rascalmpl/interpreter/matching/QualifiedNamePattern.java):118.
- [TypedVariablePattern.java](../rascal/src/org/rascalmpl/interpreter/matching/TypedVariablePattern.java):101.
- [Environment.java](../rascal/src/org/rascalmpl/interpreter/env/Environment.java):648, 684, 706.
- [Comprehension.java](../rascal/src/org/rascalmpl/semantics/dynamic/Comprehension.java):76.
- [MapComprehensionWriter.java](../rascal/src/org/rascalmpl/semantics/dynamic/MapComprehensionWriter.java):26.
- [ListComprehensionWriter.java](../rascal/src/org/rascalmpl/semantics/dynamic/ListComprehensionWriter.java):27.
- [IteratorFactory.java](../rascal/src/org/rascalmpl/values/iterators/IteratorFactory.java):45, 175.
- [LanguageExercise.rsc](../experiments/language-exercise/modules/lang/rascal/tests/functionality/LanguageExercise.rsc):190.

The probe verifies that Evaluator loads from `rascal/target/classes`.
The command below pins the harness, classpath, evaluator, and quantifier/reducer class bytes.
These pins identify the observed build.
They do not prove that every compiled class equals its source revision.
Original build provenance remains in `experiments/reference/environment.json`.

Case SHA-256: `c83355b0b0e4c9265d9e7e803f82964429de075dfd98cc4ce37105bc777414e8`.
Result SHA-256: `3257bf06dc7c4f16c607eb945000dd9bd37ab0cb33609cad6d0791929f078426`.

Execute this command from the repository root to repeat the checks.
It does not change the snapshots or rebuild the reference.
It writes probe output to an anonymous Linux memory file.

```sh
python3 - <<'PYTHON'
import hashlib
import json
import os
import subprocess
from pathlib import Path

here = Path('experiments/reference')
revision = '92135ec11c531a9d92697ba4ea158f16a496d119'
assert subprocess.check_output(['git','-C','rascal','rev-parse','HEAD'],text=True).strip() == revision
pins = {
    "experiments/reference/ReferenceProbe.java": "5dbc399dd4bcceed707addbceba6c040c7381feaacb17f26092172cb6f93b305",
    "experiments/reference/build/ReferenceProbe.class": "a2e7a30ee31b190f354b19befd6a959b50e9273b5a5b5e9b09b30935bcdf58fd",
    "experiments/reference/build/classpath.txt": "29b717cc6fac95e6b2aa4a86782750676bb522a1aaee8496ac57aa3dff92b801",
    "rascal/target/classes/org/rascalmpl/interpreter/Evaluator.class": "e4af0e94d45a63ffb676ba519dac831a1ccb85197034eda95b49f78253ad0234",
    "rascal/target/classes/org/rascalmpl/semantics/dynamic/Expression$All.class": "9ddc98e51840e6ab22c68e124bb07887e5422d8e1836f6145bf9e81588d2d256",
    "rascal/target/classes/org/rascalmpl/semantics/dynamic/Expression$Any.class": "4aa9016664670eadbc9cf7fc7d21b414ab4e94c39e3eceaf061a502816920948",
    "rascal/target/classes/org/rascalmpl/semantics/dynamic/Expression$Reducer.class": "999283afe1862ef8cd62fe459dcacbe26da06311aa5a29406b5a26598d09765c"
}
for name, expected in pins.items():
    assert hashlib.sha256(Path(name).read_bytes()).hexdigest() == expected, name
case_path = here/'string-generator-cases.json'
result_path = here/'string-generator-results.json'
cases = json.loads(case_path.read_text())
saved = json.loads(result_path.read_text())
assert len(cases) == len(saved) == 62
assert len({c['name'] for c in cases}) == 62
classpath = 'experiments/reference/build:rascal/target/classes:' + (here/'build/classpath.txt').read_text().strip()
fd = os.memfd_create('string-generator-probe',0)
try:
    subprocess.run(['java','-Xmx2g','-cp',classpath,'ReferenceProbe',str(case_path),str(here/'modules'),f'/proc/{os.getpid()}/fd/{fd}','rascal/target/classes','examples'],check=True,timeout=180,capture_output=True,text=True)
    os.lseek(fd,0,0)
    with os.fdopen(os.dup(fd)) as stream:
        observed = json.load(stream)
finally:
    os.close(fd)
fence = chr(96)*3
source = Path('docs/STRING_GENERATORS_REFERENCE.md').read_text().split(fence+'java\n',1)[1].split('\n'+fence,1)[0]
run = subprocess.run(['jshell','--class-path',classpath,'-'],input=source,text=True,capture_output=True,check=True,timeout=180)
replayed = [json.loads(line[3:]) for line in run.stdout.splitlines() if line.startswith('SG\t')]
assert len(replayed) == 62, (run.stdout,run.stderr)
for c, p, r, s in zip(cases,observed,replayed,saved):
    assert c['name'] == p['name'] == r['name'] == s['name']
    assert c['command'] == p['command'] == s['command']
    assert p['passed'] and s['passed'] and s['replayPassed'], (c,p,r,s)
    if 'expectedError' in c:
        assert c['expectedError'] == p['error'] == r['error'] == s['error']
        assert r['javaClass'] == c['expectedJavaClass'] == s['javaClass']
        assert r['rawJavaThrow'] == c['expectedRawJavaThrow'] == s['rawJavaThrow']
        assert r.get('sourceLocation') == c.get('expectedLocation') == s.get('sourceLocation')
        assert r.get('errorLocation') == s.get('errorLocation')
        assert r.get('exceptionValue') == c.get('expectedException') == s.get('exceptionValue')
        assert r.get('exceptionKind') == c.get('expectedExceptionKind') == s.get('exceptionKind')
        assert r['javaMessage'] == s['javaMessage']
        assert r.get('javaStackTop') == s.get('javaStackTop')
    else:
        assert c['expected'] == p['actual'] == r['actual'] == s['actual'], (c,p,r)
        assert r.get('stringValue') == c.get('expectedStringValue') == s.get('stringValue')
        assert r.get('stringElements') == c.get('expectedStringElements') == s.get('stringElements')
    assert s['referenceRevision'] == revision
print('62/62 probe matches; 62/62 replay matches; 50 values, 12 errors, 11 spans, 1 exception value.')

PYTHON
```

The command reads this exact JShell replay source from the report.
JShell calls the existing evaluator factory through reflection.

```java
import java.nio.file.*;
import com.google.gson.*;
import org.rascalmpl.debug.*;
import org.rascalmpl.uri.*;
import io.usethesource.vallang.*;
String[] args = {"experiments/reference/string-generator-cases.json","experiments/reference/modules","experiments/reference/string-generator-results.json","rascal/target/classes","examples"};
var factory = Class.forName("ReferenceProbe").getDeclaredMethod("evaluator",String[].class,NullRascalMonitor.class);
factory.setAccessible(true);
var monitor = new NullRascalMonitor();
var evaluator = (org.rascalmpl.interpreter.Evaluator)factory.invoke(null,args,monitor);
var json = new GsonBuilder().serializeNulls().disableHtmlEscaping().create();
var cases = json.fromJson(Files.readString(Path.of(args[0])),JsonArray.class);
for (var item : cases) { var c=item.getAsJsonObject(); if(c.has("freshSession")&&c.get("freshSession").getAsBoolean()) evaluator=(org.rascalmpl.interpreter.Evaluator)factory.invoke(null,args,monitor); String name=c.get("name").getAsString(); var r=new JsonObject(); r.addProperty("name",name); try { var result=evaluator.eval(monitor,c.get("command").getAsString(),URIUtil.correctLocation("test","","/repl/"+name)); var v=result.getValue(); r.addProperty("actual",v==null?"void":v.toString()); if(v instanceof IString) r.addProperty("stringValue",((IString)v).getValue()); if(v instanceof ITuple) { var ss=new JsonArray(); for(var elem:(ITuple)v) if(elem instanceof IString) ss.add(((IString)elem).getValue()); if(ss.size()>0) r.add("stringElements",ss); } } catch(Exception e) { r.addProperty("error",e.getClass().getSimpleName()); r.addProperty("javaClass",e.getClass().getName()); r.addProperty("javaMessage",e.getMessage()); r.addProperty("rawJavaThrow",e instanceof org.rascalmpl.exceptions.Throw); ISourceLocation loc=e instanceof org.rascalmpl.exceptions.Throw?((org.rascalmpl.exceptions.Throw)e).getLocation():e instanceof org.rascalmpl.interpreter.staticErrors.StaticError?((org.rascalmpl.interpreter.staticErrors.StaticError)e).getLocation():e instanceof org.rascalmpl.parser.gtd.exception.ParseError?((org.rascalmpl.parser.gtd.exception.ParseError)e).getLocation():null; if(loc!=null) { r.addProperty("errorLocation",loc.toString()); var sl=new JsonObject(); sl.addProperty("uri",loc.getURI().toString()); if(loc.hasOffsetLength()) { sl.addProperty("offset",loc.getOffset()); sl.addProperty("length",loc.getLength()); } if(loc.hasLineColumn()) { sl.addProperty("beginLine",loc.getBeginLine()); sl.addProperty("beginColumn",loc.getBeginColumn()); sl.addProperty("endLine",loc.getEndLine()); sl.addProperty("endColumn",loc.getEndColumn()); } r.add("sourceLocation",sl); } if(e instanceof org.rascalmpl.exceptions.Throw) { var ev=((org.rascalmpl.exceptions.Throw)e).getException(); r.addProperty("exceptionValue",ev.toString()); if(ev instanceof IConstructor) r.addProperty("exceptionKind",((IConstructor)ev).getName()); } if(e instanceof NullPointerException) { var trace=new JsonArray(); for(var frame:e.getStackTrace()) { trace.add(frame.toString()); if(trace.size()==5) break; } r.add("javaStackTop",trace); } } System.out.println("SG\t"+json.toJson(r)); }
/exit
```

## Implementation checks and limits

The native and production Wasm checks compare 60 of these 62 cases with the JVM.
The void-interpolation case checks an explicit `NonVoidTypeRequired` diagnostic instead of reproducing the JVM null-pointer failure.
The later [exception increment](EXCEPTIONS.md) also executes the try/catch case and matches the reference result `<true,9>`.
Native checks compare seven exact error spans. Other error cases check the language error kind, source identity, and valid bounds.
Exact span parity for every error remains incomplete.

The full implementation has 226 passing native tests in debug and release builds.
Production Wasm passes 764 checks. The parser Wasm example passes 25 checks.
Chromium passes 208 interaction checks without page errors.
The unchanged user exercise has 35 complete passing cases and 47 unsupported cases in native Rust and production Wasm.
See [the full exercise report](LANGUAGE_EXERCISE.md).

Long string chunks still require quadratic parser work and can use substantial memory.
The parser and string scans check for interruption. Ambiguity inspection checks before and after traversal, but not within that traversal.
Core collection patterns are supported by [the matching increment](MATCHING.md). Exception handling and generators over other value types remain unsupported.

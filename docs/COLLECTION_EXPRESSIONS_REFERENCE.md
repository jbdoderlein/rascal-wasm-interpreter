# Collection and expression JVM reference

Status: executed on 2026-11-07.

These 45 cases record bounded runtime evidence from the pinned JVM evaluator.
All 45 observations match: 33 successful evaluations and 12 expected errors.
A separate replay checks all 33 values, all 12 error classes and spans, and both Rascal exception values.
These checks do not establish Rust or browser support.
Architecture and shared runtime interfaces remain unchanged.

## Files and comparison rules

- [Cases](../experiments/reference/collection-expression-cases.json) contain commands and explicit expectations.
- [Results](../experiments/reference/collection-expression-results.json) contain the probe output and verified error details.

Execute the cases in file order.
Eight cases have `freshSession: true`. Each flag starts a new session group.
The alias declaration and its dependent commands share one session.
The existing probe also creates an initial evaluator before the first replacement.
All cases have category `reference-observation`.
An expected language error counts as a matching reference observation.

Set and map checks compare complete values with Rascal `==` inside each command.
No expected result depends on set or map display order.
The list splice from a set uses a singleton set, so its list order is fixed.
The remaining outputs are ordered values, Boolean facts, `void`, or function signatures.
The unchanged probe compares these outputs as text.
The replay checks the same complete outputs again.

## Observed collections

Case names below omit the `collection-` prefix.
The commands and complete expected values are in the case file.

| Cases | Pinned JVM observation |
| --- | --- |
| `list-subtract` | `[1,2,1]-[1]` gives `[2,1]`. Subtracting `[1,1]` or `[1,1,1]` gives `[2]`. Each right-side occurrence removes at most one occurrence. An absent element changes nothing. |
| `list-intersect` | `[1,2,1,3,2]&[2,1]` gives `[1,2,1,2]`. Reversing the right side gives the same list. Exchanging operands gives `[2,1]`. `[1,1]&[1]` gives `[1,1]`. Intersection preserves left-side order and multiplicity. |
| `set-order` | `<` and `>` test proper subset and superset. `<=` and `>=` permit equality. An incomparable set is not a subset. The empty set is a proper subset of `{1}`. |
| `set-intersect` | `{1,2,3}&{3,2,4}` equals `{2,3}`. |
| `map-add` | `(1:10,2:20)+(2:99,3:30)` equals `(1:10,2:99,3:30)`. The right side replaces overlapping values. |
| `map-subtract` | `(1:10,2:20)-(1:99)` equals `(2:20)`. The different right-side value does not prevent removal. The same-value case also removes key `1`. |
| `map-intersect` | `(1:10,2:20)&(1:99,2:20,3:30)` equals `(2:20)`. `(1:10)&(1:99)` equals `()`. A common key with a different value is excluded. |
| `list-splice`, `set-splice` | List and set literals accept `*list` and `*set`. Set insertion removes duplicates. A heterogeneous splice succeeds when the destination can contain both element types. |
| Four `splice-*-typed-error` cases | Declaring `list[int]` or `set[int]` from a spliced collection containing `"a"` gives `UnexpectedType`. All four source/destination combinations are checked. |

Map subtraction and intersection use different vallang operations.
`MapResult.subtractMap` calls `remove`. `MapResult.intersectMap` calls `common`.
The observations above establish their different treatment of values for the selected integer maps.

## Observed ranges and slices

| Cases | Pinned JVM observation |
| --- | --- |
| `range-step` | `[1,3..8]` gives `[1,3,5,7]`. `[8,5..0]` gives `[8,5,2]`. `[1,4..7]` gives `[1,4]`. The end is excluded. |
| `range-step` side effects | `[mark(1,1),mark(2,3)..mark(3,8)]` records `[1,3,2]`. Evaluation order is start, end, second. |
| `range-zero` | `[1,1..5]`, `[5,5..1]`, and `[2,2..2]` each give `[]`. |
| `range-direction` | A step directed away from the end gives `[]`. Equal start and end give `[]` for either step direction. |
| `range-step-type-error` | A string as the second range value gives `UnexpectedType`. |
| `list-slice-default` | `[..]` copies the list. `[1..]` omits the first element. `[..2]` excludes index `2`. `[1..3]` selects indices `1` and `2`. |
| `list-slice-negative` | On `[0,1,2,3]`, `[-3..-1]` gives `[1,2]`, `[..-1]` gives `[0,1,2]`, and `[-1..]` gives `[3]`. |
| `list-slice-upper`, `list-slice-lower` | First and end bounds are clamped. `[..99]` gives the full list. `[99..]` gives `[]`. `[4..1]` gives `[3,2]`. `[-99..2]` gives `[0,1]`. `[2..-99]` gives `[2,1]`. |
| `list-slice-upper` stride checks | `[0,99..4]` gives `[0]`. `[3,-99..0]` gives `[3]`. The second index defines the stride. A negative second index has the list length added once. It is not clamped like the first and end bounds. |
| `list-slice-reverse` | `[3..0]` gives `[3,2,1]`. `[3,2..]` gives `[3,2,1,0]`. `[0,2..]` and `[,2..3]` each give `[0,2]`. |
| `list-slice-zero` | `[1,1..3]` gives `[]`. A zero stride does not throw. |
| Six `unicode-slice-*` cases | The corresponding string operations use `"a😀bé"`. Bounds count Unicode code points. `[1..3]` gives `"😀b"`. `[3,2..]` gives `"éb😀a"`. `[0,2..]` gives `"ab"`. Oversized bounds clamp. Zero stride gives `""`. |
| Two `slice-bound-type-error` cases | String-valued slice indices give `UnexpectedType` on lists and strings. The stored span identifies the evaluator's current AST, which can be the final bound. |

The slice syntax is `[first,second..end]`, with selected components omitted.
A reverse slice with an omitted end can include index zero.
An explicit end of zero excludes index zero.
These observations do not establish all empty-input or integer-overflow cases.

## Observed aliases, operators, and control flow

| Cases | Pinned JVM observation |
| --- | --- |
| `alias-declare`, `alias-typed` | `alias Numbers = list[int];` gives `void`. `Numbers numbers = [1,2,1];` succeeds. |
| `alias-wrong` | `Numbers wrong = ["a"];` gives `UnexpectedType`. |
| `alias-redeclare` | Redeclaring `Numbers` as `set[int]` gives `RedeclaredType`. |
| `alias-cycle` | Direct `alias Loop = list[Loop];` gives `UndeclaredType` at the unresolved `Loop`. This does not establish mutual alias-cycle behavior in modules. |
| `implies-lazy` | `false ==> side()` skips the right side. `true ==> side()` evaluates it. The combined result is `<true,false,1>`. |
| `equivalent-sides` | `<==>` evaluates both operands, including when the left side is false. The selected calls execute from left to right and record `[1,2,3,4]`. |
| `mod-sign` | `<7 mod 3,-7 mod 3,7 mod -3,-7 mod -3>` gives `<1,2,1,-4>` in this pinned JVM run. |
| `void-lambda-display` | `update = () { captured += 1; };` displays `void ();`. Creating the closure does not execute its body. |
| `void-lambda-capture` | A void closure updates a captured integer twice. The enclosing function returns `3`. |
| `statement-block-return` | A `return` inside a block initializer exits the enclosing function and gives `7`. It does not become a local initializer value. |
| `statement-if-return` | An assignment RHS can be an `if` statement. Returns through its two branches give `8` and `9`. A branch without return gives the assigned value `3`. |
| `assert-false`, `assert-message` | Failed assertions throw `AssertionFailed()` and `AssertionFailed("selected message")`. |
| `assert-lazy-message` | A successful assertion does not call its message function. It also does not resolve an undeclared message name. The call count remains `0`. |

Negative-divisor `mod` is reference-only evidence, outside the current runtime target.
The main evaluator task selected `UnsupportedOperation` for negative divisors.
Do not require the native evaluator to reproduce `-4` or the complete `mod-sign` tuple.
Vallang integer representations can implement negative-divisor `mod` differently.
The observed small-integer result does not define a representation-independent rule.
Positive-divisor cases, including `-7 mod 3 == 2`, remain comparison targets.
This suite does not execute zero-divisor `mod`. The runtime task retains `ArithmeticException` for that case.

The final `if` case uses assignment, not a typed declaration initializer.
An exploratory `int x = if (...) {...} else {...};` command gave `ParseError` at `if`.
That command is not one of the final 45 cases.
Initial `mod-sign` expectations were corrected after execution.
All final expectations were then checked again.

## Exact errors and locations

The source URI is `test:///repl/collection-<case>`.
All final commands occupy one line.
Offsets and columns start at zero. Lines start at one.
The Unicode slice error has scalar offset `16`, after a non-BMP character.
This observation distinguishes code-point positions from UTF-16 and UTF-8 positions.
The JSON preserves both the original location string and its parsed scalar fields.

| Case | Java class | Language error or exception value | Offset | Length | End column |
| --- | --- | --- | ---: | ---: | ---: |
| `list-splice-list-typed-error` | `UnexpectedType` | `UnexpectedType` | 10 | 15 | 25 |
| `list-splice-set-typed-error` | `UnexpectedType` | `UnexpectedType` | 10 | 15 | 25 |
| `set-splice-list-typed-error` | `UnexpectedType` | `UnexpectedType` | 9 | 15 | 24 |
| `set-splice-set-typed-error` | `UnexpectedType` | `UnexpectedType` | 9 | 15 | 24 |
| `list-slice-bound-type-error` | `UnexpectedType` | `UnexpectedType` | 17 | 1 | 18 |
| `unicode-slice-bound-type-error` | `UnexpectedType` | `UnexpectedType` | 16 | 1 | 17 |
| `alias-wrong` | `UnexpectedType` | `UnexpectedType` | 8 | 13 | 21 |
| `alias-redeclare` | `RedeclaredType` | `RedeclaredType` | 0 | 25 | 25 |
| `alias-cycle` | `UndeclaredType` | `UndeclaredType` | 18 | 4 | 22 |
| `assert-false` | `Throw` | `AssertionFailed()` | 0 | 13 | 13 |
| `assert-message` | `Throw` | `AssertionFailed("selected message")` | 15 | 18 | 33 |
| `range-step-type-error` | `UnexpectedType` | `UnexpectedType` | 3 | 5 | 8 |

`Throw` is a Java wrapper, not a language error name.
The two assertion results include `exceptionKind`, `exceptionValue`, and `languageError`.
Other error results use the exact static error class as `languageError`.
The unchanged probe's `passed` field checks only the output text or Java error class.
The reproduction command also verifies exact exception values and source spans.
Every result has `replayPassed: true` after this additional check.

## Provenance and executed checks

- Reference revision: `92135ec11c531a9d92697ba4ea158f16a496d119`.
- Both reference submodule worktrees were clean at observation time.
- Java: OpenJDK Corretto `11.0.33+10-LTS`, 64-bit Server VM, Linux amd64.
- Evaluator: existing `rascal/target/classes`.
- Harness: existing `experiments/reference/build/ReferenceProbe.class`.
- Classpath: existing `experiments/reference/build/classpath.txt`.
- Search paths: existing reference modules and project examples.
- Executed checks: original probe, complete replay, JSON assertions, preserved-file SHA-256 checks, and submodule status checks.
- No Maven build, Java class compilation, reference edit, prior baseline edit, or user fixture edit was required.

| Reused input | SHA-256 |
| --- | --- |
| `ReferenceProbe.java` | `5dbc399dd4bcceed707addbceba6c040c7381feaacb17f26092172cb6f93b305` |
| `build/ReferenceProbe.class` | `a2e7a30ee31b190f354b19befd6a959b50e9273b5a5b5e9b09b30935bcdf58fd` |
| `build/classpath.txt` | `29b717cc6fac95e6b2aa4a86782750676bb522a1aaee8496ac57aa3dff92b801` |
| `run.py` | `3815498e3caa44f01f43e0894a1398e7b183521b10cb3474d7a387d0a1388d4b` |

The probe checks that `Evaluator` loads from the supplied pinned build directory.
This check does not prove that each compiled class matches its source file.
The existing build provenance remains in `experiments/reference/environment.json`.

## Exact reproduction command

Execute from `/home/jbdod/CWI/rascal-wasm-interpreter` with the existing compiled build.
Do not execute `run.py` for this case set.
The command below writes only `collection-expression-results.json`.
It executes all 45 commands through the probe, then replays all 45 for verification.
JShell calls the existing probe's evaluator factory through reflection.
Neither pass changes the harness or reference source.

```sh
python3 - <<'PYTHON'
import hashlib
import json
import re
import subprocess
from pathlib import Path

here = Path('experiments/reference')
case_path = here / 'collection-expression-cases.json'
result_path = here / 'collection-expression-results.json'
revision = subprocess.check_output(['git', '-C', 'rascal', 'rev-parse', 'HEAD'], text=True).strip()
assert revision == '92135ec11c531a9d92697ba4ea158f16a496d119', revision
hashes = {
    'ReferenceProbe.java': '5dbc399dd4bcceed707addbceba6c040c7381feaacb17f26092172cb6f93b305',
    'build/ReferenceProbe.class': 'a2e7a30ee31b190f354b19befd6a959b50e9273b5a5b5e9b09b30935bcdf58fd',
    'build/classpath.txt': '29b717cc6fac95e6b2aa4a86782750676bb522a1aaee8496ac57aa3dff92b801',
    'run.py': '3815498e3caa44f01f43e0894a1398e7b183521b10cb3474d7a387d0a1388d4b',
}
for relative, expected in hashes.items():
    assert hashlib.sha256((here / relative).read_bytes()).hexdigest() == expected, relative
classpath = 'experiments/reference/build:rascal/target/classes:' + (here / 'build/classpath.txt').read_text().strip()
args = ['java', '-Xmx2g', '-cp', classpath, 'ReferenceProbe', str(case_path), str(here / 'modules'), str(result_path), 'rascal/target/classes', 'examples']
subprocess.run(args, check=True, timeout=180)

source = r"""
import java.nio.file.*;
import com.google.gson.*;
import org.rascalmpl.debug.*;
import org.rascalmpl.uri.*;
String[] args = {"experiments/reference/collection-expression-cases.json", "experiments/reference/modules", "experiments/reference/collection-expression-results.json", "rascal/target/classes", "examples"};
var factory = Class.forName("ReferenceProbe").getDeclaredMethod("evaluator", String[].class, NullRascalMonitor.class);
factory.setAccessible(true);
var monitor = new NullRascalMonitor();
var evaluator = (org.rascalmpl.interpreter.Evaluator) factory.invoke(null, args, monitor);
var cases = new Gson().fromJson(Files.readString(Path.of(args[0])), JsonArray.class);
for (var item : cases) { var c = item.getAsJsonObject(); if (c.has("freshSession") && c.get("freshSession").getAsBoolean()) evaluator = (org.rascalmpl.interpreter.Evaluator) factory.invoke(null, args, monitor); String name = c.get("name").getAsString(); try { var value = evaluator.eval(monitor, c.get("command").getAsString(), URIUtil.correctLocation("test", "", "/repl/" + name)); System.out.println("VALUE\t" + name + "\t" + (value.getValue() == null ? "void" : value.getValue().toString())); } catch (Exception e) { String loc = e instanceof org.rascalmpl.exceptions.Throw ? ((org.rascalmpl.exceptions.Throw)e).getLocation().toString() : e instanceof org.rascalmpl.interpreter.staticErrors.StaticError ? ((org.rascalmpl.interpreter.staticErrors.StaticError)e).getLocation().toString() : e instanceof org.rascalmpl.parser.gtd.exception.ParseError ? ((org.rascalmpl.parser.gtd.exception.ParseError)e).getLocation().toString() : ""; String value = e instanceof org.rascalmpl.exceptions.Throw ? ((org.rascalmpl.exceptions.Throw)e).getException().toString() : ""; System.out.println("ERROR\t" + name + "\t" + e.getClass().getSimpleName() + "\t" + loc + "\t" + value); } }
/exit
"""
run = subprocess.run(['jshell', '--class-path', classpath, '-'], input=source, text=True, capture_output=True, check=True, timeout=180)
errors = {}
values = {}
for line in run.stdout.splitlines():
    if line.startswith('ERROR\t'):
        _, name, error, location, value = line.split('\t')
        assert name not in errors, name
        errors[name] = (error, location, value)
    elif line.startswith('VALUE\t'):
        _, name, value = line.split('\t', 2)
        assert name not in values, name
        values[name] = value
cases = json.loads(case_path.read_text())
results = json.loads(result_path.read_text())
assert len(cases) == len(results) == 45
assert len(errors) == 12 and len(values) == 33, (run.stdout, run.stderr)
assert len({c['name'] for c in cases}) == 45
assert sum(c.get('freshSession', False) for c in cases) == 8
for case, result in zip(cases, results):
    assert case['name'] == result['name'] and result['passed'], result
    if 'expectedError' in case:
        error, location, value = errors.pop(case['name'])
        assert error == result['error'] == case['expectedError'], (case, error)
        match = re.fullmatch(r'\|([^|]+)\|\((\d+),(\d+),<(\d+),(\d+)>,<(\d+),(\d+)>\)', location)
        assert match, location
        uri, offset, length, bl, bc, el, ec = match.groups()
        scalar = dict(uri=uri, offset=int(offset), length=int(length), beginLine=int(bl), beginColumn=int(bc), endLine=int(el), endColumn=int(ec))
        assert scalar == case['expectedLocation'], (case, scalar)
        assert value == case.get('expectedException', ''), (case, value)
        if 'errorLocation' in result:
            assert result['errorLocation'] == location, (case, result)
        result['errorLocation'] = location
        result['sourceLocation'] = scalar
        if value:
            kind = value.split('(', 1)[0]
            assert kind == case['expectedExceptionKind'], (case, kind)
            result['exceptionValue'] = value
            result['exceptionKind'] = kind
            result['languageError'] = kind
        else:
            assert error != 'Throw', result
            result['languageError'] = error
    else:
        assert values.pop(case['name']) == result['actual'] == case['expected'], (case, result)
    if 'targetScope' in case:
        result['targetScope'] = case['targetScope']
    result['replayPassed'] = True
assert not errors and not values
result_path.write_text(json.dumps(results, indent=2, ensure_ascii=False) + '\n')
print('45/45 observations match; 33/33 replay values, 12/12 error classes and spans, 2/2 exception values match.')
PYTHON
```

## Reference sources and limits

- [ListResult.java](../rascal/src/org/rascalmpl/interpreter/result/ListResult.java):161–198 contains subtraction and intersection.
- [SetResult.java](../rascal/src/org/rascalmpl/interpreter/result/SetResult.java):82–119 contains set order dispatch and subset checks.
- [MapResult.java](../rascal/src/org/rascalmpl/interpreter/result/MapResult.java):195–218 contains map join, removal, and common bindings.
- [Expression.java](../rascal/src/org/rascalmpl/semantics/dynamic/Expression.java):1510–1555 and 2410–2460 contains list and set splice evaluation.
- [IntegerResult.java](../rascal/src/org/rascalmpl/interpreter/result/IntegerResult.java):182–189 delegates `mod` to vallang and translates arithmetic errors.
- [IntegerResult.java](../rascal/src/org/rascalmpl/interpreter/result/IntegerResult.java):264–310 contains stepped range construction.
- [Expression.java](../rascal/src/org/rascalmpl/semantics/dynamic/Expression.java):2513–2602 evaluates range and slice components.
- [ElementResult.java](../rascal/src/org/rascalmpl/interpreter/result/ElementResult.java):216–276 normalizes slice bounds.
- [ListOrRelationResult.java](../rascal/src/org/rascalmpl/interpreter/result/ListOrRelationResult.java):47–70 and [StringResult.java](../rascal/src/org/rascalmpl/interpreter/result/StringResult.java):197–224 construct slices.
- [TypeDeclarationEvaluator.java](../rascal/src/org/rascalmpl/interpreter/TypeDeclarationEvaluator.java):238–255 declares aliases and reports redeclarations.
- [Expression.java](../rascal/src/org/rascalmpl/semantics/dynamic/Expression.java):827–850 and 1253–1277 implements equivalence and implication through Boolean evaluators.
- [Expression.java](../rascal/src/org/rascalmpl/semantics/dynamic/Expression.java):1966–1992 and 2950–2995 evaluates block expressions and void closures.
- [Statement.java](../rascal/src/org/rascalmpl/semantics/dynamic/Statement.java):132–194 contains assertions and lazy messages.
- [Throw.java](../rascal/src/org/rascalmpl/exceptions/Throw.java) exposes the Rascal exception and source location.
- [Rascal.rsc](../rascal/src/org/rascalmpl/library/lang/rascal/syntax/Rascal.rsc):193–200 and 614–640 distinguishes block expressions, void closures, and statement assignment RHS syntax.

Only these three new files are writable for this task.
The final preserved-file check confirms identical SHA-256 values for all 46 pre-existing reference-harness and user-fixture files.
No prior baseline or user fixture changed.
No real, rational, comprehension, or grammar cases were added.
No production parser, evaluator, or shared interface changed.
Negative-divisor `mod` remains outside the target scope.
The coordinating contributor must review the evidence before integration.

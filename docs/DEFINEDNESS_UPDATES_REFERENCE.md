# Definedness and updates: JVM reference

Executed: 2026-11-07.

The suite contains 50 commands. It records pinned JVM behavior.
It does not establish Rust or browser support. It changes no architecture decision.

[Cases](../experiments/reference/definedness-update-cases.json) contain commands and precise expectations.
[Results](../experiments/reference/definedness-update-results.json) retain raw messages, Java classes, exception values, and available locations.
Each case starts a fresh evaluator. Local closures supply setup.
No executable Rascal case contains a try/catch statement.
Map and set checks use Rascal `==`. They do not compare display order.

The suite has 28 values, 19 language errors, and three reference issues.
The unchanged compiled ReferenceProbe matched all 49 eligible commands.
JShell replay matched all 50 commands, all 22 error classes, all 11 Rascal exception values, and all 19 structured locations.
The remaining command raises an AssertionError that ReferenceProbe cannot catch.
Its `observerOnly: true` field excludes it from the harness run.
The replay catches Java Throwable outside the executable Rascal source.

## Definedness and fallback

| Cases, without the `du-` prefix | JVM observation |
| --- | --- |
| `key-definedness` | Missing map keys and invalid list indices return false for postfix `?`. Binary `?` selects the fallback. |
| `name-definedness` | Uninitialized and undeclared names return false. Binary fallback returns 8 and 9. Direct uninitialized access raises UninitializedVariable. |
| `generic-division` | `(1 / 0)?` returns false. `(1 / 0) ? 7` returns 7. |
| `postfix-static-error`, `binary-static-error` | UnsupportedOperation and UnexpectedType propagate. |
| `nested-map-definedness`, `nested-list-defaulting` | Failure in a receiver propagates NoSuchKey(9) or IndexOutOfBounds(1). |
| `lazy-fallback-types` | A present value skips an undeclared fallback and a fallback with side effects. An absent integer map entry can select a string fallback. |
| `fallback-propagates` | Division by zero in the selected fallback propagates ArithmeticException. |
| `binary-repeats-lhs` | The generic function call executes twice. A map receiver function also executes twice. Both selected values are 2. |

These differences follow the expression shape.
[AbstractAST.java:225](../rascal/src/org/rascalmpl/ast/AbstractAST.java#L225) evaluates a generic expression and catches only Rascal Throw.
[Expression.java:2169](../rascal/src/org/rascalmpl/semantics/dynamic/Expression.java#L2169) checks name initialization without reading its value.
[Expression.java:2619](../rascal/src/org/rascalmpl/semantics/dynamic/Expression.java#L2619) evaluates a subscript receiver before it checks the key.
That receiver evaluation occurs outside the generic catch.
[Expression.java:1191](../rascal/src/org/rascalmpl/semantics/dynamic/Expression.java#L1191) checks definedness, then evaluates the selected left expression again.
Only this second evaluation catches Throw or UndeclaredField.
The suite does not separately force an error during that second evaluation.

Interrupt handling was investigated from source only.
[InterruptException.java:19](../rascal/src/org/rascalmpl/interpreter/control_exceptions/InterruptException.java#L19) and
[Throw.java:37](../rascal/src/org/rascalmpl/exceptions/Throw.java#L37) declare different ControlException subclasses.
The definedness catches do not catch InterruptException.
[Statement.java:331](../rascal/src/org/rascalmpl/semantics/dynamic/Statement.java#L331) throws InterruptException at a loop checkpoint.
An implementation must preserve this distinction. This task did not execute an interrupt test.

## Assignment and target defaults

| Case or group | JVM observation |
| --- | --- |
| `ifset-rhs-order` | A present `?=` entry evaluates RHS before the index. The log is [1,2]. The entry retains 4. |
| `ifset-present-rhs-error` | A present target does not suppress RHS division by zero. |
| `ifset-present-rhs-type` | Present integer variable and map entry ignore a string RHS after evaluation. |
| `ifset-initializes` | `?=` initializes an uninitialized variable and an undeclared name. |
| `compound-uninitialized`, `compound-undeclared` | Ordinary `+=` raises UninitializedVariable for both names. |
| `nested-ifset-alias` | A missing leaf map key is inserted through an existing map/list/map path. The previous value remains unchanged. |
| `target-default-order` | RHS executes first. Present targets skip the default. Missing leaf keys evaluate the default after the definedness check. |
| `target-default-other-ops` | Target defaults support subtraction, multiplication, division, and set intersection in the selected cases. |
| `target-default-uninitialized` | `int x; x ? 0 += 1;` raises UninitializedVariable. |
| `target-default-undeclared` | `absent ? 0 += 1;` raises UndeclaredVariable. |
| `target-default-index`, `ifset-index` | An invalid list target raises IndexOutOfBounds(2). Neither operation extends the list. |
| `ifset-slice` | `[0,1,2]` with `[0..2] ?= [8]` becomes [8,8,2]. |
| `declarations-escaped-do-while` | Multiple declarations, escaped `\\if`, and do/while execute together. The result is <7,2,3>. |

For `target-default-order`, the first log is [7,1,1,7,2,8,2].
RHS logs 7. The index logs its key. The default logs 8.
The nested present target logs [7,2,1,1,2,1].
Its definedness check evaluates the inner index before the receiver's outer index.
Assignment and reconstruction then evaluate indices again.

[Statement.java:222](../rascal/src/org/rascalmpl/semantics/dynamic/Statement.java#L222) evaluates RHS before assignment.
[Assignable.java:412](../rascal/src/org/rascalmpl/semantics/dynamic/Assignable.java#L412) controls the target default.
[Assignable.java:648](../rascal/src/org/rascalmpl/semantics/dynamic/Assignable.java#L648) evaluates the index before the receiver during that check.
[Assignable.java:1029](../rascal/src/org/rascalmpl/semantics/dynamic/Assignable.java#L1029) returns an existing variable result even when its value is null.
The inherited generic definedness check therefore reports that uninitialized assignable as defined.
[AssignableEvaluator.java:113](../rascal/src/org/rascalmpl/interpreter/AssignableEvaluator.java#L113) selects the update operator and checks its result.

## Slice replacement

The JSON records every exact result. The selected slice excludes its end index.
Short replacements repeat. Long replacements insert excess elements before the untouched suffix.
Stepped replacement preserves the intervening elements.
Negative bounds and omitted bounds follow the recorded forward or reverse direction.
Zero increment behaves as increment one in the selected case.

Important cases:

- `slice-shorter`: [0,1,2,3,4], target [1..4], RHS [8,9] becomes [0,8,9,8,4].
- `slice-longer`: the same list, target [1..3], RHS [8,9,10] becomes [0,8,9,10,3,4].
- `slice-equal-bounds`: list target [1..1] inserts [9,8] after element 1. String target [1..1] inserts "XY" before character 1.
- `slice-empty-receivers`: empty list replacement yields [9,8]. Empty string replacement yields "XY".
- `slice-compound`: [0,1,2,3] with [1..3] and RHS [9] becomes [0,9,9,3] for both `+=` and `-=`.
- `slice-empty-list-replacement`, `slice-empty-ascii-replacement`, and `slice-empty-unicode-replacement` all raise Throw containing IndexOutOfBounds(0).
- `slice-unicode` checks forward, reverse, and stepped assignments with non-BMP characters. All three results match.
- `unicode-index-assignment` raises UnsupportedSubscript. Unicode slice assignment is supported, but this indexed assignment is not.
- `slice-immutable-aliases` confirms that nested slice replacement preserves the previous list value.

[Assignable.java:717](../rascal/src/org/rascalmpl/semantics/dynamic/Assignable.java#L717) captures the original RHS before it computes the compound result.
It computes that result with the entire receiver. It passes the original RHS to replacement.
The compound result can affect validation, but it does not supply the replacement values.
The corresponding string path starts at line 736. The stepped path starts at line 789.

Selected upstream evidence:
[IsDefined.rsc](../rascal/src/org/rascalmpl/library/lang/rascal/tests/basic/IsDefined.rsc), tests isDefinedList1–9 and isDefinedMap1–9.
[Assignment.rsc](../rascal/src/org/rascalmpl/library/lang/rascal/tests/functionality/Assignment.rsc), tests testInteger5 and testMap9–12.
[Lists.rsc:257](../rascal/src/org/rascalmpl/library/lang/rascal/tests/basic/Lists.rsc#L257) and
[Strings1.rsc:136](../rascal/src/org/rascalmpl/library/lang/rascal/tests/basic/Strings1.rsc#L136) specify repeating slice replacement.
The Lists compound-slice tests at lines 279–292 carry ignoreInterpreter annotations.
Their elementwise expected results do not describe this JVM execution.
The IsDefined name tests carry ignoreCompiler annotations. These observations apply to the pinned interpreter.

## Reference issues and locations

Three cases have category `reference-issue`.
Their `passed` fields mean that the raw observed failure matched the expectation.

| Case | Raw Java class | Location limitation |
| --- | --- | --- |
| `ifset-missing-list-receiver` | java.lang.ArrayIndexOutOfBoundsException | No structured diagnostic span |
| `target-default-missing-list-receiver` | java.lang.ArrayIndexOutOfBoundsException | No structured diagnostic span |
| `target-default-slice` | org.rascalmpl.interpreter.asserts.NotYetImplemented | Assertion message contains slice offset 34, length 7. No structured diagnostic span |

Missing map receivers instead raise Rascal NoSuchKey(1).
The results retain `observerCurrentAST` for the three issues.
That field is observation context. It is not an error location.
Their `expectedLocation` fields are null and their `locationStatus` fields are unresolved.
These cases do not specify a substitute language error.

All other 19 error cases have exact source locations.
Offsets and columns start at zero. Lines start at one.
For these commands, positions count Unicode scalars.
The non-BMP indexed assignment locates `x[1]` at offset 20, length 4.
The non-BMP empty replacement locates the end bound `2` at offset 25.
These checks distinguish scalar positions from UTF-16 positions.
Locations can identify a recently evaluated bound rather than the entire assignment.

The results preserve `error: "Throw"` and `rawJavaThrow: true` for all 11 Rascal throws.
Their separate `exceptionValue` fields contain the language exception.
Cases also expose `expectedLanguageError` and `sourceLocation` explicitly.
Results expose `languageError`, `exceptionKind`, and `sourceLocation`.
A reference issue has no language error name. Its language error field is null.
No raw host exception was converted to a Rascal exception.
The non-BMP empty replacement matched the ASCII exception class. It is not a separate reference issue.

## Build and scope

Reference revision: `92135ec11c531a9d92697ba4ea158f16a496d119`.
The reference worktree was clean.
Runtime: Corretto OpenJDK 11.0.33+10-LTS, Linux amd64.
Evaluator origin: existing `rascal/target/classes`.
Dependencies: existing `experiments/reference/build/classpath.txt`.
Search paths: existing reference modules and project examples.
No Maven build, Java compilation, harness edit, or submodule edit was necessary.

| Reused input | SHA-256 |
| --- | --- |
| ReferenceProbe.java | 5dbc399dd4bcceed707addbceba6c040c7381feaacb17f26092172cb6f93b305 |
| build/ReferenceProbe.class | a2e7a30ee31b190f354b19befd6a959b50e9273b5a5b5e9b09b30935bcdf58fd |
| build/classpath.txt | 29b717cc6fac95e6b2aa4a86782750676bb522a1aaee8496ac57aa3dff92b801 |
| vallang-1.1.1.jar | 0788ac4f9f521c87ff8ba0a3d05ca28cf667ea1a0347c95d424081533e4b517b |

The source-origin guard in ReferenceProbe passed.
It verifies the class directory, not correspondence between every source file and compiled class.
Only the two new JSON files and this report changed in this task.
There are no shared interface changes.
The coordinating contributor must review the three reference issues before integration.

## Repeat the checks

Execute from the repository root on Linux with the existing build.
This command uses memory files. It does not replace any fixture or result.
Do not run the old baseline runner for this suite.

```sh
python3 - <<'PYTHON'
import json, os, re, subprocess
from pathlib import Path

root = Path('experiments/reference')
cases = json.loads((root / 'definedness-update-cases.json').read_text())
cp = str(root / 'build') + ':rascal/target/classes:' + (root / 'build/classpath.txt').read_text().strip()
fds = []
def memory_file(data):
    fd = os.memfd_create('definedness-reference')
    fds.append(fd)
    os.write(fd, json.dumps(data).encode())
    return fd, f'/proc/{os.getpid()}/fd/{fd}'
eligible = [c for c in cases if not c.get('observerOnly')]
_, input_path = memory_file(eligible)
output_fd, output_path = memory_file([])
args = [input_path, str(root / 'modules'), output_path, 'rascal/target/classes', 'examples']
subprocess.run(['java', '-Xmx2g', '-cp', cp, 'ReferenceProbe', *args], check=True, timeout=120)
os.lseek(output_fd, 0, 0)
harness = json.loads(os.read(output_fd, 1000000))
assert len(harness) == 49 and all(r['passed'] for r in harness)
_, all_path = memory_file(cases)
args[0] = all_path
source = r'''
import java.nio.file.*;
import com.google.gson.*;
import org.rascalmpl.debug.*;
import org.rascalmpl.uri.*;
String[] args = ARGS;
var factory = Class.forName("ReferenceProbe").getDeclaredMethod("evaluator", String[].class, NullRascalMonitor.class);
factory.setAccessible(true);
var monitor = new NullRascalMonitor();
var gson = new GsonBuilder().disableHtmlEscaping().create();
var cases = gson.fromJson(Files.readString(Path.of(args[0])), JsonArray.class);
for (var item : cases) { var c=item.getAsJsonObject(); var ev=(org.rascalmpl.interpreter.Evaluator)factory.invoke(null,args,monitor); var o=new JsonObject(); o.addProperty("name",c.get("name").getAsString()); try { var v=ev.eval(monitor,c.get("command").getAsString(),URIUtil.correctLocation("test","","/repl/"+c.get("name").getAsString())); o.addProperty("actual",v.getValue()==null?"void":v.getValue().toString()); } catch(Throwable e) { o.addProperty("error",e.getClass().getSimpleName()); o.addProperty("javaClass",e.getClass().getName()); if(e instanceof org.rascalmpl.exceptions.Throw) { var t=(org.rascalmpl.exceptions.Throw)e; o.addProperty("exceptionValue",t.getException().toString()); o.addProperty("errorLocation",t.getLocation().toString()); } else if(e instanceof org.rascalmpl.interpreter.staticErrors.StaticError) o.addProperty("errorLocation",((org.rascalmpl.interpreter.staticErrors.StaticError)e).getLocation().toString()); } System.out.println("OBS\t"+gson.toJson(o)); }
/exit
'''.replace('ARGS', 'new String[] {' + ','.join(json.dumps(a) for a in args) + '}')
run = subprocess.run(['jshell', '--class-path', cp, '-'], input=source, text=True, capture_output=True, check=True, timeout=120)
replay = [json.loads(line[4:]) for line in run.stdout.splitlines() if line.startswith('OBS\t')]
assert len(replay) == len(cases) == 50, (run.stdout, run.stderr)
for c, r in zip(cases, replay):
    assert c['name'] == r['name']
    assert c.get('expectedError') == r.get('error'), r
    if 'error' not in r:
        assert c['expected'] == r['actual'], r
        continue
    assert c['expectedJavaClass'] == r['javaClass'], r
    assert c.get('expectedException') == r.get('exceptionValue'), r
    kind = r.get('exceptionValue', '').split('(')[0] if r['error'] == 'Throw' else r['error'] if c['category'] != 'reference-issue' else None
    assert c['expectedLanguageError'] == kind, r
    assert c['sourceLocation'] == c['expectedLocation']
    p = c['expectedLocation']
    if p is None:
        assert 'errorLocation' not in r, r
    else:
        loc = f"|{p['uri']}|({p['offset']},{p['length']},<{p['beginLine']},{p['beginColumn']}>,<{p['endLine']},{p['endColumn']}>)"
        assert loc == r['errorLocation'], r
        assert c['command'][p['offset']:p['offset']+p['length']] == c['expectedSpanText']
print('49/49 harness checks; 50/50 replay checks; 22 classes; 11 exception values; 19 spans.')
PYTHON
```

## Implementation checks

Native Rust and production Wasm match 47 cases, including all 19 recorded language-error spans.
The two nested-list receiver failures produce structured `IndexOutOfBounds` diagnostics instead of the JVM's internal array error.
The unsupported slice-target default produces `UnsupportedOperation` instead of the JVM assertion.
These three cases have separate checks. They do not count as JVM semantic matches.

The complete native suite passes 226 tests in debug and release builds.
Production Wasm passes 764 checks. Chromium passes 208 interaction checks with no page errors.
The native tests also check fallback after the second evaluation fails and context preservation after interruption.
The user exercise now has 35 complete passes and 47 unsupported cases.
See [the complete coverage report](LANGUAGE_EXERCISE.md).

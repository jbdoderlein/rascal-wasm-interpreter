# Basic language JVM reference

Status: executed on 2026-11-06.

These 40 cases establish JVM reference behavior for the requested language expansion.
They do not establish current Rust or browser support.
They do not select an architecture or change an approved decision.

## Files and session rules

- [Cases](../experiments/reference/basic-language-cases.json) contain commands, expected values, and expected errors.
- [Results](../experiments/reference/basic-language-results.json) contain observed values, exact error names, and source spans.

Execute cases in file order.
Each `freshSession: true` starts a new evaluator session.
There are seven session groups.
Commands without that flag use the preceding session.
The probe also creates one initial evaluator that the first case replaces.

All 40 observations match: 33 successful evaluations and seven expected errors.
All seven error names and scalar spans match the additional replay.
All three runtime exception values match that replay.
There are no unresolved reference failures in these final cases.
Every case has category `reference-observation`.
An expected error is a successful reference observation, not an unsupported Rust result.

## Expected behavior for the requested expansion

The case names below omit the `basic-` prefix.
These results describe the pinned JVM evaluator only.
Use them as comparison targets when the Rust evaluator supports the corresponding feature.

| Case or group | Observed behavior |
| --- | --- |
| `anonymous-assignment`, `anonymous-call` | Exact command `b = int(int x){return x+1;};` displays `int (int);`. Exact call `b(4);` returns `5`. |
| `closure-factory`, `closure-bind`, `closure-first`, `closure-second` | The factory returns a closure that retains local `captured`. Calls return `11`, then `12`. The factory displays `int () makeCounter(int);`. The closure displays `int ();`. |
| `inferred-assign`, `inferred-wrong-type` | Undeclared-name assignment `inferred = 4;` creates a binding. Later `inferred = "wrong";` succeeds and returns `"wrong"`. |
| `typed-wrong-reassignment` | A local declared as `int` rejects assignment of a string with `UnexpectedType`. |
| `if-list-condition` | `if ([1,2]) { 1; }` rejects the list condition with `UnexpectedType`. There is no implicit list truth value. |
| `if-false-no-else` | Top-level `if (false) { 1; }` returns `void`. |
| `control-declare`, `control-call` | A named function supports block `return`, `if`, `while`, `continue`, and `break`. `control(8)` returns `8`. `control(0)` returns `-1`. The selected branch of the top-level `if` returns `<8,-1>`. |
| `list-concat` | Empty and nonempty literals yield `[]` and `[1,2]`. `[1,2] + [3]` yields `[1,2,3]`. |
| `list-negative-index` | `[1,2][-1]` yields `2`. |
| `list-out-of-bounds` | `[1,2][2]` throws `IndexOutOfBounds(2)`. |
| `list-nested-declare`, `list-nested-assignment-result` | After `nested = [[1,2],[3]]`, `nested[0][1] = 9;` returns the updated outer list `[[1,9],[3]]`. |
| `list-immutable-update` | Indexed assignment changes the target binding. A previous binding retains `[1,2]`, while the target becomes `[9,2]`. Rascal equality checks both facts. |
| `list-size-before-import`, `list-import`, `list-size`, `list-length-name` | `size([1,2])` is undeclared in this fresh session. After `import List;`, it returns `2`. `length([1,2])` remains undeclared. |
| `set-empty`, `set-unordered-equality`, `set-membership` | `{}` is empty. `{1,2} == {2,1}` is `true`. Membership yields `<true,false>` for `1` and `3`. |
| `map-declare`, `map-insert`, `map-lookup` | Exact `map[int,int] xa=();` yields `()`. Exact `xa[1]=2;` returns the updated map `(1:2)`. Lookup yields `2`. |
| `map-missing-key` | `xa[3]` throws `NoSuchKey(3)`. |
| `map-duplicate-key` | `(1:2,1:3)` throws `MultipleKey(1,2,3)`. It does not select either value. |
| `tuple-literal` | `<1,"a">` displays as that tuple and matches `tuple[int,str]`. The combined fact expression yields `<<1,"a">,true>`. |
| `range-ascending`, `range-descending`, `range-empty` | `[1..3]` is `[1,2]`. `[3..1]` is `[3,2]`. `[2..2]` is `[]`. Each range excludes its end value. |
| `for-global`, `for-update`, `for-result` | `for(int x <- [1,2,3]) { total += x; }` returns `[]`. The global binding changes from `0` to `6`. |
| `adt-declare`, `adt-facts` | Exact `data Nat=zero()|succ(Nat prev);` returns `void`. Constructor displays are `zero()` and `succ(zero())`. The latter matches `Nat`. Equal constructor values compare equal. `zero()` differs from `succ(zero())`. |

`List.rsc:546` declares `java int size(list[&T] lst);`.
An implementation must check the collection type when it selects a `size` overload.
This experiment establishes the list overload only.
It does not establish set, map, tuple, or string size behavior.
It does not require a full library implementation.

No assertion depends on unordered collection display order.
The only nonempty map display assertion contains one entry.
Set equality and list preservation checks execute Rascal equality and return Boolean facts.
The tuple and ADT probes return small values and type-match facts.
The type-match facts do not inspect the evaluator's complete internal type representation.

## Exact errors and scalar locations

The source URI is `test:///repl/basic-<case>`.
Every command is one line and contains ASCII characters only.
Offsets and columns start at zero. Lines start at one.
For these inputs, scalar positions, UTF-16 positions, and byte positions coincide.
The location results do not establish behavior for non-ASCII input.

| Case | Java error class | Rascal exception value | Offset | Length | Begin line,column | End line,column |
| --- | --- | --- | ---: | ---: | --- | --- |
| `if-list-condition` | `UnexpectedType` | Not a runtime exception | 4 | 5 | 1,4 | 1,9 |
| `list-out-of-bounds` | `Throw` | `IndexOutOfBounds(2)` | 6 | 1 | 1,6 | 1,7 |
| `list-size-before-import` | `UndeclaredVariable` | Not a runtime exception | 0 | 4 | 1,0 | 1,4 |
| `list-length-name` | `UndeclaredVariable` | Not a runtime exception | 0 | 6 | 1,0 | 1,6 |
| `map-missing-key` | `Throw` | `NoSuchKey(3)` | 3 | 1 | 1,3 | 1,4 |
| `map-duplicate-key` | `Throw` | `MultipleKey(1,2,3)` | 5 | 1 | 1,5 | 1,6 |
| `typed-wrong-reassignment` | `UnexpectedType` | Not a runtime exception | 33 | 7 | 1,33 | 1,40 |

The Java class `Throw` contains the Rascal exception value.
Do not use `Throw` alone as the language error name.
The probe's original `passed` field checks successful displays or Java error classes.
The command below additionally checks exception values and scalar locations.
The JSON results retain the original message and the additional location fields.

## Provenance

- Reference revision: `92135ec11c531a9d92697ba4ea158f16a496d119`.
- The reference worktree was clean at observation time.
- Runtime: OpenJDK Corretto `11.0.33+10-LTS`, 64-bit Server VM, Linux amd64.
- Evaluator source: existing `rascal/target/classes`.
- Harness: existing compiled `experiments/reference/build/ReferenceProbe.class`.
- Dependencies: existing `experiments/reference/build/classpath.txt`.
- Search paths: existing reference modules and project examples, as supplied by `run.py`.
- No Maven build, Java compilation, or reference submodule edit was necessary.

SHA-256 values:

| Input | SHA-256 |
| --- | --- |
| `ReferenceProbe.java` | `5dbc399dd4bcceed707addbceba6c040c7381feaacb17f26092172cb6f93b305` |
| `run.py` | `3815498e3caa44f01f43e0894a1398e7b183521b10cb3474d7a387d0a1388d4b` |
| `build/ReferenceProbe.class` | `a2e7a30ee31b190f354b19befd6a959b50e9273b5a5b5e9b09b30935bcdf58fd` |
| `build/classpath.txt` | `29b717cc6fac95e6b2aa4a86782750676bb522a1aaee8496ac57aa3dff92b801` |

`ReferenceProbe` checks that `Evaluator` loads from the supplied source-build directory.
This check does not prove that every compiled class matches every source file.
The hashes identify the reused harness and dependency path list.
The existing build provenance remains in `experiments/reference/environment.json`.

## Exact reproduction command

Execute from `/home/jbdod/CWI/rascal-wasm-interpreter` with the existing compiled build.
Do not execute `run.py` for this separate case set.
That script targets the old baseline files.
The command below writes only `basic-language-results.json`.
It runs all 40 commands twice, once through the harness and once for error details.
The second run reuses the harness evaluator factory through reflection.
Neither run changes the harness.

```sh
python3 - <<'PYTHON'
import json
import re
import subprocess
from pathlib import Path

here = Path('experiments/reference')
case_path = here / 'basic-language-cases.json'
result_path = here / 'basic-language-results.json'
classpath = 'experiments/reference/build:rascal/target/classes:' + (here / 'build/classpath.txt').read_text().strip()
args = ['java', '-Xmx2g', '-cp', classpath, 'ReferenceProbe', str(case_path), str(here / 'modules'), str(result_path), 'rascal/target/classes', 'examples']
subprocess.run(args, check=True, timeout=180)

# Reuse the probe's evaluator factory. Capture locations that its JSON omits.
source = r"""
import java.nio.file.*;
import com.google.gson.*;
import org.rascalmpl.debug.*;
import org.rascalmpl.uri.*;
String[] args = {"experiments/reference/basic-language-cases.json", "experiments/reference/modules", "experiments/reference/basic-language-results.json", "rascal/target/classes", "examples"};
var factory = Class.forName("ReferenceProbe").getDeclaredMethod("evaluator", String[].class, NullRascalMonitor.class);
factory.setAccessible(true);
var monitor = new NullRascalMonitor();
var evaluator = (org.rascalmpl.interpreter.Evaluator) factory.invoke(null, args, monitor);
var cases = new Gson().fromJson(Files.readString(Path.of(args[0])), JsonArray.class);
for (var item : cases) { var c = item.getAsJsonObject(); if (c.has("freshSession") && c.get("freshSession").getAsBoolean()) evaluator = (org.rascalmpl.interpreter.Evaluator) factory.invoke(null, args, monitor); String name = c.get("name").getAsString(); try { evaluator.eval(monitor, c.get("command").getAsString(), URIUtil.correctLocation("test", "", "/repl/" + name)); } catch (Exception e) { String loc = e instanceof org.rascalmpl.exceptions.Throw ? ((org.rascalmpl.exceptions.Throw)e).getLocation().toString() : e instanceof org.rascalmpl.interpreter.staticErrors.StaticError ? ((org.rascalmpl.interpreter.staticErrors.StaticError)e).getLocation().toString() : ""; String value = e instanceof org.rascalmpl.exceptions.Throw ? ((org.rascalmpl.exceptions.Throw)e).getException().toString() : ""; System.out.println("ERROR\t" + name + "\t" + e.getClass().getSimpleName() + "\t" + loc + "\t" + value); } }
/exit
"""
run = subprocess.run(['jshell', '--class-path', classpath, '-'], input=source, text=True, capture_output=True, check=True, timeout=180)
errors = {}
for line in run.stdout.splitlines():
    if line.startswith('ERROR\t'):
        _, name, error, location, value = line.split('\t')
        errors[name] = (error, location, value)
cases = json.loads(case_path.read_text())
results = json.loads(result_path.read_text())
assert len(cases) == len(results) == 40
assert len(errors) == 7, (run.stdout, run.stderr)
for case, result in zip(cases, results):
    assert case['name'] == result['name'] and result['passed'], result
    if 'expectedError' in case:
        error, location, value = errors.pop(case['name'])
        assert error == case['expectedError'], (case, error)
        match = re.fullmatch(r'\|([^|]+)\|\((\d+),(\d+),<(\d+),(\d+)>,<(\d+),(\d+)>\)', location)
        assert match, location
        uri, offset, length, bl, bc, el, ec = match.groups()
        scalar = dict(uri=uri, offset=int(offset), length=int(length), beginLine=int(bl), beginColumn=int(bc), endLine=int(el), endColumn=int(ec))
        assert scalar == case['expectedLocation'], (case, scalar)
        assert value == case.get('expectedException', ''), (case, value)
        result['errorLocation'] = location
        result['sourceLocation'] = scalar
        if value:
            result['exceptionValue'] = value
assert not errors
result_path.write_text(json.dumps(results, indent=2) + '\n')
print('40/40 observations match; 7/7 error names and spans match; 3/3 runtime values match.')
PYTHON
```

## Reference source checks and limits

- [Functions.rsc](../rascal/src/org/rascalmpl/library/lang/rascal/tests/basic/Functions.rsc), lines 315–338, checks returned closures and writable enclosing bindings.
- [AssignableEvaluator.java](../rascal/src/org/rascalmpl/interpreter/AssignableEvaluator.java), from line 130, marks undeclared-name assignment as inferred.
- [ListResult.java](../rascal/src/org/rascalmpl/interpreter/result/ListResult.java), lines 129–150, handles negative indices and range errors.
- [MapResult.java](../rascal/src/org/rascalmpl/interpreter/result/MapResult.java), lines 66–80, reports missing keys.
- [Expression.java](../rascal/src/org/rascalmpl/semantics/dynamic/Expression.java), lines 1648–1663, rejects repeated map keys with `MultipleKey`.
- [List.rsc](../rascal/src/org/rascalmpl/library/List.rsc), lines 530–546, documents and declares list `size`.
- [Throw.java](../rascal/src/org/rascalmpl/exceptions/Throw.java) exposes the exception value and source location used by the replay.

The final suite contains exactly 40 commands.
The unsupported `var` keyword probe was removed to retain the requested bound.
The remaining inferred-assignment cases establish the requested binding behavior directly.
Initial exploratory expectations changed after JVM execution.
The final expectations and results contain the corrected, repeated observations.

Writable files were limited to the two new JSON files and this report.
No evaluator, grammar, shared interface, old baseline, or reference submodule changed.
The coordinating contributor must review these reference results before integration.

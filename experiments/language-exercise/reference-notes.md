# LanguageExercise JVM reference

Date: 2026-11-07.
Status: extraction and reproduction passed.

The unchanged module imported successfully. Each of its 82 original test functions returned `true`.
The probe called each test separately. It continued after each result.
The recorded totals are 82 passed, zero failed, zero errors, and zero blocked tests.

## Reproduction

Execute this command from the repository root:

```sh
python3 experiments/language-exercise/extract-reference.py
```

The launcher uses the existing `experiments/reference/build/classpath.txt` and `rascal/target/classes`.
It does not execute Maven or change reference revisions.
It compiles only `ExerciseProbe.java` into the ignored `build/` directory.
Compilation has a 60-second subprocess timeout. Extraction and reference execution each have a 180-second subprocess timeout.

The launcher writes these generated records:

- `build/environment.json`: tool versions, reference status, input hashes, class hashes, exact commands, and timeouts.
- `build/compile.log`: Java compiler output.
- `build/extract.log`: extraction and consistency results.
- `build/reference.log`: test results and any reference exception traces.
- `build/main-consistency.json`: each test declaration line and its matching assertion line in `main`.

## Provenance

| Input | Recorded value |
| --- | --- |
| Source | `modules/lang/rascal/tests/functionality/LanguageExercise.rsc` |
| Source lines | 652 |
| Source SHA-256 | `9f6aa500b0bba6486d884a04a3e9126de28d273455fb1529e27740a78a709afc` |
| Module | `lang::rascal::tests::functionality::LanguageExercise` |
| Rascal revision | `92135ec11c531a9d92697ba4ea158f16a496d119` |
| Reference worktree changes | None |
| JVM | Amazon Corretto OpenJDK `11.0.33+10-LTS`, runtime `Corretto-11.0.33.0.10` |
| Java compiler | `javac 11.0.33`, target release 11 |
| Classpath file SHA-256 | `29b717cc6fac95e6b2aa4a86782750676bb522a1aaee8496ac57aa3dff92b801` |
| Compiled `Evaluator.class` SHA-256 | `e4af0e94d45a63ffb676ba519dac831a1ccb85197034eda95b49f78253ad0234` |
| Compiled `RascalParser.class` SHA-256 | `c24d64caf36da09747016925053a6bcd74b7530514f74cd29d66f018bdbc09b6` |

The launcher checks the JVM version and Rascal revision against the existing reference baseline.
The Java probe checks that both `Evaluator` and `RascalParser` load from the compiled source directory.
The launcher checks the fixture hash before extraction and after execution.

## Extraction and interface

The probe calls the generated upstream `RascalParser` with `Parser.START_MODULE`.
This first operation parses source only. It does not import or execute the module.
The probe uses `TreeAdapter` labels and source locations to extract declarations.
It reads grammar declarations from header imports and other declarations from the module body.
It then orders all declarations by source offset.
These upstream paths define the extraction procedure:

- `rascal/src/org/rascalmpl/semantics/dynamic/Import.java`: raw module parsing before grammar and fragment processing.
- `rascal/src/org/rascalmpl/interpreter/utils/Modules.java`: header and body tree access.
- `rascal/src/org/rascalmpl/library/lang/rascal/syntax/Rascal.rsc`: declaration, signature, modifier, and syntax-definition fields.

Each declaration span must equal the corresponding parse-tree yield.
Offsets and lengths use Unicode scalar positions. The Java probe converts these positions before slicing its UTF-16 string.
The Python launcher checks every saved source slice and its one-based line number independently.
No regular expression or brace counter determines a declaration boundary.

The inventory contains 136 declarations:

| Kind | Count |
| --- | ---: |
| Grammar | 27 |
| Function | 100 |
| Data | 5 |
| Alias | 2 |
| Variable | 2 |

The function count includes 82 tests and `main`.
Grammar names use their declared nonterminal names, including parameterized grammar declarations.
The inventory preserves duplicate declarations for `Marker`, `factorial`, `classify`, `positive`, and `rejectOne`.

Each test source starts with `test `. Its command equals `source[5:]` exactly.
Every other command equals its source exactly.
The probe does not change nested strings, templates, grammar rules, or concrete fragments.
The JSON contracts remain unchanged. No interface change was necessary.

## Executed checks

The initial Java compilation reported two probe API errors.
The probe used a private label lookup and a parser overload without the required ambiguity-depth argument.
The corrected probe compiled and completed extraction. These were harness errors, not fixture errors.

The final reproduction command completed successfully.
It repeated Java compilation, raw parsing, span extraction, module import, and all 82 test calls.
It also checked hashes, declaration order, declaration IDs, exact commands, and the complete test-name list.

The raw parse-tree check found `main` at source line 568.
Its assertions at lines 569–650 call all 82 tests once, in declaration order, with matching diagnostic names.
The first test declaration starts at line 153. The last starts at line 564.
The check also confirmed the final `return 0;` statement.
The probe did not execute `main`. It executed the tests through separate qualified calls.

Final snapshot hashes:

- `inventory.json`: `11a8298f2f4dfdd257f2fc573cca93afab3c8a1e8c011f14824b6e234b831f1a`.
- `reference-results.json`: `7d9bef800ab63df7c5011fd96dd8ff0af83ea70e8af9edf4b328852f11c67f0c`.

## Limits and unresolved issues

No fixture or reference error occurred in the executed checks.
All JVM test calls use one imported evaluator session, in source order.
This result does not establish isolation between test sessions or native/Wasm behavior.

Reference exceptions retain their class, message, and available source location.
A false Boolean result receives `failed`. A reference exception receives `error`.
A failed module import leaves all test entries present with `blocked` status.
Extraction precedes module import, so an import failure cannot prevent inventory creation.
The current successful run did not exercise the import-failure or timeout paths.
Unsupported native features remain outside this reference report.

## Changed files

- `ExerciseProbe.java`
- `extract-reference.py`
- `inventory.json`
- `reference-results.json`
- `reference-notes.md`

Generated files are confined to `experiments/language-exercise/build/`.
The fixture, Rust runtime, old baselines, reference submodules, and other project documents were not changed.

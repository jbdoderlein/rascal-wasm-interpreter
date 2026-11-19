# LanguageExercise coverage

This report uses the user-supplied LanguageExercise source. The source is preserved under `experiments/language-exercise/modules/`.

## Scope

Each row is one complete original test. A case passes only when the complete test returns `true`.
A case can combine supported and unsupported operations. Its result does not establish support for every feature in that family.
The Rust runner uses a fresh session per case. It removes only the leading `test ` modifier and loads explicit helper declarations from the same source.
This adaptation does not test module loading, annotations, or the Rascal test runner.

Source SHA-256: `9f6aa500b0bba6486d884a04a3e9126de28d273455fb1529e27740a78a709afc`.

## Executed results

| Native case status | Count |
| --- | ---: |
| passed | 63 |
| unsupported | 19 |

Pinned JVM module import: **passed**.

| JVM case status | Count |
| --- | ---: |
| passed | 82 |

`passed` means the native test returned `true`. `unsupported` means the current implementation rejected a required construct or dependency.
`failure` records a false result or an unexpected diagnostic. `resource_limit` records the evaluation budget or call-depth limit.
Reference errors remain separate. A native pass is a reference match only when the JVM case also passes.
The production Wasm run checks the same cases, values, diagnostics, source locations, and stopping phases against the native result.
Cases stopped during test declaration: 19. Cases stopped during helper setup: 0. Runtime behavior is not tested past the stopping point.

## Complete case inventory

| Case | Source line | Native | JVM | First stopping point |
| --- | ---: | --- | --- | --- |
| `integerLiterals` | [L153](../experiments/language-exercise/modules/lang/rascal/tests/functionality/LanguageExercise.rsc#L153) | passed | passed | call |
| `realLiterals` | [L154](../experiments/language-exercise/modules/lang/rascal/tests/functionality/LanguageExercise.rsc#L154) | passed | passed | call |
| `rationalLiterals` | [L156](../experiments/language-exercise/modules/lang/rascal/tests/functionality/LanguageExercise.rsc#L156) | unsupported | passed | test_declaration: UnsupportedSyntax ([L156](../experiments/language-exercise/modules/lang/rascal/tests/functionality/LanguageExercise.rsc#L156)) |
| `arithmetic` | [L157](../experiments/language-exercise/modules/lang/rascal/tests/functionality/LanguageExercise.rsc#L157) | unsupported | passed | test_declaration: UnsupportedSyntax ([L158](../experiments/language-exercise/modules/lang/rascal/tests/functionality/LanguageExercise.rsc#L158)) |
| `comparisons` | [L160](../experiments/language-exercise/modules/lang/rascal/tests/functionality/LanguageExercise.rsc#L160) | passed | passed | call |
| `booleanOperators` | [L162](../experiments/language-exercise/modules/lang/rascal/tests/functionality/LanguageExercise.rsc#L162) | passed | passed | call |
| `shortCircuit` | [L165](../experiments/language-exercise/modules/lang/rascal/tests/functionality/LanguageExercise.rsc#L165) | passed | passed | call |
| `datesAndTimes` | [L167](../experiments/language-exercise/modules/lang/rascal/tests/functionality/LanguageExercise.rsc#L167) | unsupported | passed | test_declaration: UnsupportedSyntax ([L168](../experiments/language-exercise/modules/lang/rascal/tests/functionality/LanguageExercise.rsc#L168)) |
| `locations` | [L174](../experiments/language-exercise/modules/lang/rascal/tests/functionality/LanguageExercise.rsc#L174) | passed | passed | call |
| `stringEscapes` | [L185](../experiments/language-exercise/modules/lang/rascal/tests/functionality/LanguageExercise.rsc#L185) | passed | passed | call |
| `stringMargin` | [L187](../experiments/language-exercise/modules/lang/rascal/tests/functionality/LanguageExercise.rsc#L187) | passed | passed | call |
| `interpolation` | [L189](../experiments/language-exercise/modules/lang/rascal/tests/functionality/LanguageExercise.rsc#L189) | passed | passed | call |
| `templateIf` | [L190](../experiments/language-exercise/modules/lang/rascal/tests/functionality/LanguageExercise.rsc#L190) | passed | passed | call |
| `templateIfElse` | [L191](../experiments/language-exercise/modules/lang/rascal/tests/functionality/LanguageExercise.rsc#L191) | passed | passed | call |
| `templateFor` | [L192](../experiments/language-exercise/modules/lang/rascal/tests/functionality/LanguageExercise.rsc#L192) | passed | passed | call |
| `templateWhile` | [L193](../experiments/language-exercise/modules/lang/rascal/tests/functionality/LanguageExercise.rsc#L193) | passed | passed | call |
| `templateDoWhile` | [L197](../experiments/language-exercise/modules/lang/rascal/tests/functionality/LanguageExercise.rsc#L197) | passed | passed | call |
| `listOperations` | [L203](../experiments/language-exercise/modules/lang/rascal/tests/functionality/LanguageExercise.rsc#L203) | passed | passed | call |
| `rangesAndSlices` | [L207](../experiments/language-exercise/modules/lang/rascal/tests/functionality/LanguageExercise.rsc#L207) | passed | passed | call |
| `setOperations` | [L215](../experiments/language-exercise/modules/lang/rascal/tests/functionality/LanguageExercise.rsc#L215) | passed | passed | call |
| `mapOperations` | [L220](../experiments/language-exercise/modules/lang/rascal/tests/functionality/LanguageExercise.rsc#L220) | passed | passed | call |
| `tupleOperations` | [L227](../experiments/language-exercise/modules/lang/rascal/tests/functionality/LanguageExercise.rsc#L227) | passed | passed | call |
| `relationOperations` | [L233](../experiments/language-exercise/modules/lang/rascal/tests/functionality/LanguageExercise.rsc#L233) | unsupported | passed | test_declaration: UnsupportedSyntax ([L236](../experiments/language-exercise/modules/lang/rascal/tests/functionality/LanguageExercise.rsc#L236)) |
| `listRelationOperations` | [L241](../experiments/language-exercise/modules/lang/rascal/tests/functionality/LanguageExercise.rsc#L241) | passed | passed | call |
| `nodesAndConstructors` | [L246](../experiments/language-exercise/modules/lang/rascal/tests/functionality/LanguageExercise.rsc#L246) | passed | passed | call |
| `definedness` | [L256](../experiments/language-exercise/modules/lang/rascal/tests/functionality/LanguageExercise.rsc#L256) | passed | passed | call |
| `comprehensions` | [L263](../experiments/language-exercise/modules/lang/rascal/tests/functionality/LanguageExercise.rsc#L263) | passed | passed | call |
| `quantifiers` | [L268](../experiments/language-exercise/modules/lang/rascal/tests/functionality/LanguageExercise.rsc#L268) | passed | passed | call |
| `reducers` | [L271](../experiments/language-exercise/modules/lang/rascal/tests/functionality/LanguageExercise.rsc#L271) | passed | passed | call |
| `nestedGenerators` | [L273](../experiments/language-exercise/modules/lang/rascal/tests/functionality/LanguageExercise.rsc#L273) | passed | passed | call |
| `scalarPatterns` | [L277](../experiments/language-exercise/modules/lang/rascal/tests/functionality/LanguageExercise.rsc#L277) | passed | passed | call |
| `repeatedPatternVariables` | [L279](../experiments/language-exercise/modules/lang/rascal/tests/functionality/LanguageExercise.rsc#L279) | passed | passed | call |
| `listPatterns` | [L280](../experiments/language-exercise/modules/lang/rascal/tests/functionality/LanguageExercise.rsc#L280) | passed | passed | call |
| `suffixPattern` | [L282](../experiments/language-exercise/modules/lang/rascal/tests/functionality/LanguageExercise.rsc#L282) | passed | passed | call |
| `setPatterns` | [L283](../experiments/language-exercise/modules/lang/rascal/tests/functionality/LanguageExercise.rsc#L283) | passed | passed | call |
| `typedMapPattern` | [L285](../experiments/language-exercise/modules/lang/rascal/tests/functionality/LanguageExercise.rsc#L285) | passed | passed | call |
| `constructorPatterns` | [L286](../experiments/language-exercise/modules/lang/rascal/tests/functionality/LanguageExercise.rsc#L286) | passed | passed | call |
| `becomesPatterns` | [L289](../experiments/language-exercise/modules/lang/rascal/tests/functionality/LanguageExercise.rsc#L289) | passed | passed | call |
| `antiPatterns` | [L291](../experiments/language-exercise/modules/lang/rascal/tests/functionality/LanguageExercise.rsc#L291) | unsupported | passed | test_declaration: UnsupportedSyntax ([L291](../experiments/language-exercise/modules/lang/rascal/tests/functionality/LanguageExercise.rsc#L291)) |
| `descendantPatterns` | [L292](../experiments/language-exercise/modules/lang/rascal/tests/functionality/LanguageExercise.rsc#L292) | unsupported | passed | test_declaration: IncompleteInput ([L292](../experiments/language-exercise/modules/lang/rascal/tests/functionality/LanguageExercise.rsc#L292)) |
| `regularExpressionPatterns` | [L293](../experiments/language-exercise/modules/lang/rascal/tests/functionality/LanguageExercise.rsc#L293) | passed | passed | call |
| `regularExpressionEnumeration` | [L295](../experiments/language-exercise/modules/lang/rascal/tests/functionality/LanguageExercise.rsc#L295) | passed | passed | call |
| `listPatternBacktracking` | [L296](../experiments/language-exercise/modules/lang/rascal/tests/functionality/LanguageExercise.rsc#L296) | passed | passed | call |
| `functionDispatch` | [L300](../experiments/language-exercise/modules/lang/rascal/tests/functionality/LanguageExercise.rsc#L300) | passed | passed | call |
| `functionArguments` | [L303](../experiments/language-exercise/modules/lang/rascal/tests/functionality/LanguageExercise.rsc#L303) | passed | passed | call |
| `higherOrderFunctions` | [L305](../experiments/language-exercise/modules/lang/rascal/tests/functionality/LanguageExercise.rsc#L305) | unsupported | passed | test_declaration: UnsupportedSyntax ([L306](../experiments/language-exercise/modules/lang/rascal/tests/functionality/LanguageExercise.rsc#L306)) |
| `genericFunctions` | [L307](../experiments/language-exercise/modules/lang/rascal/tests/functionality/LanguageExercise.rsc#L307) | unsupported | passed | test_declaration: UnsupportedSyntax ([L308](../experiments/language-exercise/modules/lang/rascal/tests/functionality/LanguageExercise.rsc#L308)) |
| `closuresAndScope` | [L309](../experiments/language-exercise/modules/lang/rascal/tests/functionality/LanguageExercise.rsc#L309) | passed | passed | call |
| `globalAssignment` | [L318](../experiments/language-exercise/modules/lang/rascal/tests/functionality/LanguageExercise.rsc#L318) | passed | passed | call |
| `blockExpressions` | [L325](../experiments/language-exercise/modules/lang/rascal/tests/functionality/LanguageExercise.rsc#L325) | passed | passed | call |
| `arithmeticAssignment` | [L334](../experiments/language-exercise/modules/lang/rascal/tests/functionality/LanguageExercise.rsc#L334) | passed | passed | call |
| `collectionAssignment` | [L342](../experiments/language-exercise/modules/lang/rascal/tests/functionality/LanguageExercise.rsc#L342) | passed | passed | call |
| `sliceAssignment` | [L355](../experiments/language-exercise/modules/lang/rascal/tests/functionality/LanguageExercise.rsc#L355) | passed | passed | call |
| `destructuringAssignment` | [L361](../experiments/language-exercise/modules/lang/rascal/tests/functionality/LanguageExercise.rsc#L361) | passed | passed | call |
| `assertionsAndConditions` | [L373](../experiments/language-exercise/modules/lang/rascal/tests/functionality/LanguageExercise.rsc#L373) | passed | passed | call |
| `loopsAndLabels` | [L381](../experiments/language-exercise/modules/lang/rascal/tests/functionality/LanguageExercise.rsc#L381) | passed | passed | call |
| `failAndBacktracking` | [L400](../experiments/language-exercise/modules/lang/rascal/tests/functionality/LanguageExercise.rsc#L400) | passed | passed | call |
| `accumulatingStatements` | [L413](../experiments/language-exercise/modules/lang/rascal/tests/functionality/LanguageExercise.rsc#L413) | passed | passed | call |
| `solveFixedPoint` | [L420](../experiments/language-exercise/modules/lang/rascal/tests/functionality/LanguageExercise.rsc#L420) | unsupported | passed | test_declaration: UnsupportedSyntax ([L423](../experiments/language-exercise/modules/lang/rascal/tests/functionality/LanguageExercise.rsc#L423)) |
| `switchCases` | [L428](../experiments/language-exercise/modules/lang/rascal/tests/functionality/LanguageExercise.rsc#L428) | passed | passed | call |
| `exceptionsAndFinally` | [L441](../experiments/language-exercise/modules/lang/rascal/tests/functionality/LanguageExercise.rsc#L441) | passed | passed | call |
| `runtimeErrors` | [L453](../experiments/language-exercise/modules/lang/rascal/tests/functionality/LanguageExercise.rsc#L453) | passed | passed | call |
| `visitDefault` | [L462](../experiments/language-exercise/modules/lang/rascal/tests/functionality/LanguageExercise.rsc#L462) | passed | passed | call |
| `visitTopDown` | [L463](../experiments/language-exercise/modules/lang/rascal/tests/functionality/LanguageExercise.rsc#L463) | passed | passed | call |
| `visitBottomUp` | [L466](../experiments/language-exercise/modules/lang/rascal/tests/functionality/LanguageExercise.rsc#L466) | passed | passed | call |
| `visitTopDownBreak` | [L469](../experiments/language-exercise/modules/lang/rascal/tests/functionality/LanguageExercise.rsc#L469) | passed | passed | call |
| `visitBottomUpBreak` | [L473](../experiments/language-exercise/modules/lang/rascal/tests/functionality/LanguageExercise.rsc#L473) | passed | passed | call |
| `visitInnermost` | [L477](../experiments/language-exercise/modules/lang/rascal/tests/functionality/LanguageExercise.rsc#L477) | passed | passed | call |
| `visitOutermost` | [L480](../experiments/language-exercise/modules/lang/rascal/tests/functionality/LanguageExercise.rsc#L480) | passed | passed | call |
| `visitActions` | [L483](../experiments/language-exercise/modules/lang/rascal/tests/functionality/LanguageExercise.rsc#L483) | passed | passed | call |
| `reifiedTypes` | [L495](../experiments/language-exercise/modules/lang/rascal/tests/functionality/LanguageExercise.rsc#L495) | passed | passed | call |
| `inlineParsing` | [L502](../experiments/language-exercise/modules/lang/rascal/tests/functionality/LanguageExercise.rsc#L502) | unsupported | passed | test_declaration: UnsupportedSyntax ([L503](../experiments/language-exercise/modules/lang/rascal/tests/functionality/LanguageExercise.rsc#L503)) |
| `concreteSyntax` | [L507](../experiments/language-exercise/modules/lang/rascal/tests/functionality/LanguageExercise.rsc#L507) | unsupported | passed | test_declaration: UnsupportedSyntax ([L508](../experiments/language-exercise/modules/lang/rascal/tests/functionality/LanguageExercise.rsc#L508)) |
| `concreteRewrite` | [L513](../experiments/language-exercise/modules/lang/rascal/tests/functionality/LanguageExercise.rsc#L513) | unsupported | passed | test_declaration: UnsupportedSyntax ([L514](../experiments/language-exercise/modules/lang/rascal/tests/functionality/LanguageExercise.rsc#L514)) |
| `regularSyntaxSymbols` | [L520](../experiments/language-exercise/modules/lang/rascal/tests/functionality/LanguageExercise.rsc#L520) | unsupported | passed | test_declaration: UnsupportedSyntax ([L520](../experiments/language-exercise/modules/lang/rascal/tests/functionality/LanguageExercise.rsc#L520)) |
| `lexicalSyntaxSymbols` | [L526](../experiments/language-exercise/modules/lang/rascal/tests/functionality/LanguageExercise.rsc#L526) | unsupported | passed | test_declaration: UnsupportedSyntax ([L526](../experiments/language-exercise/modules/lang/rascal/tests/functionality/LanguageExercise.rsc#L526)) |
| `heterogeneousValues` | [L533](../experiments/language-exercise/modules/lang/rascal/tests/functionality/LanguageExercise.rsc#L533) | unsupported | passed | test_declaration: UnsupportedSyntax ([L535](../experiments/language-exercise/modules/lang/rascal/tests/functionality/LanguageExercise.rsc#L535)) |
| `escapedIdentifiers` | [L540](../experiments/language-exercise/modules/lang/rascal/tests/functionality/LanguageExercise.rsc#L540) | passed | passed | call |
| `grammarLookaround` | [L544](../experiments/language-exercise/modules/lang/rascal/tests/functionality/LanguageExercise.rsc#L544) | unsupported | passed | test_declaration: UnsupportedSyntax ([L544](../experiments/language-exercise/modules/lang/rascal/tests/functionality/LanguageExercise.rsc#L544)) |
| `grammarRestrictions` | [L548](../experiments/language-exercise/modules/lang/rascal/tests/functionality/LanguageExercise.rsc#L548) | unsupported | passed | test_declaration: UnsupportedSyntax ([L550](../experiments/language-exercise/modules/lang/rascal/tests/functionality/LanguageExercise.rsc#L550)) |
| `grammarAssociativity` | [L556](../experiments/language-exercise/modules/lang/rascal/tests/functionality/LanguageExercise.rsc#L556) | unsupported | passed | test_declaration: UnsupportedSyntax ([L557](../experiments/language-exercise/modules/lang/rascal/tests/functionality/LanguageExercise.rsc#L557)) |
| `grammarStartAndBracket` | [L564](../experiments/language-exercise/modules/lang/rascal/tests/functionality/LanguageExercise.rsc#L564) | unsupported | passed | test_declaration: UnsupportedSyntax ([L564](../experiments/language-exercise/modules/lang/rascal/tests/functionality/LanguageExercise.rsc#L564)) |

## Reproduce

```sh
python3 experiments/language-exercise/run.py --reference --check
```

The reference option uses the existing pinned JVM classes and dependency classpath. Run `experiments/reference/run.py` first if that build is absent.
Without `--reference`, the command uses the recorded declaration inventory and JVM observations. It checks the source hash before executing native and Wasm cases.
Native expectations permit an unsupported case to become supported. A supported case must not regress, and an unsupported case must not become an unexpected failure.

Machine-readable results and exact diagnostics are in [coverage.json](../experiments/language-exercise/coverage.json).
The report is generated by `experiments/language-exercise/run.py`. Do not edit its case rows manually.

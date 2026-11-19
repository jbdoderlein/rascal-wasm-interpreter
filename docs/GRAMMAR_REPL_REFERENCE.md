# Grammar REPL: pinned JVM observations

Date: 2026-11-06.
Scope: executable reference evidence for the approved grammar REPL target.
Result: all 16 final observations match their expectations.
These observations do not approve a browser type representation or tree representation.

## Execution

The reference revision is `92135ec11c531a9d92697ba4ea158f16a496d119`.
The Rascal submodule has no worktree changes.
Java is OpenJDK Corretto `11.0.33+10-LTS`.
The existing compiled `ReferenceProbe` and dependency classpath were used without compilation or dependency changes.
The evaluator origin check requires `rascal/target/classes` ([ReferenceProbe.java](../experiments/reference/ReferenceProbe.java#L46), lines 46–50).

Execute this command from the repository root:

```sh
java -Xmx2g -cp "experiments/reference/build:rascal/target/classes:$(cat experiments/reference/build/classpath.txt)" ReferenceProbe experiments/reference/grammar-repl-cases.json experiments/reference/modules experiments/reference/grammar-repl-results.json rascal/target/classes examples
```

The final execution returned status 0.
The probe reads local module sources from `experiments/reference/modules` and `examples`.
It does not test the browser file loader.
Cases 1–11 share one evaluator session.
Case 12 starts a new session, which cases 13–16 retain.
No build command occurs between parse commands.
The JVM can generate and compile parser classes internally. This result does not establish a browser parser mechanism.

Two exploratory executions each matched 14 of 16 initial expectations and returned status 1.
They exposed incorrect expectations about `is appl` and access to `ParseTree` from the fresh session.
A temporary `Tree` binding also reported `is appl` as false.
A qualified `ParseTree::parse` call in that session reported `UndeclaredModule`.
The final cases retain the observed `is appl` result and use existing module functions for Unicode checks.
No exploratory failure is classified as a desired browser result.

Artifacts:

- [grammar-repl-cases.json](../experiments/reference/grammar-repl-cases.json): 16 ordered inputs and expectations.
- [grammar-repl-results.json](../experiments/reference/grammar-repl-results.json): final probe output, including errors.

## Observations

Each row corresponds to one final case, in file order.
The case names use the prefix `grammar-repl-`.
The JSON files contain the complete commands and exact returned values.

| Case suffix | Executed observation | Source evidence |
| --- | --- | --- |
| `unknown-type` | `#Expr` before grammar import throws `UndeclaredType`. The error covers command offset 1, length 4. | [UserType.java](../rascal/src/org/rascalmpl/semantics/dynamic/UserType.java#L43), lines 43–76. |
| `example-import` | `import Example::Expressions;` returns `void`. The local source declares `Expr`, `Number`, and `WS`. | [Expressions.rsc](../examples/Example/Expressions.rsc#L1), lines 1–11. |
| `reified-facts` | `#Expr.symbol` returns `sort("Expr")`. `#Expr.definitions[#Expr.symbol]?` returns `true`. This is a definition-map existence check. | [Expression.java](../rascal/src/org/rascalmpl/semantics/dynamic/Expression.java#L2364), lines 2364–2378. [RascalValueFactory.java](../rascal/src/org/rascalmpl/values/RascalValueFactory.java#L134), line 134. |
| `parse-without-library` | After grammar import, `parse(#Expr, "1 + 2 * 3")` throws `UndeclaredVariable` for `parse`. Its command span is offset 0, length 5. | The example has no imports: [Expressions.rsc](../examples/Example/Expressions.rsc#L1), lines 1–11. The API is declared in [ParseTree.rsc](../rascal/src/org/rascalmpl/library/ParseTree.rsc#L481), lines 481–485. |
| `parsetree-import` | `import ParseTree;` returns `void`. Later unqualified parse calls succeed. This requirement applies to this example and session. | [ParseTree.rsc](../rascal/src/org/rascalmpl/library/ParseTree.rsc#L481), lines 481–485. |
| `typed-precedence` | Assignment to `Expr` succeeds. The root reports `is add = true`, `is appl = false`, and `.prod.def = label("add",sort("Expr"))`. Its right operand reports `is multiply = true`. Both multiplication operands and the left addition operand report `is number = true`. The yielded text is `1 + 2 * 3`. | [Expressions.rsc](../examples/Example/Expressions.rsc#L6), lines 6–11. [ConcreteSyntaxResult.java](../rascal/src/org/rascalmpl/interpreter/result/ConcreteSyntaxResult.java#L52), lines 52–61. [ParseTree.rsc](../rascal/src/org/rascalmpl/library/ParseTree.rsc#L162), lines 162–167 and 188–191. |
| `default-origin` | Parsing without an origin returns `.src = |unknown:///|(0,9,<1,0>,<1,9>)`. The input origin differs from the REPL command origin. | [ParseTree.rsc](../rascal/src/org/rascalmpl/library/ParseTree.rsc#L481), lines 481–482. |
| `explicit-spans` | Every selected subtree retains `test:///grammar-repl/expression`. Root offset/length is `0/9`. Left number is `0/1`. Multiplication is `4/5`. Last number is `8/1`. Lines are 1. Columns equal the corresponding offsets and end offsets. | [ParseTree.rsc](../rascal/src/org/rascalmpl/library/ParseTree.rsc#L484), lines 484–485. The `.src` field is declared at line 405. |
| `malformed-input` | `1 + ?` throws Java `Throw` containing Rascal `ParseError`. Its input location is `|test:///grammar-repl/invalid|(4,1,<1,4>,<1,5>)`. | [ParseTree.rsc](../rascal/src/org/rascalmpl/library/ParseTree.rsc#L408), lines 408–415. Compare the existing catch in [Grammar.rsc](../experiments/reference/modules/Feasibility/Grammar.rsc#L92), lines 92–97. |
| `repeat-import` | A second import of `Example::Expressions` returns `void` after the malformed parse. This does not establish that import skips initialization. | At the evaluator root, import resets and loads an existing module: [Import.java](../rascal/src/org/rascalmpl/semantics/dynamic/Import.java#L251), lines 251–265. |
| `repeat-parse` | The same session parses `4 * 5 + 6`. Its root is `add`, left operand is `multiply`, and right operand is `number`. The yielded text matches the new input. | [Expressions.rsc](../examples/Example/Expressions.rsc#L6), lines 6–11. |
| `feasibility-import` | A fresh session imports `Feasibility::Grammar` and returns `void`. Its exported helper functions execute the remaining grammar checks. | [Grammar.rsc](../experiments/reference/modules/Feasibility/Grammar.rsc#L1), lines 1–18. |
| `default-ambiguity` | `ambiguityRejected()` returns `true`. It catches Rascal `Ambiguity(_,_,_)` from the default parse of `n+n+n`. | [Grammar.rsc](../experiments/reference/modules/Feasibility/Grammar.rsc#L81), lines 81–85. Default argument: [ParseTree.rsc](../rascal/src/org/rascalmpl/library/ParseTree.rsc#L481), line 481. |
| `allowed-ambiguity` | `ambiguityAllowed()` returns `true`. With `allowAmbiguity=true`, the same input produces `amb` with a set of two alternatives. No display-order comparison occurs. | [Grammar.rsc](../experiments/reference/modules/Feasibility/Grammar.rsc#L76), lines 76–79. |
| `unicode-spans` | `[unicodeLocation(), unicodeError()]` returns `[true,true]`. The first checks that `😀é` yields unchanged text and tree length 2. The second catches `ParseError` for `😀?` and checks offset 1 and column 1. | [Grammar.rsc](../experiments/reference/modules/Feasibility/Grammar.rsc#L137), lines 137–147. Unicode position documentation: [ParseTree.rsc](../rascal/src/org/rascalmpl/library/ParseTree.rsc#L391), lines 391–397. |
| `colliding-module-import` | Importing `Example::Expressions` after `Feasibility::Grammar` returns `void`. Both sources declare `Expr` and `Number`. Import itself does not reject these shared names. | [Expressions.rsc](../examples/Example/Expressions.rsc#L5), lines 5–11. [Grammar.rsc](../experiments/reference/modules/Feasibility/Grammar.rsc#L9), lines 9–15. Import registration: [Import.java](../rascal/src/org/rascalmpl/semantics/dynamic/Import.java#L443), lines 443–450. |

The expression example does not declare `lhs` or `rhs` fields.
The cases therefore inspect raw `.args` positions 0 and 4 for the binary operands.
The feasibility fixture declares those fields, but that fact does not add them to the expression example.
The typed `is` operation checks production labels in the cited implementation.
Do not infer the physical constructor name from the result of `t is appl`.

## Checks and limits

The final probe checked 16 expectations: 13 successful values and three expected errors.
All 16 matched.
A separate Python check verified the case/result names, commands, count, and all `passed` fields.
It also checked the exact two static-error locations and the malformed-input `ParseError` location in the error message.

The probe checks expected error classes, but does not assert complete error messages.
It does not populate `errorLocation` for Java `Throw` ([ReferenceProbe.java](../experiments/reference/ReferenceProbe.java#L74), lines 74–83).
The malformed-input span therefore comes from `actual`, rather than an `errorLocation` field.
The Unicode helper checks only the fields listed above. It does not check every location field.

The four input hashes in `baseline-environment.json` still match the existing baseline inputs.
Those inputs are `cases.json`, `ReferenceProbe.java`, `modules/Feasibility/Grammar.rsc`, and `examples/Example/Expressions.rsc`.
The existing baseline inputs and result snapshots were not written.
No reference source, Rust source, web source, toolchain, or dependency was changed.

Unresolved behavior:

- Name resolution and grammar combination after the collision import remain untested.
- Missing module files, changed source on repeat import, and browser module replacement remain untested.
- Reification checks establish the root symbol and its definition entry. They do not compare the full grammar value.
- The existing ambiguity helper checks two alternatives. It does not check every alternative's structure or source span.
- These JVM cases do not establish Rust or browser behavior, performance, or resource use.

## Implementation boundary

This report makes no implementation recommendation.
The corrected [grammar REPL requirements](GRAMMAR_REPL.md) put direct declarations before module loading.
The previous combined value-model approval request is withdrawn.
The observations establish reference behavior. They do not select an internal storage or ownership design.
No runtime interface changed.
The two JSON files use the existing probe input and output formats.
The coordinating contributor reviewed the cases, results, and source citations before integration.

## Direct REPL declarations

The user clarified that grammar declarations must work directly in the REPL.
A separate probe now executes this exact sequence in a fresh evaluator session:

```rascal
import ParseTree;
lexical IntegerLiteral = [0-9]+;
start syntax Exp = IntegerLiteral | Exp "+" Exp;
parse(#Exp,"2+3");
```

All four commands execute successfully without a module import or a module file.
The first three harness results are `void`.
The fourth result is a tree whose root produces `sort("Exp")`.
Its child sequence includes two expression trees, a literal plus, and zero-width default layout nodes.
The repeated digit class becomes a regular list application, rather than private parser helper rules.
The root location is `|unknown:///|(0,3,<1,0>,<1,3>)`.
These details are recorded in the complete constructor value in the result snapshot.
The harness reports constructor text. It does not test the shell's `Exp: (Exp)` formatting.

Three further observations confirm that the tree yields `2+3`, a later parse yields `12+34`, and `#Exp.symbol` is `sort("Exp")`.
The final execution returned status 0 and matched all seven expectations.
The first exploratory execution recorded the returned constructor value for review before fixing its expected value.

Artifacts:

- [inline-grammar-cases.json](../experiments/reference/inline-grammar-cases.json)
- [inline-grammar-results.json](../experiments/reference/inline-grammar-results.json)

Execute the probe from the repository root:

```sh
java -Xmx2g -cp "experiments/reference/build:rascal/target/classes:$(cat experiments/reference/build/classpath.txt)" ReferenceProbe experiments/reference/inline-grammar-cases.json experiments/reference/modules experiments/reference/inline-grammar-results.json rascal/target/classes examples
```

This uses the same pinned revision, compiled harness, and dependency classpath as the module-based observations above.
No Rust or browser implementation is established by this probe.

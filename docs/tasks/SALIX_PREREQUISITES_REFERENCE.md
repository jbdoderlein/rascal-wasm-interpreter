The pinned JVM interpreter matched all 120 ordered cases in this reference slice.
The slice contains 104 behavior checks and 16 setup commands.
It covers the four approved Salix prerequisites, plus switch and failure retry.
It does not establish runtime implementation coverage.

The fixture files are:

- [Cases](../../experiments/reference/salix-prerequisites-cases.json).
- [Results](../../experiments/reference/salix-prerequisites-results.json).
- [Environment](../../experiments/reference/salix-prerequisites-environment.json).

The Rascal revision is `92135ec11c531a9d92697ba4ea158f16a496d119`.
The Salix revision is `3a803dfd11ede584201f43a741a9ef56b62da5c2`.
Both reference worktrees were clean during the check.
The existing compiled `ReferenceProbe` loaded the evaluator from `rascal/target/classes`.
No Maven command, Java compilation, runtime change, or submodule change was necessary.

| Feature | Commands |
| --- | ---: |
| Generic functions, callbacks, aliases, and ADTs | 23 |
| Function keywords and defaults | 16 |
| Constructor keywords and defaults | 30 |
| Varargs | 19 |
| Function dispatch and failure retry | 17 |
| Switch | 8 |
| Combined Salix shapes | 7 |
| Total | 120 |

The categories separate 100 successful commands, 18 expected language errors, and two known reference limitations.
Setup commands are included in the successful category.
A passing observation means that the JVM matched its recorded expectation.
It does not mean that the command returned a successful language result.

One list argument supplies the varargs tail directly when its type fits the complete tail type.
For `list[int] f(int xs...)=xs`, `f([1,2])` returns `[1,2]`.
For `list[value] f(value xs...)=xs`, `f([1,2])` also returns `[1,2]`.
However, `f([1,2],3)` returns `[[1,2],3]`.
Two arguments do not receive the single-list treatment.

A required positional prefix remains necessary.
Both `f("x",[1,2])` and `f("x",1,2)` supply the same integer tail after that prefix.
An omitted tail becomes an empty list.
Varargs and keywords can occur in the same call.
A keyword default can read the bound varargs list.
A `value` binding that contains `[1,2]` does not satisfy the tested `int` varargs call.

Evidence: [tail conversion](../../rascal/src/org/rascalmpl/interpreter/result/AbstractFunction.java:408),
[varargs eligibility](../../rascal/src/org/rascalmpl/interpreter/result/AbstractFunction.java:226),
and [call preparation](../../rascal/src/org/rascalmpl/interpreter/result/RascalFunction.java:295).
See cases `sp-va-list`, `sp-va-value-list`, `sp-va-list-middle`, and `sp-va-static-value-tail`.

Function defaults run on each call, after positional matching.
They use the function declaration scope and the current call bindings.
A positional parameter hides an outer variable with the same name.
Earlier keyword parameters are available to later defaults.
The tested forward reference raises `UndeclaredVariable`.
Defaults run in declaration order.

An explicit keyword skips its default expression.
Actual argument expressions run before defaults.
The side-effect cases check positional order, keyword source order, and skipped defaults.
Duplicate keywords evaluate both expressions and retain the last value.
Unknown function keywords evaluate their expressions, then disappear from the call bindings.
The fixture does not capture warning output.

Evidence: [keyword evaluation](../../rascal/src/org/rascalmpl/semantics/dynamic/Expression.java:510)
and [default binding](../../rascal/src/org/rascalmpl/interpreter/result/AbstractFunction.java:643).
See cases `sp-kw-scope`, `sp-kw-order`, `sp-kw-effects`, `sp-kw-actual-order`, and `sp-kw-duplicate-effects`.

Constructor defaults differ from function defaults.
Construction does not evaluate a missing keyword default.
A field read evaluates that default in the declaration scope.
Constructor-specific defaults can read positional fields.
Common defaults can read earlier common keywords.
The side-effect case returns `<0,1,2>` for construction, first read, and second read.
Thus, the tested defaults are evaluated again on each field read.

For `data A(int x=1,int y=x+1)=a()`, the JVM returns these results:

| Expression | Result |
| --- | --- |
| `a()==a(x=1)` | `false` |
| `a() has x` | `true` |
| `a().x?` | `false` |
| `a(x=1).x?` | See explicit-field checks with `p(3,x=8)` |
| `a().y` | `2` |
| `a()[x=5].y` | `6` |
| `a(x=5).y` | `6` |

The `has` operator checks positional fields and declared keyword fields.
The definedness operator checks positional fields and explicitly stored keyword values.
A missing default can therefore be readable while its definedness check returns false.
Equality distinguishes an absent keyword from an explicitly stored default value.
An unknown constructor keyword is stored, as shown by `p(3,z=9)`.
An unknown function keyword is discarded.

Constructor keyword patterns can match a lazy default.
The cases check common fields, explicit fields, missing defaults, field updates, and declared field types.
A failing default does not run during construction or `has`.
Reading that field raises a Rascal `ArithmeticException`, carried by Java `Throw`.
An explicit value skips the failing default.

Evidence: [constructor defaults](../../rascal/src/org/rascalmpl/interpreter/result/ConstructorFunction.java:77),
[field reads](../../rascal/src/org/rascalmpl/interpreter/result/ConstructorResult.java:99),
[`has` and definedness](../../rascal/src/org/rascalmpl/interpreter/result/ConstructorResult.java:66),
and [field updates](../../rascal/src/org/rascalmpl/interpreter/result/ConstructorResult.java:233).
See cases `sp-ctor-equality`, `sp-ctor-has`, `sp-ctor-dependency`, `sp-ctor-lazy-side-effect`, and `sp-ctor-explicit-skip-failure`.

Generic calls retain the difference between static types and runtime values.
The identity function accepts a `value` binding that contains an integer.
Its result still has the static restrictions of `value`.
Adding an integer to that result raises `UnsupportedOperation` in the tested expression.
An ordinary integer formal can match the integer runtime value from a `value` binding.

The generic callback case also accepts that binding and calls an integer callback successfully.
An incompatible string argument fails when the callback is called.
The fixture includes callback return types, broader callback parameters, bounds, nested lists, and mixed arguments for a repeated type parameter.
The alias cases check named tuple fields and a wrong return type.
The `Maybe[&T]` cases check empty and populated constructors, field reads, callback use, and a wrong instantiation.

A repeated type parameter does not require equal values.
A repeated typed formal with the same variable name also does not impose value equality in the tested function.
An untyped repeat of the first variable does impose equality.
Cases `sp-gen-repeated-equal-pattern` and `sp-gen-repeated-untyped-pattern` separate these forms.

Evidence: [static type binding](../../rascal/src/org/rascalmpl/interpreter/result/AbstractFunction.java:344),
[formal matching](../../rascal/src/org/rascalmpl/interpreter/matching/TypedVariablePattern.java:97),
and [return types](../../rascal/src/org/rascalmpl/interpreter/result/RascalFunction.java:437).
See cases `sp-gen-static-operation`, `sp-gen-dynamic-formal`, and `sp-gen-callback-static-value`.

Dispatch does not apply one general rule that selects the most specific type.
Ordinary alternatives retain declaration order.
A broad `value` clause can therefore precede and hide an `int` clause.
Literal clauses also retain their tested order relative to ordinary clauses.
Default alternatives run only after primary alternatives fail.
Default alternatives retain their own tested declaration order.

Constructor-pattern alternatives receive separate priority.
The JVM selects a later constructor-pattern clause before an earlier broad ordinary clause.
`OverloadedFunction.addAll` groups indexed constructor patterns before ordinary alternatives.
Within each constructor group, the source retains candidate order.
This distinction is necessary for `sp-dispatch-ctor-priority`.

A false function guard permits the next alternative.
Unlabeled failure and failure labeled with the function name permit retry.
Failure with another label raises `UnguardedFail` in the tested function.
Formal list matching can retry another decomposition after failure.
Side effects completed before retry remain visible.

Evidence: [candidate grouping](../../rascal/src/org/rascalmpl/interpreter/result/OverloadedFunction.java:185),
[primary and default calls](../../rascal/src/org/rascalmpl/interpreter/result/OverloadedFunction.java:363),
and [formal retry](../../rascal/src/org/rascalmpl/interpreter/result/RascalFunction.java:339).

Switch cases cover literals, typed patterns, constructors, default selection, no match, source order, and failure retry.
A case can use `fail` to continue with another case.
The pinned parser rejects `when` between a switch pattern and its colon.
This rejected form is a separate source-syntax limitation.
A conditional case can instead use an `if` statement and `fail` in its body.

Evidence: [switch execution](../../rascal/src/org/rascalmpl/semantics/dynamic/Statement.java:955)
and [case grammar](../../rascal/src/org/rascalmpl/library/lang/rascal/syntax/Rascal.rsc:656).
The fixture does not extend the pinned grammar.

The Salix checks combine generic aliases, callback defaults, explicit callbacks, keyword nodes, and heterogeneous button arguments.
The `makeApp` checks use an in-memory callback result in place of the complete request/response protocol.
They preserve the relevant generic parameter and default-callback forms.
They do not import or execute the complete Salix framework.
The source shapes come from [App](../../salix-core/src/main/rascal/salix/App.rsc:47),
[Node](../../salix-core/src/main/rascal/salix/Node.rsc:15), and [HTML](../../salix-core/src/main/rascal/salix/HTML.rsc:70).

The known internal failure is `sp-kw-default-type-error`.
A function default declares `int` but returns a string.
The pinned default path omits the type check before construction of the typed result.
The JVM consequently raises `java.lang.ClassCastException`.
This internal exception is not a required Rust language result.
The other known limitation is the rejected switch `when` syntax.

Error records retain the actual simple Java class name from the probe.
`actualJavaClass` resolves that name to the package in the pinned source or the JVM.
This resolution is metadata, not additional JVM instrumentation.
Ten errors contain exact source spans from the unchanged probe.
Nine `Throw` records contain a start point parsed from the original error message.
The probe does not export `Throw.getLocation()`, so their full spans remain null.
The internal `ClassCastException` also has no exported Rascal span.
No missing span is replaced with an estimated expression span.

Each case records its feature, session, dependencies, source evidence, and expected outcome.
`freshSession` starts a new evaluator.
Run the cases in their stored order.
The fixture records setup dependencies explicitly.
The environment file records the command, classpath, JVM version, revisions, and input hashes.
The existing source-origin guard passed during execution.
A deliberate wrong expected origin also failed before case execution.

The changes are limited to the three fixture files and this report.
The checks include 120 JVM observations, the negative origin check, metadata consistency, source references, and file hashes.
No runtime interface changed.
The fixture interface adds metadata to fields already accepted by `ReferenceProbe`.
The compiled probe ignores these extra fields.

Remaining limits are the missing full `Throw` spans, the internal default-type failure, and the bounded source scope.
Numeric syntax, reification, complete module loading, Salix host operations, interruption, Rust, Wasm, and browser execution remain outside this slice.
The coordinating contributor must review the fixtures before runtime integration.

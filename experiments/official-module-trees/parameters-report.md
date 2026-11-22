# Parameterized grammar definitions: pinned JVM evidence

Date: 2026-11-22.
Reference revision: `92135ec11c531a9d92697ba4ea158f16a496d119`.
Scope: reduced JVM reference cases only. No production implementation changed in this task.

## Public templates and instantiated trees

Public definitions retain formal template heads.
For this declaration:

```rascal
syntax Box[&T] = box: &T item;
```

the exact definition is:

```rascal
parameterized-sort("Box",[parameter("T",adt("Tree",[]))]):
  choice(
    parameterized-sort("Box",[parameter("T",adt("Tree",[]))]),
    {prod(
      label("box",parameterized-sort("Box",[parameter("T",adt("Tree",[]))])),
      [label("item",parameter("T",adt("Tree",[])))],
      {})})
```

The executable fixture escapes constructor names where Rascal syntax requires it.
The definition has no instantiated `Box[Number]` head.
The ordinary `Root` production refers to actual uses `Box[Number]` and `Box[Word]`.

At the `complete-unexpanded-definition-keys` case, `#Root.definitions` contains exactly these seven keys:

- `sort("Root")`
- `sort("Number")`
- `sort("Word")`
- `lex("Digits")`
- `parameterized-sort("Box",[parameter("T",adt("Tree",[]))])`
- `layouts("$default$")`
- `empty()`

This is the unexpanded visible grammar map, rather than a reachable instantiated definition map.
Later, `#Root.definitions` also contains the unused lexical template after its declaration.

Parsed trees retain actual symbols.
The number box has this production:

```rascal
prod(
  label("box",parameterized-sort("Box",[sort("Number")])),
  [label("item",sort("Number"))],
  {})
```

The word box has the corresponding `sort("Word")` actual.
Typed assignments of these fields to `Number` and `Word` both succeed.
No formal `parameter` remains in these instantiated field symbols.

## Direct reification limitation

The pinned interpreter rejects direct `#Box[Number]` with `UndeclaredType`.
It also rejects bare `#Box` with `UndeclaredType`.
These errors do not establish arity validation: the valid one-actual expression already fails.

An explicit reified value works:

```rascal
type(parameterized-sort("Box",[sort("Number")]), (#Root).definitions)
```

Its symbol contains the actual parameter.
Its definitions remain identical to `#Root.definitions`, with the formal template head.
Parsing this value succeeds because the grammar contains an ordinary use of `Box[Number]`.

`SyntaxDefinition.Language.interpret` registers a concrete syntax type only when the declared head is a plain nonterminal.
`UserType.Parametric.typeOf` resolves aliases and ADTs, but does not resolve parameterized concrete syntax declarations.
This explains the direct `#Box[Number]` limitation.
The report does not propose replacing this failure with new reference behavior.

## Nested and recursive templates

The nested template is:

```rascal
syntax Wrapper[&U] = wrapper: Box[&U] inner;
syntax NestedRoot = Wrapper[Number];
```

Reification retains the formal `Wrapper[parameter("U",adt("Tree",[]))]` head.
Its body references `Box[parameter("U",adt("Tree",[]))]`.
Parsing `12` through `#NestedRoot` produces an actual `Wrapper[Number]` head and an actual `Box[Number]` child.
The nested `item` field has type `Number`.

The recursive template is:

```rascal
syntax Chain[&T]
  = single: &T item
  | more: &T item "," Chain[&T] tail;
syntax ChainRoot = Chain[Number];
```

The public definition retains the formal head and the formal recursive reference.
Parsing `1,2` yields actual `Chain[Number]` heads for both `more` and `single` nodes.
The recursive child field resolves to `Number`.
The complete formal production comparison includes the inserted default layout symbols.

## Lexical parameterization and expansion seeds

Lexical parameterization works through a declared ordinary use:

```rascal
lexical Pack[&T] = pack: &T item;
syntax LexRoot = Pack[Digits];
```

The template has a formal `parameterized-lex` head.
The use in `LexRoot` resolves to `parameterized-lex("Pack",[lex("Digits")])`.
Parsing `12` produces that exact actual head and `[label("item",lex("Digits"))]` as its body.
The `item` field can be assigned to a `Digits` variable.
An explicit actual lexical reified value also parses after this ordinary use exists.

The earlier direct request, before any ordinary production used `Pack[Digits]`, failed with `UndeclaredNonTerminal`.
`parameters-lexical-direct-observation.json` preserves that observation and its setup names.
It is a diagnostic observation, rather than a failed native conformance case.

`Parameters.rsc` seeds expansion from parameterized uses in non-template productions.
It does not seed expansion from the requested start symbol alone.
It removes templates from the expanded production set and creates instantiated copies for discovered uses.
Nested uses extend the work set. An instantiated-symbol set prevents repeating the same use.

Consequently, always specializing a requested actual start symbol can accept more than this pinned parser path.
Public definitions must still retain formal templates independently of private expansion strategy.
The JVM provides no direct contract for the Rust-only `GrammarModule::grammar()` helper when no closed root exists.
Template declarations themselves succeed and return `void`.

## Errors and source locations

| Case | Observed JVM result | Location |
| --- | --- | --- |
| `#Box[Number]` | `UndeclaredType` | `test:///repl/direct-actual-type-unsupported`, offset 1, length 11, line 1 columns 1-12 |
| `#Box` | `UndeclaredType` | `test:///repl/missing-actuals`, offset 1, length 3, line 1 columns 1-4 |
| Explicit `Box[Number,Word]` parser request | `UndeclaredNonTerminal` | The pinned `ParseTree.rsc` parser function, offset 24104, length 3103, lines 491-522 |
| Explicit `Box[]` symbol parser request | `UndeclaredNonTerminal` | The same pinned parser function location |
| Parse `w` with the valid explicit `Box[Number]` type | `ParseError` | `test:///parameters-rejected`, offset 0, length 1, line 1 columns 0-1 |

The malformed parser requests include explicit input URIs.
The JVM still attributes their missing generated entry to the library parser function.
These are observed missing-entry failures, rather than dedicated parameter-arity diagnostics.
`Parameters.rsc:46` constructs substitutions from the intersection of formal and actual index sets.
The source contains no explicit arity check at that point.
The explicit empty-actual symbol is a constructed public value. It is not a claim that source syntax permits `Box[]`.

For the successful `Root` parse at `test:///parameters-input`:

- Root: `(0,3,<1,0>,<1,3>)`.
- Number field: `(0,2,<1,0>,<1,2>)`.
- Word field: `(2,1,<1,2>,<1,3>)`.

The recursive tail at `test:///parameters-chain` has range `(2,1,<1,2>,<1,3>)`.
These location values are checked by Rascal equality.

## Source citations

- `references/rascal/src/org/rascalmpl/semantics/dynamic/Expression.java:2364-2381`: obtain the grammar rules and directly construct nonterminal reified values with that unexpanded map. Other types use `TypeReifier`.
- `references/rascal/src/org/rascalmpl/interpreter/Evaluator.java:717-719`: `getGrammar` uses `getGrammarFromModules`.
- `references/rascal/src/org/rascalmpl/parser/ParserGenerator.java:112-125`: distinguish module grammar conversion from later parameter expansion.
- `references/rascal/src/org/rascalmpl/types/TypeReifier.java:48-63`: generic reification builds the indexed choice map.
- `references/rascal/src/org/rascalmpl/types/TypeReifier.java:142-183`: parameterized definitions are looked up by name for type reconstruction.
- `references/rascal/src/org/rascalmpl/types/TypeReifier.java:209-230`: grammar access through `TypeStoreWithSyntax`.
- `references/rascal/src/org/rascalmpl/types/NonTerminalType.java:149-194`: preserve the nonterminal symbol and collect its grammar productions through the syntax-aware store.
- `references/rascal/src/org/rascalmpl/semantics/dynamic/SyntaxDefinition.java:55-65`: only a plain syntax head registers a concrete syntax type.
- `references/rascal/src/org/rascalmpl/semantics/dynamic/UserType.java:43-76,90-143`: plain lookup and the alias/ADT-only parametric type path.
- `stdlib/lang/rascal/grammar/definition/Productions.rsc:46-51`: formal syntax and lexical template heads.
- `stdlib/lang/rascal/grammar/definition/Symbols.rsc:48-57`: parameterized uses and `parameter(name,adt("Tree",[]))`.
- `stdlib/lang/rascal/grammar/definition/Names.rsc:17-43`: resolve syntax versus lexical kinds, including parameterized uses.
- `stdlib/lang/rascal/grammar/definition/Parameters.rsc:26-54`: collect templates, seed actual uses, substitute formals, and discover nested uses.

## Executed checks and writable files

All 26 reduced JVM cases pass:

```sh
python3 experiments/official-module-trees/parameters-reference.py
```

The extra case above the approximate 25-case target distinguishes declared lexical use from an unused lexical template.
The runner reuses `experiments/reference/ReferenceProbe.java` and the existing checker dependency classpath.
It checks the pinned revision and loaded evaluator class location.
Compilation uses a temporary directory.
Definitions and unordered values are compared through Rascal equality.
Generated parser class identifiers in error messages are observations, not stable equality expectations.

This task writes only:

- `experiments/official-module-trees/parameters-cases.json`
- `experiments/official-module-trees/parameters-reference.py`
- `experiments/official-module-trees/parameters-reference-results.json`
- `experiments/official-module-trees/parameters-lexical-direct-observation.json`
- `experiments/official-module-trees/parameters-report.md`

No old corpus, native check, full regression, Wasm check, browser check, or installation ran in this task.
No production type or interface changed. No snapshot or pin changed. No commit or push was made.
The coordinator owns the shared-engine representation and runtime implementation.
This report does not select a new parser architecture or a Rust helper API policy.

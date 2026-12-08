# Grammar values and retained parsers

Date: 2026-11-16.
Status: confirmed D8 implementation on 2026-11-16.
The user approved this design for the first plain QL target, with pinned Rascal semantics.

## Reason for the decision

The shared parser already accepts runtime grammars.
The selected evaluator path now connects grammar declarations, reified definitions, parser functions, and typed trees.
The plain QL Salix target requires this connection.
The SpaceTime harness is a later target.
The same implementation must support direct grammar declarations in the REPL.

The pinned JVM supplies the language behavior. The choice below concerns internal storage and ownership.
It does not ask the user to select Rascal semantics.

## Dynamic grammar requirement

Grammar modules arrive as source at runtime, including after the browser has loaded the Wasm interpreter.
The user can add or import a module that contains grammar declarations and functions.
The session makes its grammar available to reification, parsing, and concrete syntax.
`import ParseTree;` supplies the normal Rascal parsing interface.
No Wasm rebuild, JVM, remote parser, or precompiled list of user grammars is required.
Direct grammar declarations in the REPL remain required.

For example, the user supplies this new module through the browser source workspace:

```rascal
module MyLanguage
lexical Digits = [0-9]+;
start syntax Number = Digits;
```

The same browser session must then accept:

```rascal
import MyLanguage;
import ParseTree;
parse(#Number, "123");
```

This declaration-to-parse path is implemented and checked with dynamic module imports.

“Immutable” describes an individual value, not the set of grammars available to the session.
A later module import or declaration can supply new grammar definitions.
Evaluating a new `#Number` uses the definitions then available in its environment.
A previously created type value or parser retains its earlier definitions.
The storage proposal must support both dynamic imports and retained values.

## Reference evidence

The [twenty executed observations](../experiments/spacetime-ql/grammar-snapshot/results.json)
use the pinned interpreter and Boolean comparisons where values contain unordered collections.
Run them with `python3 experiments/spacetime-ql/grammar-snapshot/run.py`.

- A later declaration adds a production to the same syntax type.
- A previously evaluated reified type retains its earlier definitions.
- A parser created from that old type accepts the earlier language and rejects the added production.
- A new reified type contains both productions. Its symbol equals the old symbol.
- An earlier tree still yields its original text.
- In the recorded checks, different source locations make the trees unequal and distinct map keys.
  These checks use `parse(oldType, ...)` where `oldType` is declared as `value`.
  They do not establish all equality rules for statically typed concrete syntax.

Reference sources:
[TypeReifier.java](../rascal/src/org/rascalmpl/types/TypeReifier.java),
[ParseTree.rsc](../rascal/src/org/rascalmpl/library/ParseTree.rsc), and
[ConcreteSyntaxResult.java](../rascal/src/org/rascalmpl/interpreter/result/ConcreteSyntaxResult.java).
Concrete syntax equality, layout handling, and collection keys need separate typed reference cases before implementation.

## Confirmed storage

1. Keep grammar declarations in the existing session and module environments.
   Apply the existing module-group publication rule to module grammar changes.
   Add REPL declarations only after preparation succeeds.
2. Represent reified `symbol` and `definitions` with immutable Rascal data values.
   A reified type owns its definitions. A later declaration does not change those values.
   Do not use a session-global grammar version registry.
3. Add a nonterminal type representation with a stable grammar symbol.
   Do not expose the parser's local rule numbers as type identity.
4. Represent tree productions, children, layout, and locations with the existing data-value storage.
   Add the required nonterminal type, field, yield, and matching behavior.
   Generic ADT operations alone do not supply Rascal tree semantics.
5. Add a parser callable value that retains the reified type through shared immutable ownership.
   The callable also retains the ambiguity and recovery options from its creation.
   Its calls prepare and parse from those retained definitions with the existing shared engine.
   This value does not retain a mutable grammar environment or introduce another scope collector.
6. Compile the parser data for each call initially. Do not add a persistent compilation cache.
   Keep grammar preparation, parsing, tree conversion, and inspection interruptible.

This design reuses ordinary value ownership for grammar definitions and trees.
The existing scope collector continues to own captured variable environments.
It avoids a second lifetime system for grammar versions.
Parser preparation can cost more until measurements justify a cache.
Large definitions and tree cloning can also require later optimization.

## Alternative considered

A session registry could own compiled grammar versions and let values retain version handles.
That design could reuse preparation work. It would also require registry roots, version disposal,
reload rules, and collection rules for grammar handles held inside other values.
The current target does not require that extra owner.

## Implementation sequence

1. Complete the direct REPL declaration-to-parse path in [the existing requirements](GRAMMAR_REPL.md).
   Check retained values, errors, locations, reset, and interruption against the JVM.
2. Support the mixed grammar/function modules and extension behavior required by QL.
   Check imported and extended grammar visibility against the JVM before implementation.
3. Add the concrete quotations, holes, patterns, and tree operations used by QL Base and its holes.
4. Run the complete QL workspace after each increment. Record each new blocker.

Default parsing must reject ambiguity. Unsupported cycles, recovery, parser filters, and
unverified grammar forms must produce explicit diagnostics.
The first application target is QL without the SpaceTime harness.
The initial graph widget, trace, replay, and image controls are outside that first target.
This proposal does not select a browser resource bridge or a later trusted graph-widget interface.

## Implementation status

The selected plain QL path passes native, Wasm, and real browser checks on 2026-11-17.
See [the execution report](../experiments/plain-ql/README.md).
The original grammar REPL requirements also include browser tree inspection, which remains separate UI work.

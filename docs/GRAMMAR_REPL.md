# Grammar REPL increment

Date: 2026-11-06.
Status: direct grammar declarations in the REPL are required.
The selected runtime declaration, import, reification, and parse path is implemented as of 2026-11-17.
D8 storage is confirmed. See [the design and implementation status](GRAMMAR_VALUE_DESIGN.md).
This document states the behavior to implement. It does not select an internal storage or ownership design.

## Required first target

Define a grammar directly in the browser REPL and parse new text with it.
A module file or file upload must not be a prerequisite.
Use the existing shared parser and cooperative interruption mechanism.
Interruptible grammar preparation and parsing are already implemented separately from REPL grammar declarations.

Submit the user's commands separately, in the same session:

```rascal
import ParseTree;
lexical IntegerLiteral = [0-9]+;
start syntax Exp = IntegerLiteral | Exp "+" Exp;
parse(#Exp,"2+3");
```

The lexical declaration must remain available when the syntax declaration is submitted.
The syntax declaration must remain available when `#Exp` is evaluated.
Parsing must return an `Exp` tree for `2+3`, rather than a string or an untyped parser report.
The terminal must display the nonterminal type and concrete text.
Tree inspection can provide additional structure and locations. It must not be required to execute the commands above.
Changing the input must not require a Wasm rebuild.
A failed parse or an interrupt must leave the session available.
The [direct-declaration JVM probe](GRAMMAR_REPL_REFERENCE.md#direct-repl-declarations) matches seven observations for this sequence and later parses.

## Required type and tree behavior

### Reified nonterminal types

Support a runtime value for `#Exp`.
The value must represent the nonterminal and its grammar definitions, as required by Rascal.
It must remain a type value through evaluation. Do not replace it with a string name.
This step supports nonterminal reification, rather than every form of Rascal type reification.
It does not select the memory model for closures.

Reference: [TypeReifier.java:35](../rascal/src/org/rascalmpl/types/TypeReifier.java#L35) defines a type value with a symbol and grammar definitions.

### Typed parse trees

Return a typed parse-tree value from `parse`.
Its nonterminal type, production data, child order, layout, literal characters, and source locations must remain available.
Use a normalized tree representation that follows the supported Rascal `Tree` constructors.
Normalize the parser's private repetition helpers before creating a language value.
Do not expose helper rules as Rascal tree structure.
Do not select the first alternative when the input is ambiguous.

The initial implementation target is an unambiguous, acyclic tree.
Report ambiguity as an error. Report unsupported cyclic conversion explicitly.
Do not claim support for `allowAmbiguity`, recovery, or semantic filters in this increment.
General ADT construction, tree patterns, field operations, and concrete quotations remain separate language work.

References:

- [ParseTree.rsc:64](../rascal/src/org/rascalmpl/library/ParseTree.rsc#L64): a tree has the type of its production's symbol.
- [ParseTree.rsc:415](../rascal/src/org/rascalmpl/library/ParseTree.rsc#L415): default parsing rejects ambiguity.
- [ParseTree.rsc:481](../rascal/src/org/rascalmpl/library/ParseTree.rsc#L481): string parsing uses `unknown:///` as the default input origin.
- [UPTRNodeFactory.java](../rascal/src/org/rascalmpl/parser/uptr/UPTRNodeFactory.java): literal applications, character nodes, productions, and locations.

### Browser inspection

Keep tree values in the Rust evaluation path.
Send a structured inspection result to the browser when a command returns a tree or reified nonterminal type.
The browser displays that result with expandable children and source spans.
The inspection format is a project UI format. It is not a new Rascal constructor format.
Use node references to preserve sharing in the inspection result.
Build and inspect the result with interruption checks.

These requirements retain the information needed for later concrete syntax and tree operations.
It does not require a general ADT evaluator in the first grammar demonstration.

## Later module path

The approved explicit source-map boundary remains the module-loading direction.
After direct declarations work, apply the same grammar behavior to declarations from imported modules.
Use [Expressions.rsc](../examples/Example/Expressions.rsc) for precedence and associativity comparisons.
Do not fetch missing modules from a remote service.
The [module-based JVM report](GRAMMAR_REPL_REFERENCE.md) remains reference evidence for that later path.

File registration, grammar composition across modules, module initialization, and source replacement need their own semantic checks.
They must not block the first direct-declaration example.

## Acceptance checks

1. Execute the four user commands above as separate REPL submissions, without loading a file.
2. Confirm that the lexical and syntax declarations persist in the session.
3. Confirm that `parse(#Exp,"2+3")` returns an `Exp` tree and yields `2+3`.
4. Parse `12+34` in the same session without a rebuild.
5. Compare type, tree structure, layout, and locations with selected JVM observations.
6. Report unknown nonterminals, invalid input, ambiguity, and unsupported conversions explicitly.
7. Interrupt grammar preparation and parsing without discarding the session.
8. Check failed declarations and interruption for partial grammar changes before selecting update behavior.
9. Reset the session grammar with its other bindings.
10. Check the complete declaration-to-parse path in Chromium.

## Internal design boundary

The type and tree requirements above are Rascal behavior. They are not alternative language designs for the user to select.
The previous separate approval request for the combined value model is withdrawn.
That earlier clarification did not approve a storage design. The later D8 confirmation selects the current design.
Investigate live grammar updates and retained type/tree values before selecting their storage interfaces.
Explain actual architecture alternatives and obtain confirmation when a choice is required.

## Priority after this increment

The user requested broader Rascal support after the grammar REPL milestone.
The supplied examples require map types and values, inferred declarations, anonymous functions, and `return` statements.
Use these examples as acceptance targets after checking their pinned reference behavior.
Confirm captured-environment ownership before implementing anonymous functions that can retain variables.
Do not make later concrete syntax or Salix work a prerequisite for these language features.

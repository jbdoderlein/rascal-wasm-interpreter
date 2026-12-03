# Dr Ambiguity language gaps

These cases cover the open gaps from the first [Dr Ambiguity probe](../drambiguity/README.md):
DA-1, DA-2, DA-4, DA-5, DA-12, DA-13, DA-15, DA-16, DA-17, and DA-18.
`cases.json` holds the commands. `reference-results.json` holds the pinned JVM observations.
The test `tests/dramb_gaps.rs` checks only the implemented groups. The other groups are open work.

| Gap | Case prefix | Status |
| --- | --- | --- |
| DA-5 `@experimental` tag | `tag-` | Implemented. The JVM interpreter stores the tag and does not interpret it. |
| DA-12 `Node::unsetRec` | `unset-` | Implemented. `Prelude.unsetRec(x)` visits node children and container elements. The named forms in `Node.rsc` are visits, so they also visit the remaining keyword parameter values. |
| DA-16 `arbInt`, `arbBool` | `rand-` | Implemented. `util::Math.arbInt` uses `nextInt(limit.intValue())`. Limits outside the int range and limits below 1 throw `Java(...)`. |
| DA-1 anti-patterns | `anti-` | Implemented in 1cdeaa6. The JVM does not implement anti-patterns inside set patterns (`NotYetImplemented`); that case is not in the fixture. `Statement.Switch` returns `nothing()`, and a function declaration shows only the declared function, as on the JVM. |
| DA-2 date printing | `dt-` | Implemented in `src/datetime_format.rs`: `printDate`, `printTime`, and `printDateTime` with the ICU `SimpleDateFormat` letters `y M d E a H k K h m s S Z X z` and quoted text. `S` is a fraction of a second. Names are English; the runner sets `en-US` and the JVM uses its default locale. Not implemented: other letters such as `b`, weekday names before 1583 (ICU uses the Julian calendar), time letters in `printDate`, date letters in `printTime`, and the locale variants. These report UnsupportedOperation. |
| DA-4 grammar formatter | `fmt-` | Implemented. `elseif (c) s` parses as `else if (c) s`: the reference `ifThenElse` has no follow restriction on `else`, and `ifThen` ends with `() !>> "else"`. The `fmtg-` cases print a REPL grammar. They pass since DA-30. |
| DA-13 value order | `order-` | Implemented in `src/ordering.rs` from the `lessThanOrEqual*` methods of the Result classes: booleans, tuples, ordered sublists, subsets, submaps, nodes and constructors (name, arity, children, keyword parameters). Nested values of different kinds give `(false, false)`. Operands with static type `value` compare only comparable runtime types (`ValueResult`). `sort`, `min`, and `max` use the same order. List `sort` shuffles first on the JVM, so a sort of incomparable values has no fixed order. |
| DA-15 `firstAmbiguity` | `amb-` | Implemented. `ParseFunction.firstAmbiguity` parses without `allowAmbiguity` and with unlimited depth, and returns the `amb` cluster of the first `Ambiguous` exception. The cluster has no `src`. Reading `.src` on a parser tree without `src` gives the declared default `|unknown:///|`. |
| DA-17 type string conversion | `pretty-` | Implemented. String interpolation of a reified type value prints its type: `SymbolAdapter.toString` for syntax symbols (`E`, `"+"`, an empty string for layouts, `{E ","}*`) and the type name otherwise, with `map[K, V]` spaced as vallang prints it. Inside a container the value keeps its constructor form, as on the JVM. |
| DA-18 escaped constructor names | `esc-` | Implemented. The JVM text writer escapes constructor names that contain `-`, and the name `loc`. Keywords such as `data` and `start`, type names such as `int`, and keyword parameter names stay plain. |
| DA-20 nonterminal lub | `lub-` | Implemented. `NonTerminalType.lubWithAbstractData` gives `Tree` with the `Tree` datatype and `node` with another datatype or a node. |
| DA-21 library function hidden by a source function | `hide-` | Implemented. OverloadedFunction joins imported source and library declarations. When no source alternative accepts the arguments, the runtime calls the library function. Library exceptions propagate. |
| DA-22 reified `type` hidden by a source function | `hide-type` | Implemented. The same fallback calls the reified type constructor `type`. Its own static type errors propagate, as on the JVM. |
| DA-23 `takeOneFrom` and `takeFirstFrom` | `take-` | Implemented. `Prelude.takeOneFrom` removes a random element (lists keep the order of the others). `Set.rsc` `takeFirstFrom` takes the first element in iteration order. |
| DA-24 enumeration of node, constructor, and tuple children | `enum-` | Implemented. `EnumeratorResult` iterates shallowly: `NodeChildIterator` visits positional children and `TupleElementIterator` visits tuple fields, with element type `value`. A descendant pattern searches inside each child. Not implemented: the static `mayOccurIn` check of a plain pattern against a constructor subject. |
| DA-26 `type` with keyword parameters | `kwtype-` | Implemented. The `type` constructor checks only the static types `Symbol` and `map[Symbol,Production]`. Productions keep keyword parameters such as a declared `weight`. Known difference: a keyword parameter that an imported module adds to a library datatype is not readable at the REPL level. It is readable inside modules. The cases read it through a module function. |
| DA-27 `Set::toMap` and `Set::toMapUnique` | `setmap-` | Implemented. `Prelude.toMap(ISet)` collects a set per key. `toMapUnique` throws the catchable `MultipleKey(key, first, second)` for lists and sets. |
| DA-28 `ParseTree` extends `List` and `Type` | `ptx-` | Implemented. An import of `ParseTree` also shows the `List` and `Type` functions. The cases start a fresh session. Not implemented: the `Message` extension. |
| DA-30 grammar visibility | `vis-`, `fmtg-` | Implemented. A module grammar uses `Grammar.dependencies` (`Modules.fuse`): the module, its extends, its direct imports, the extends of those imports, and the imports of extended modules. The `vis-` cases check a module that imports a module that imports a syntax module. |
| DA-19 keyword arguments without a comma | `kwarg-` | Implemented. `KeywordArguments` has an optional comma after a comma, space, `(`, tab, or newline (`Rascal.rsc:439`). A function signature now shows keyword parameters as `type name= ...` (`NamedFunction.toString`). |
| DA-29 formatter of the grammar editor | `clist-` | Implemented. A formal type `&T*` or `KeywordArgument[&T]` resolves to a syntax type with a parameter. A parameter symbol accepts any nonterminal, and parameterized sorts compare by symbol equality (`NonTerminalType.isSubtypeOfNonTerminal`). Imported constructors that differ only in common keyword parameters are the same constructor. A concrete pattern can have list holes between list elements (`<GlA a> | <{GlA \"|\"}+ vs>`). The other elements match one by one, and each list hole takes a segment with the subject separators. A line break in a concrete fragment needs a `'` margin and gives one newline (`Import.java`, `newline`). A constructor is a default alternative (`ConstructorFunction`), so `Box NULL() = U([])` runs before the constructor `NULL()`. `List::zip2` has its two forms. A bound variable pattern uses `AbstractAppl.match`: layout and literal trees match anything. `==` on trees does not ignore layout. |
| DA-31 save and load | `iprint-`, `rtype-` | Implemented. `IO::iprintToString` uses the vallang `StandardTextWriter` in indent mode (tab size 2): a list, set, map, node, or constructor with more than one element puts each element on a new line when an element is a container, tuple, location, node, or ADT value. A set checks only its first element. A constructor has no line break before `)`. Node keyword parameters always start a line. Parse trees and reified types have external types and do not indent. `readTextValueString` reads `type(...)` for an expected `type[T]` as a reified type when the definitions declare `Symbol` and `Production` (`StandardTextReader.readConstructor`). Otherwise the result is a node, and the type check fails as on the JVM. A read value without a visible declaration takes keyword defaults from the declaration that is visible where the field is read. |
| DA-25 keyword `type` as a name | `kwname-` | Implemented. Rascal.rsc has only `reifiedType: "type" "(" symbol "," definitions ")"` for expressions and patterns. An unescaped `type` callee with another number of arguments, or with keyword arguments, is a syntax error. A declaration or a variable named `type` does not parse. The escaped name `\type` works. |
| Reified definitions of nested nonterminals | `rdefs-` | Implemented. `#N` for a nonterminal `N` has the whole grammar of the environment (`Expression.ReifyType`). In another type, such as `type[N]`, `list[N]`, or an ADT with a field of type `N`, each nonterminal adds only the rules it reaches (`NonTerminalType.addRulesForSort`). Only `prod` rules add the sorts of their symbols, so a sort that only a priority group uses is not added. `SymbolAdapter.isSort` removes labels, so a labeled sort such as `GlPri p` adds no rules. |

## Known differences

A case with `unsupported` is not a match. The JVM returns a value there, and this runtime reports
UnsupportedOperation on purpose. The test accepts that diagnostic and the dump mode labels the case `KNOWN-DIFF`.
Treat these cases as open work:

- `dt-bad-letter`: the ICU day period letter `b` (the JVM prints `"2024 PM"`).

A case with `nativeError` requires a JVM error as well. The test checks the kind of the runtime diagnostic only.
The cases of open gaps are outside the test.

Multi-rule grammar output depends on set order. The `fmt-grammar` case strips the leading `|` and sorts the lines.

To add a case, add its command to `cases.json`, run the reference, run `fill.py` to copy the JVM observations, and run the reference again.

```sh
python3 experiments/dramb-gaps/reference.py
python3 experiments/dramb-gaps/fill.py
cargo test --locked --release --test dramb_gaps
DRAMB_GAPS_DUMP=1 cargo test --locked --release --test dramb_gaps -- --nocapture
```

The dump mode prints every case, including the open groups.

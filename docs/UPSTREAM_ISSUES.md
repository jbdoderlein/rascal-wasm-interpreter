# Upstream issue candidates

Reference: Rascal `01991b1c25ea380044ce082eac799ac8ab44cccc`, vallang 1.1.2.
Run on: 2026-12-03.

This document lists JVM behavior that looks like a defect. Each entry has a small Rascal example,
the observed JVM output, the expected output, and the probable cause in the source.
Use it to prepare upstream issues or pull requests.

The Rust runtime copies most of these behaviors, so that its results match the JVM.
The "This runtime" line of each entry tells which ones it copies.
If an upstream fix is merged, update the pin, run the examples again, and change the runtime.

## Run the examples

The declarations are in [Issues.rsc](../experiments/upstream-issues/Issues.rsc).
The REPL commands are in [cases.json](../experiments/upstream-issues/cases.json).

```sh
python3 experiments/upstream-issues/reference.py
```

The runner writes the JVM observations to `experiments/upstream-issues/reference-results.json`.
Each example below starts after these REPL commands:

```rascal
import Issues;
import List;
import ParseTree;
import ValueIO;
import IO;
```

Older observations are in [REFERENCE_FINDINGS.md](REFERENCE_FINDINGS.md) (revision `92135ec`).

## Summary

| # | Area | Problem | Severity |
| --- | --- | --- | --- |
| 1 | Interpreter | `f != f` is `true` for a function | Wrong result |
| 2 | Interpreter | Equal overloaded functions have different hashes | Wrong result |
| 3 | Interpreter | Tuple field update checks the subtype in the wrong direction | Wrong error |
| 4 | Library | `shortestPathPair` does not find paths of 10,000 edges or more | Wrong result |
| 5 | Library | `upTill(-1)` depends on an internal cache | Nondeterministic |
| 6 | Interpreter | `@memo` with variable arguments stores a different key than it looks up | Cache miss |
| 7 | Reifier | Reified grammars do not follow priority groups | Incomplete value |
| 8 | Reifier | A labeled sort adds no rules to a reified grammar | Incomplete value |
| 9 | Types | A parameterized syntax formal never matches | Unusable feature |
| 10 | Types | A separated list does not match a `&T+` formal | Unusable feature |
| 11 | ValueIO | A reified type reads back only inside a constructor field | Inconsistent |
| 12 | Patterns | `type(_, _) := #int` does not match | Wrong result |
| 13 | vallang | `readTextValueString(#int, "1 2")` is `12` | Weak validation |
| 14 | vallang | `iprintToString` layout is inconsistent | Cosmetic |
| 15 | Grammar | `1+2*-3` is ambiguous | Usability |
| 16 | Salix | The client calls `err.text()` on any error | Secondary error |
| 19 | Interpreter | A string visit observes a suffix that starts inside an emoji | Wrong result |
| 20 | Interpreter | An inner regex group shifts a later named capture | Wrong result |
| 21 | Types | A source datatype and a built-in datatype with the same name match each other | Wrong result |
| 22 | IO | A rejected compressed write empties the existing file | Data loss |
| 23 | Interpreter | List comparison can use the same element twice | Wrong result |
| 24 | JSON | A source location loses its query and fragment when the authority is absent | Data loss |

## 1. Function inequality is always true

```rascal
int inc(int x) = x + 1;
inc == inc;   // true
inc != inc;   // observed: true, expected: false
```

- Cause: function results inherit `Result.nonEquals`, which returns `true`
  (`interpreter/result/Result.java:311`). `ValueResult` negates its equality instead.
  With a binding of type `value` that holds the function, `!=` returns `false`.
- Fix: implement `nonEquals` as the negation of `equals` for function results.
- This runtime: copies the JVM result.

## 2. Equal overloaded functions have different hashes

```rascal
int ov(int x) = 1;
int ov(str s) = 2;
bool ovEqual() { value f = ov; value g = ov; return f == g; }                // true
bool ovInList() { value f = ov; list[value] xs = [ov]; return f in xs; }    // true
bool ovInSet() { value f = ov; set[value] xs = {ov}; return f in xs; }      // observed: false
int ovMapLookup() = (ov: 1)[ov];                                             // observed: NoSuchKey
```

- Expected: `ovInSet()` is `true` and `ovMapLookup()` is `1`.
- Cause: `OverloadedFunction.equals` compares the alternatives
  (`interpreter/result/OverloadedFunction.java:481`), but the class has no `hashCode`.
  It uses the identity hash of `Object`. Each reference to `ov` makes a new wrapper,
  so hash-based sets and maps do not find an equal wrapper. Lists use `equals` only.
- Fix: add a `hashCode` that agrees with `equals` (for example, from the candidate lists).
  Note that `equals` compares the candidates without order, but Rascal `==` compares them in order.
- This runtime: `ovEqual()` is `true`. The membership tests and the map lookup report
  UnsupportedOperation, because collection equality of overloaded functions is not implemented.

## 3. Tuple field update checks the subtype in the wrong direction [PR sended]

```rascal
data Box = box(value v);
value tupleBroadField() { tuple[value v] p = <1>; return p[v=2]; }
value tupleBroadReplacement() { tuple[int v] p = <1>; value x = 2; return p[v=x]; }
value boxBroadField() { Box b = box(1); return b[v=2]; }

tupleBroadField();        // observed: UnexpectedType "Expected value, but got int"
tupleBroadReplacement();  // observed: <2>
boxBroadField();          // box(2)
```

- Expected: `tupleBroadField()` returns `<2>`, as the constructor update does.
  `tupleBroadReplacement()` puts a `value` into an `int` field; a static error is expected there.
- Cause: `TupleResult.fieldUpdate` checks `fieldType.isSubtypeOf(replacementType)`
  (`interpreter/result/TupleResult.java:151`). `ConstructorResult` checks
  `replacementType.isSubtypeOf(fieldType)` (`interpreter/result/ConstructorResult.java:289`).
- Fix: use the constructor direction in `TupleResult`.
- This runtime: copies the JVM results (cases with `referenceIssue: "reversed-tuple-update-subtype-check"`).

## 4. shortestPathPair does not find long paths

```rascal
import analysis::graphs::Graph;
list[int] chainPath(int n) = shortestPathPair({<i, i + 1> | i <- [0..n]}, 0, n);

size(chainPath(9999));    // 10000
size(chainPath(10000));   // observed: 0, expected: 10001
```

- Cause: `Prelude.shortestPathPair` starts every distance at `MAXDISTANCE = 10000`
  (`library/Prelude.java:821`). Relaxation requires a strictly smaller distance,
  so a node at distance 10,000 or more is never reached.
- Fix: use breadth-first search (all edges have weight one), or an unbounded initial distance.
- This runtime: copies the limit (`src/session/native_functions.rs`).

## 5. upTill with a negative count depends on a cache [PR Sended]

```rascal
// In a new session:
import List;
upTill(-1);   // []
upTill(5);    // [0,1,2,3,4]
upTill(-1);   // observed: Java("IndexOutOfBoundsException", "Length may not be smaller than 0.")
```

- Expected: the same result for the same argument. The documentation does not define
  negative counts, so either `[]` or a Rascal exception is acceptable.
- Cause: `Prelude.upTill` keeps a weak reference to the last list
  (`library/Prelude.java:1915`). The first call builds a list; a later call takes
  `sublist(0, n)` of the cached list. The result also depends on garbage collection.
- Fix: check `n < 0` before the cache is used.
- This runtime: reports UnsupportedOperation for a negative count. It does not copy the JVM.

## 6. Memoization with variable arguments uses two different keys

```rascal
int argCalls = 0;
@memo int memoVarargs(int xs...) { argCalls += 1; return argCalls; }
str memoSequence() = "<memoVarargs(1, 2)>:<memoVarargs([1, 2])>:<memoVarargs(1, 2)>:<argCalls>";

memoSequence();   // observed: "1:1:2:2"
```

- Expected: `"1:1:1:1"`. The calls `(1, 2)`, `([1, 2])`, and `(1, 2)` have the same packed argument.
- Cause: `RascalFunction.call` looks up the cache with the unpacked actual arguments
  (`interpreter/result/RascalFunction.java:266`), but stores the result under the packed
  varargs list (`RascalFunction.java:320`). The third call does not find the first result.
- Fix: use the same argument array for the lookup and the store.
- This runtime: copies the JVM sequence (see [the memo record](../experiments/memo/README.md)).

## 7. Reified grammars do not follow priority groups

```rascal
lexical Leaf = [0-9]+;
syntax Pri = Pri "*" Pri > Pri "+" Pri | Leaf;
list[str] defNames(type[value] t) = sort([ s.name | Symbol s <- t.definitions, s has name ]);

defNames(#list[Pri]);   // observed: ["Pri"], expected: ["Leaf","Pri"]
```

`#Pri` itself contains `Leaf`, because a nonterminal type takes the whole grammar
(`Expression.ReifyType`). Only nonterminals inside other types, such as `list[Pri]`
or `type[Pri]`, are affected.

- Cause: `NonTerminalType.addRulesForSort` adds the sorts of a rule's symbols only for
  default productions (`types/NonTerminalType.java:189`). A `priority` or `associativity`
  production is stored, but its alternatives are not visited.
- Fix: visit the alternatives of `priority`, `associativity`, and other composite productions.
- This runtime: copies the JVM result (`rdefs-` cases in [dramb-gaps](../experiments/dramb-gaps/README.md)).

## 8. A labeled sort adds no rules to a reified grammar

```rascal
syntax Top = Pri p;
syntax Top2 = Pri;

defNames(#list[Top]);    // observed: ["Top"], expected: ["Pri","Top"] (and "Leaf", see 7)
defNames(#list[Top2]);   // ["Pri","Top2"]
```

- Cause: `addRulesForSymbol` calls `SymbolAdapter.isSort`, which removes labels
  (`values/parsetrees/SymbolAdapter.java:127`). It then calls `addRulesForSort` with the
  labeled symbol `label("p", sort("Pri"))`, which is not a key of the grammar
  (`types/NonTerminalType.java:164`). `isLex` and `isKeyword` do not remove labels,
  so a labeled lexical takes the other branch and works.
- Fix: remove the label before `addRulesForSort`.
- This runtime: copies the JVM result.

## 9. A parameterized syntax formal never matches

```rascal
lexical Id = [a-z]+;
syntax Arg[&T] = Id name "=" &T e;
syntax Call = Id f "(" {Arg[Leaf] ","}+ args ")";
int argCount({Arg[&T] ","}+ args) = 1;

argCount(parse(#Call, "f(x=1,y=2)").args);   // observed: CallFailed, expected: 1
```

- Cause: `NonTerminalType.isSubtypeOfNonTerminal` compares parameterized sorts with
  `SymbolAdapter.isEqual` (end of the method in `types/NonTerminalType.java`).
  `Arg[Leaf]` is not equal to `Arg[&T]`, and the type parameter is never bound.
- Impact: `lang::rascal::format::Rascal` declares
  `Box toBox({KeywordArgument[&T] ","}+ args)`. That function can never be called.
- Fix: match the arguments of parameterized sorts, and bind type parameters, as for ADTs.
- This runtime: copies the JVM result.

## 10. A separated list does not match a &T+ formal

```rascal
syntax Bars = {Leaf "|"}+ items;
syntax Leaves = Leaf* items;
int plusList(&T+ lst) = 1;

plusList(parse(#Leaves, "1 2").items);   // 1
plusList(parse(#Bars, "1|2").items);     // observed: CallFailed
```

- Cause: `isSubtypeOfNonTerminal` compares one separator of each list: index 1 of a
  three-element separator list, else index 0. The source comment calls this a workaround
  for regular productions with wrong layout symbols. `&T+` has the layout separator only,
  and `{Leaf "|"}+` has `lit("|")` at index 1.
- Impact: `Tree2Box.toClusterBox` documents "does not work on separated lists, yet".
- Fix: define how a type parameter list formal relates to separated lists, then compare
  separator lists completely.
- This runtime: copies the JVM result.

An empty `Leaf*` list does not match `&T+` (`CallFailed`). A non-empty one does. This is
a dynamic check and is not reported as a defect.

## 11. A reified type reads back only inside a constructor field

```rascal
data Holder = holder(type[Tree] g);

readTextValueString(#Holder, iprintToString(holder(#Leaf))) == holder(#Leaf);   // true
readTextValueString(#type[Leaf], iprintToString(#Leaf));
// observed: IO("Expected type[Leaf], but got node")
```

- Expected: both reads succeed.
- Cause: vallang `StandardTextReader.readConstructor` looks up the `type` constructor in the
  type store. `readTextValueString` builds the store from the definitions of the requested type.
  `#Holder` brings in `Symbol` and `Production`; `#type[Leaf]` does not. Without them, the text
  `type(...)` becomes a node.
- Fix: always include the declarations of `Symbol`, `Production`, and `type` in the reader's store.
- This runtime: copies the JVM results (`rtype-` cases).

## 12. The reified type pattern does not match

```rascal
type(_, _) := #int;     // observed: false, expected: true
type(_, _) := #Leaf;    // observed: false
(bool () { value t = #int; return type(_, _) := t; })();   // observed: false
```

- Probable cause: `ReifiedTypePattern` uses a `NodePattern` with the uninstantiated constructor
  type `RascalValueFactory.Type_Reified` (`interpreter/matching/ReifiedTypePattern.java:38`).
  A reified value has an instantiated type such as `type[int]`. The comparison was not traced
  in a debugger.
- This runtime: gives `false` too.

## 13. The text reader accepts whitespace inside a number

```rascal
readTextValueString(#int, "1 2");   // observed: 12
```

- Expected: a parse error.
- Cause: vallang `StandardTextReader` wraps its input in `NoWhiteSpaceReader`, which skips all
  whitespace outside strings (`StandardTextReader.java:934`). Tokens such as numbers can then
  contain spaces.
- Fix: skip whitespace only between tokens.
- This runtime: copies the JVM result.

## 14. iprintToString layout is inconsistent [PR sended]

```rascal
iprintToString({[1], 2, 3});    // "{\n  [1],\n  3,\n  2\n}"
iprintToString({1, [2], 3});    // "{1,3,[2]}"
iprintToString("f"(1, k=2));    // "\"f\"(1,\n  k=2)"
iprintToString("f"(1, 2));      // "\"f\"(1,2)"
iprintToString(pair([1], 2));   // "pair(\n  [1],\n  2)"
iprintToString([[1], 2]);       // "[\n  [1],\n  2\n]"
```

Three layout rules of vallang `StandardTextWriter` disagree:

- A set decides from its first element only (`checkIndent(ISet)` returns in its first loop
  iteration). The layout of a set depends on its iteration order.
- Node keyword parameters always start a new line. `visitNode` calls `indent()` with the
  writer setting instead of the local decision.
- A constructor puts no line break before `)`. A list, set, and map do.

- Fix: check all set elements, use the local decision for keyword parameters, and choose one
  rule for the closing bracket.
- This runtime: copies the JVM layout rules (`iprint-` cases). Its set iteration order differs
  from the JVM (`{[1],2,3}` against `{[1],3,2}`), so the first-element rule can give another
  layout for the same set.

## 15. Unary minus after a binary operator is ambiguous

```rascal
1+2*-3;     // observed: Ambiguous code (internal error)
1+2*(-3);   // -5
```

- Cause: the postfix transitive closure operators (`+`, `*`) of the expression grammar overlap
  with the binary operators and unary minus.
- Fix: a grammar disambiguation. Choosing an arbitrary parse is not a correct fix.
- This runtime: reports the ambiguity too.

## 16. The Salix client calls err.text() on any error

Not a Rascal example. In `salix-core/src/main/rascal/salix/salix.js`, `serverError` calls
`err.text()` for every error. An ordinary JavaScript `Error` has no `text` method, so the
browser reports `err.text is not a function` after the original error. The initialization
chain also continues after its first error handler.

- Fix: distinguish a `Response` from an `Error`, and stop the chain after a failure.
- This runtime: keeps the client unchanged. The host reports its own diagnostic.

## 17. Type lattice property tests check only `#value`

Not a wrong result. A coverage gap in `lang/rascal/tests/basic/Types.rsc`.
Most lub and glb properties have `type[value]` parameters, for example
`glbReflectsSubtype(type[value] a, type[value] b)`. `ReifiedType.randomValue` reifies the
declared type argument, so each run receives `#value` for every such parameter.
Thus these tests check only `lub(#value,#value)` and `glb(#value,#value)`.
`lubNum(type[num] t, type[num] u)` checks only `lub(#num,#num)`.

- Fix: generate random reified types for a `type[T]` parameter, for example with the
  vallang `RandomTypesConfig`, and keep only the types that are subtypes of `T`.
- This runtime: copies the generator. `tests/stdlib_additions.rs` compares `lub`, `glb`,
  `comparable`, `equivalent`, and `intersects` with a JVM table for all 1521 pairs of 39 types
  (`tests/fixtures/type-lattice`).

A related representation difference, found with that table:

```rascal
data P[&T] = p(&T x) | q();
glb(#P[int], #P[str]);                          // type(adt("P",[]),())
glb(#P[int], #P[str]) == #P[void];              // false: #P[void] is adt("P",[void()])
equivalent(glb(#P[int], #P[str]), #P[void]);    // true
```

- Cause: `AbstractDataType.glbWithAbstractData` builds the type from the glb of the parameter
  tuples. `TypeFactory.tupleType` makes a tuple with a void field `void`, so the ADT gets
  the parameter tuple `void` and its symbol has no parameters.
- Fix: keep the parameters, for example `P[void]`, when the parameter glb has a void field.
- This runtime: copies the JVM result (`Type::glb` in `src/types.rs`).

## 18. Memory `copy` with `overwrite=true` fails after it copies [PR sended]

```rascal
writeFile(|memory://t/long|, "123456789");
writeFile(|memory://t/short|, "321");
copy(|memory://t/short|, |memory://t/long|, overwrite=true);  // IO("/long")
readFile(|memory://t/long|);                                  // "321"
```

- Cause: `MemoryResolver.copyFile` calls `replaceFile` when the target exists, but it has no
  `return` after that call. The next `addFile` throws `FileAlreadyExistsException`.
  `rename` and `move` within the `memory` scheme use the same copy, so they also fail when the
  target exists and `overwrite=true`.
- No upstream test copies to an existing memory file.
- Fix: return after `replaceFile`.
- This runtime: copies the JVM result (`copy_file` in `src/session/io_library.rs`).

## 19. String visits can start a suffix inside an emoji

```rascal
list[int] suffixSizes() {
  list[int] sizes = [];
  visit ("🌈") {
    case str suffix: sizes += [size(suffix)];
  }
  return sizes;
}
suffixSizes(); // Observed [1,1]. Expected [1].
```

- `TraversalEvaluator.traverseString` increments a UTF-16 index by one
  after each unchanged suffix. The second suffix starts at the low surrogate.
- The runtime supports scalar-safe regex rewrites. A visit that can observe an
  isolated surrogate reports `UnsupportedOperation`.
- Verified on the pinned JVM on 2026-12-22.

## 20. An inner regex group can shift a later named capture

```rascal
str capture() = (/<first:(a)>-<second:b>/ := "a-b") ? second : "";
capture(); // Observed "a". Expected "b".
```

- `RegExpLiteral.interpolate` omits anonymous groups in the last part of
  a named capture. `RegExpPatternValue.findMatch` then binds each name by
  its position in that incomplete list.
- The runtime follows the pinned binding order.
- Verified on the pinned JVM on 2026-12-22.

## 21. A local `Symbol` matches the built-in `Symbol`

```rascal
module CollisionLocal
data Symbol = mine();
Symbol make() = mine();
```

```rascal
module CollisionUse
import ParseTree;
import CollisionLocal;
tuple[bool,bool] crossMatch() {
  value local = CollisionLocal::make();
  value builtin = sort("S");
  return <ParseTree::Symbol _ := local, CollisionLocal::Symbol _ := builtin>;
}
```

- On the pinned JVM, `crossMatch()` returns `<true,true>`. It should
  return `<false,false>` if each qualified type identifies its own declaration.
- The runtime uses separate identities under D57. Both cross-matches fail.
- Verified on the pinned JVM on 2026-12-23.

## 22. A rejected compressed write empties the existing file

Use a fresh temporary directory for this example. Set `raw` to a new file
in that directory.

```rascal
import IO;
loc raw = |file:///tmp/rascal-compression-repro/backup|;
writeFile(raw, "keep me");
writeFile(raw[scheme="compressed+file"], "new text");
readFile(raw);
```

- The compressed write throws
  `IO("We could not detect the compression based on the extension.")`.
  The read returns `""`. The expected value is `"keep me"`.
- The same loss occurs with a file named `backup.zip`. In that case the
  write throws the archive format error.
- `CompressedStreamResolver.getOutputStream` opens the backing file before
  it calls `detectCompression`. `FileURIResolver.getOutputStream` opens the
  file in overwrite mode. Check the codec before opening the backing file.
- For session files, the Rust runtime checks the codec before it writes the
  encoded bytes. A rejected write leaves the old bytes available.
- Verified on the pinned JVM on 2026-12-23.

## 23. List comparison can use the same element twice

```rascal
[2, 2] <= [1, 2];
```

- The pinned JVM returns `true`. The expected result is `false`.
  The list on the right has only one occurrence of `2`.
- In `ListResult.lessThanOrEqualList`, the inner loop resumes at the index
  of the previous match. It must start after that index.
- The Rust runtime returns the same result as the pinned JVM.
- Verified on the pinned JVM on 2026-12-23.

## 24. A JSON location loses its query and fragment when the authority is absent

```rascal
import lang::json::IO;
parseJSON(#loc, "{\"scheme\":\"memory\",\"path\":\"/p\",\"query\":\"q=1\",\"fragment\":\"f\"}").uri;
```

- The pinned JVM returns `"memory:///p"`. The expected result is
  `"memory:///p?q=1#f"`.
- The location object format makes `authority` optional. Add
  `"authority":""` to the input and the JVM keeps both fields.
- In `JsonValueReader.sourceLocationObject`, the branch for an absent
  authority calls the location constructor without the query and fragment.
- The Rust runtime keeps both fields with or without an authority.
- Verified on the pinned JVM on 2026-12-23.

## Not reported

These behaviors looked strange at first but are consistent:

- `:=` on trees ignores layout and literals (`AbstractAppl.match`), but `==` does not.
- A function and a constructor with the same name: the function runs first, because a constructor
  is a default candidate. `Box NULL() = U([])` relies on it.
- A non-empty `*` list matches a `&T+` formal, and an empty one does not (dynamic check).
- `#N` for a nonterminal `N` contains the whole grammar of the environment (by design in
  `Expression.ReifyType`).

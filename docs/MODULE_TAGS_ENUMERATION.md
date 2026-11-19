# Module tags and Boolean enumeration

Implemented: 2026-11-09.
This increment runs the unchanged `salix::Node` source through the browser interpreter.
It uses the existing generalized parser, typed values, matcher, scope store, and collector.
It adds no browser event host or source loader.

## Module tags

Module headers and module declarations accept these inert tag names:

- `doc`
- `license`
- `contributor`
- `synopsis`
- `description`
- `exercise`
- `examples`

Brace text and bare tags are supported. Brace text permits nested braces, escaped braces, backslashes, and multiple lines.
Tags precede visibility modifiers.
The parser keeps the complete source and original positions. Tagged function syntax also contributes to callable collection equality.

```rascal
@license{Example license}
module Example

@doc{Add one to the argument.}
public int increment(int n)=n+1;
```

Tag validation occurs before module initialization.
An unsupported tag or invalid source blocks the command and preserves the last valid module group.
The usual module reload rules remain in effect.

Expression tags, execution tags such as `memo`, other tag names, tag reflection, and tagged REPL or local declarations remain unsupported.
Unsupported module tags produce an explicit diagnostic.
Expression tags do not execute their expressions in this subset.
The implementation does not discard an expression tag and continue execution.

The editor recognizes brace tag text as documentation.
The file name follows the declared module after its tags.
A word such as `module` inside documentation does not supply the file name.
Rust remains responsible for parsing and validating the module.

## Enumeration as an expression

Enumeration can occur inside Boolean expressions and conditional values.
The existing generator and matcher search supplies its alternatives.

```rascal
(int n <- [1,4]) && n==4;                   // true
(attr("class",_) <- attrs) ? "yes" : "no";
```

Conjunction searches later values and pattern alternatives when a condition fails.
List splits, set patterns, guards, and map key enumeration use the existing semantics.
Standalone enumeration values discard their local bindings.
Dependent expressions in one Boolean search can use the bindings from that search.
Interruption restores temporary scopes and retains completed writes.

The pinned `all` operator observes the final failed continuation.
Its results differ from conventional universal quantification in some cases:

```rascal
all((int n <- [1,2]) && n==2);  // true
all((int n <- [1,2]) && n==1);  // false
all((_ <- []));                // false
```

The implementation follows these recorded results.
Tuple and node-child enumeration remain explicitly unsupported.
Boolean equivalence with enumeration remains unsupported under the existing matching limit.

## Unchanged Salix source

[The original Node module](../salix-core/src/main/rascal/salix/Node.rsc) is supplied as a normal workspace source.
Its license, contributor, documentation tags, declarations, and function bodies remain unchanged.
The interpreter resolves its `List` import through the existing selected Rust bindings.

Checks execute class attribute merging, property and event partitioning, text and element HTML output, and `bareHtml`.
The latter removes properties, event handlers, and extra fields while it preserves the required HTML tree.
The checks also confirm that the original value remains unchanged.

Open `salix-core/src/main/rascal/salix/Node.rsc` in BetterRascal. Then submit:

```rascal
attrsOf([attr("class","a"),attr("class","b")]);
toHtml(hnode(txt(),contents="hello"));
```

The results are `("class":"a b")` and `"hello"`.
This module check does not establish complete Salix or Counter support.
Other framework modules still need additional source forms and library functions.

## Reference evidence

[The tag report](tasks/TAGS_REFERENCE.md) records 47 JVM command observations and 17 supplementary stored-value checks.
[The enumeration report](tasks/ENUMERATION_RUNTIME.md) records 29 JVM observations and the shared search implementation.
The coordinating contributor reviewed the reports and changes.

The common native and Wasm fixture contains 54 checks:

- 29 enumeration observations, including four errors with exact source positions.
- 13 explicit adaptations of inert function tag examples from local declarations to module declarations.
- Four checks of a tagged module fixture.
- Eight checks through the unchanged Salix Node source and an unchanged test wrapper.

The tagged module fixture removes two unsupported header tags from the reference fixture.
Its remaining declarations are unchanged.
[The adapter manifest](../experiments/module-tags/adapter.json) records these changes and the hash of the unchanged Salix source.
The adaptations are test inputs. They do not alter the Salix module or provide a product source filter.

Regenerate the fixture with `python3 experiments/module-tags/prepare-checks.py`.
Reproduce the JVM checks with `python3 experiments/reference/tags-run.py` and `python3 experiments/enumeration-runtime/run.py`.

Executed verification:

| Check | Result |
| --- | --- |
| Native tests with all features | 391 passed |
| Shared tag, enumeration, and Salix checks | 54 passed in native and Wasm |
| BetterRascal Wasm | 632 checks passed |
| Terminal Wasm | 1,351 checks passed |
| Chromium | 124 checks passed, with no page errors |
| LanguageExercise | 55 passed, 27 unsupported. All 82 native and Wasm outcomes match. |
| Formatting and Clippy with all features | Passed |
| JVM reference commands | 47 tag observations and 29 enumeration observations matched |
| Supplementary JVM tag checks | 17 passed |

Both browser interfaces contain the same default Wasm artifact, with 2,076,806 bytes.
The `browser-content` feature remains disabled in that build.
Both reference submodules remain unchanged.

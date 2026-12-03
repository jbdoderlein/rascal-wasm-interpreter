# Dr Ambiguity feasibility probe

Subject: `../drambiguity` at revision `8d481b1`, a Salix application that diagnoses grammar ambiguity.
First probe: 2026-11-27, runtime `a77ae15`. Second probe: 2026-11-30, runtime `6516f98`.
Both probes use a native release build with `browser-salix` and the standalone Wasm host.

## Method

The probe loads the unchanged Dr Ambiguity sources, the owned Salix pack in `libraries/salix`, and a `Main` module:

```rascal
syntax E = "e" | E "+" E;
App[Model] main() = drAmbiguity(#E, "e+e+e");
```

Each run reports the first failure. A scratch copy then bypasses that failure, and the next run continues.
The bypasses are probe changes only. They are not proposed fixes. The upstream sources are unchanged.
Workspace modules can shadow standard-library and Salix modules, so the probe can replace a module with a stub.
Each gap also has a reduced case. The reduced cases ran in this runtime only. They are not JVM comparisons.

## Result on 2026-12-03

The runtime needs no patch, and `probe.py` applies no source bypass.
The application starts, and the index page and `init` render.
Simplify, Generate and Commit run as on 2026-12-02.
The Format button (`formatGrammar`) now runs `lang::rascal::format::Rascal` and returns the formatted grammar.
Fixed since 2026-12-02: DA-29.
In Chromium, the [site example](../../examples/drambiguity/README.md) renders all four tabs, and Format and Commit work (`tests/drambiguity.cjs`).

## Result on 2026-12-02

The runtime needs no patch. `probe.py` applies one source bypass: DA-29 (the grammar editor imports `lang::rascal::format::Rascal`).
The application starts, and the index page and `init` render. The three main actions run natively on the unchanged source:

- Simplify (`simplifyAction()`): returns the input.
- Generate (`generateAction()`): adds a generated example.
- Commit (`commitAction()`): commits an edited grammar and parses `(e+e)+e` with it.

Fixed since 2026-11-30: DA-1, DA-2, DA-4, DA-5, DA-12, DA-13, DA-15, DA-16, DA-20, DA-21, DA-22, DA-23, DA-24, DA-26, DA-17, DA-18, DA-27, DA-28, DA-30, and DA-19 (DA-29 remains for the formatter of the grammar editor).
The browser views were not checked again on this date.

## Result on 2026-11-30

With nine bypasses, the application starts in Wasm and in Chromium. All four tabs render:

- Sentence: the verdict for `e+e+e` is correct ("ambiguous, and it has no nested ambiguity"). Stash works.
- Graphic: the tree renders. Labels show `type(sort("E"),())` (DA-17).
- Diagnosis: the rule, precedence (`e+(e+e)` against `(e+e)+e`), and word analysis render.
  Productions show as raw values, because the grammar formatter is stubbed (DA-4).
- Grammar: the text area shows the stubbed grammar text (DA-4). Commit fails at `takeOneFrom` (DA-23).

These actions stop the application: Simplify on the Sentence tab (DA-22) and Generate (DA-24).
The Start menu lists the Rascal grammar symbols too. This was a runtime gap (DA-30), not reference behavior.
An earlier version of this record called it correct. That statement was wrong.

Bypasses used: DA-1, DA-2, DA-4, DA-5, DA-12, DA-13, DA-19, DA-20, and DA-21.
DA-20 needs a runtime change. The probe applied it in a scratch worktree only.

## Gaps

"Fixed" means that the reduced case and the application path work in this runtime. It is not a JVM comparison.
"Language support" rows belong to the language support effort.
Cite the pinned reference behavior and add reduced JVM comparisons before each implementation, as AGENTS.md requires.

| ID | Failure | Location | Probe bypass | Status |
| --- | --- | --- | --- | --- |
| DA-1 | Anti-patterns such as `args: ![_]` and `args: ![]` are outside the supported syntax. | `Simplify.rsc:42,53,74` | Remove the anti-pattern. | Fixed by 1cdeaa6. See [dramb-gaps](../dramb-gaps/README.md). |
| DA-2 | `DateTime::printDateTime(dt, pattern)` has no Rust binding. `now()` works since `f608175`. | `DrAmbiguity.rsc:503` (Grammar tab history) | Print the value with `"<stamp>"`. | Fixed. See [dramb-gaps](../dramb-gaps/README.md). |
| DA-3 | `lang::rascal::grammar::definition::*` did not load. | `GrammarEditor`, `Regular`, `Util`, `GenerateTrees` | None now. | Fixed. Commit then stops at DA-23. |
| DA-4 | `lang::rascal::format::Grammar` did not load: `lang/rascal/format/Escape.rsc:170` uses `elseif (...)`. The reference `ifThenElse` has no follow restriction on `else`, so this is `else if (...)`. | `Util`, `Diagnose`, `DrAmbiguity` | Stub `symbol2rascal`, `topProd2rascal`, and `grammar2rascal`. | Fixed. See [dramb-gaps](../dramb-gaps/README.md). |
| DA-5 | The `@experimental` module tag is outside the supported inert tag subset. | stdlib `analysis/grammars/Dependency.rsc` | Remove the tag. | Fixed. See [dramb-gaps](../dramb-gaps/README.md). |
| DA-6 | `util::Reflective` did not load. | `DrAmbiguity.rsc` | None now. | Fixed. |
| DA-7 | `Grammar.rsc` uses `extend ParseTree`. The native ParseTree module could not be extended. | stdlib `Grammar.rsc` | None now. | Fixed. |
| DA-8 | A function could not have the name of a constructor (`model`, `focus`, `simplify`, and others). | Several modules | None now. | Fixed. |
| DA-9 | Runtime construction of Tree values and `t[src=...]` were not implemented. | `Util.completeLocs`, `Simplify`, `Brackets` | None now. | Fixed. |
| DA-10 | `#Model` reification failed. | `withSaveLoad(#Model, ...)` | None. | Fixed. Save and load work since DA-31 (`tests/drambiguity.cjs`). |
| DA-11 | `div` through `salix::HTML` and through `salix::lib::Bootstrap` failed. | `DrAmbiguity.rsc:346` | None now. | Fixed. |
| DA-12 | `Node::unset` and `unsetRec` are not declared. | `Util.delabel`, `Detection.clean` | Use the identity. | Fixed. See [dramb-gaps](../dramb-gaps/README.md). |
| DA-13 | `sort` of constructor values needs the general value order: "This collection order or sum requires integers or strings." | `DrAmbiguity.rsc:596`, `Diagnose.rsc:84,522` | Sort with a comparator on printed text. | Fixed. See [dramb-gaps](../dramb-gaps/README.md). |
| DA-14 | A tab click with `href="#"` replaced the application frame with the launcher page. | Content host | None. | Fixed in `browser/frame-bootstrap.js`. |
| DA-15 | `firstAmbiguity` is not declared. | `Detection.isAmbiguous` | None. | Fixed. See [dramb-gaps](../dramb-gaps/README.md). The Simplify action now runs. |
| DA-16 | `util::Math::arbInt` and `Boolean::arbBool` are not declared. | `Simplify`, `GenerateTrees` | None. | Fixed. See [dramb-gaps](../dramb-gaps/README.md). |
| DA-17 | `vis::Text::prettyTree` labels show `type(sort("E"),())`. The reference shows the type, for example `E`. | Graphic tab | None. | Fixed. See [dramb-gaps](../dramb-gaps/README.md). |
| DA-18 | The JVM displays constructor names such as `\iter-star-seps` with a backslash. This runtime does not. See the [ambiguity record](../ambiguity/README.md). | Value display | None. | Fixed. See [dramb-gaps](../dramb-gaps/README.md). |
| DA-19 | A keyword argument without a leading comma, such as `G(x, gs=1, op=I())` followed by `hs=0`, does not parse. The reference grammar has `OptionalComma` before keyword arguments (`lang/rascal/syntax/Rascal.rsc:439`). | stdlib `lang/rascal/format/Rascal.rsc:282` | Remove the `lang::rascal::format::Rascal` import. `formatGrammar` returns its input. | Fixed. See [dramb-gaps](../dramb-gaps/README.md). `lang::rascal::format::Rascal` then stops at DA-29. |
| DA-20 | The lub of a nonterminal type and `Tree` is `value`. Reference: `NonTerminalType.lubWithAbstractData` returns `Tree` (and `node` for another ADT). Effect: `appl(p, t.args)` fails with "Constructor appl expects list[Tree], but the argument has type list[value]". | `src/types.rs` `Type::lub`; `Util.completeLocs` | Scratch runtime patch with the reference rule. | Fixed. See [dramb-gaps](../dramb-gaps/README.md). |
| DA-21 | A source function in another imported module hides a native function with the same name. With `import Set; import salix::HTML;`, `size({1,2})` fails with "The arguments do not match a function alternative". `salix::HTML` declares `Attr size(int)`. | `Diagnose.rsc:20` | Shadow `salix::HTML` without `size`. | Fixed. See [dramb-gaps](../dramb-gaps/README.md). |
| DA-22 | Simplify failed with "The arguments do not match a function alternative" at `type(symbol(m.tree.val), ...)`. Cause: `salix::HTML` declares `Attr \type(str)`, which hid the reified type constructor `type`. | `DrAmbiguity.rsc:253` | None. | Fixed. See [dramb-gaps](../dramb-gaps/README.md). |
| DA-23 | `Set::takeOneFrom` is not declared. | stdlib `lang/rascal/grammar/definition/Modules.rsc:55` (Commit) | None. | Fixed. See [dramb-gaps](../dramb-gaps/README.md). |
| DA-24 | Descendant enumeration over constructor children, such as `{s | /lit(s) <- g}` with a `Grammar` value, fails: "Enumeration of tuple or node children is not supported yet." | stdlib `lang/rascal/grammar/definition/Literals.rsc:17` (Generate) | None. | Fixed. See [dramb-gaps](../dramb-gaps/README.md). Generate then stopped at DA-26, also fixed. |
| DA-25 | The parser accepts the keyword `type` as an unescaped function name, as in `type("x")`. The JVM rejects it with a parse error and requires `\type("x")`. | Parser | None. | Fixed. See [dramb-gaps](../dramb-gaps/README.md) (`kwname-`). |
| DA-26 | `type(gr.symbol, g.rules)` failed with "The type value has invalid fields". `terminationWeights` sets a `weight` keyword parameter on each production, and the runtime rejected constructor values with keyword parameters. | `GenerateTrees.rsc:109` (Generate) | None. | Fixed. See [dramb-gaps](../dramb-gaps/README.md). |
| DA-27 | `Set::toMap` and `Set::toMapUnique` were not declared. `GenerateTrees.randomTree` builds its production map with `toMap`. A `try` statement around it reported "Catching this native runtime failure is not supported yet". | `GenerateTrees.rsc:62` (Generate) | None. | Fixed. See [dramb-gaps](../dramb-gaps/README.md). The Generate action now runs. |
| DA-28 | `ParseTree.rsc` declares `extend List; extend Message; extend Type;`. An import of `ParseTree` did not show the `List` and `Type` functions. `Simplify.rsc` calls `index(args)` with only `ParseTree` imported. | `Simplify.rsc:31` | None. | Fixed for `List` and `Type`. `Message` is a source module here and is not extended. |
| DA-29 | `import lang::rascal::format::Rascal` failed, and then its formatter failed. Causes: syntax type parameters in formals (`&T*`, `KeywordArgument[&T]`); three `FormattingOptions` declarations with only common keyword parameters were refused as ambiguous; concrete list holes between list elements; `'` margins in concrete fragments; the function `Box NULL()` did not run before the constructor `NULL()`; `List::zip2` was missing; a bound variable pattern did not ignore layout in trees. | `GrammarEditor` (Format button) | None. | Fixed. See [dramb-gaps](../dramb-gaps/README.md). |
| DA-30 | A module grammar included syntax from modules that it reaches only through the imports of its imports. The reference `Modules.fuse` uses `Grammar.dependencies`: the module, its extends, its direct imports, the extends of those imports, and the imports of extended modules. In Dr Ambiguity, `#E` contained the whole Rascal grammar. | Module grammar | None. | Fixed. See [dramb-gaps](../dramb-gaps/README.md). |
| DA-31 | File > Save and Load stopped the application. `IO::iprintToString` was not declared. The text reader read the `type[Tree]` field of `Model` as a node. After a load, a keyword field with a default, such as `input`, was not available, because `salix::util::SaveLoad` does not import `Model`. The sandboxed frame blocked the download. | `salix::util::SaveLoad` | None. | Fixed. See [dramb-gaps](../dramb-gaps/README.md) (`iprint-`, `rtype-`). The frame has `allow-downloads` (D46). |

The page loads Bootstrap JavaScript, jQuery, and Popper from three CDNs. The tab and button clicks work in the sandboxed frame.

## Assessment

The Salix layer is ready for this application. The remaining blockers are in the Rascal runtime and its standard library:

- General language gaps: DA-1, DA-13, DA-19, DA-20, DA-21, DA-22, and DA-24. They affect many applications.
- Module metadata: DA-5.
- ParseTree functions: DA-15.
- Library availability: DA-2, DA-12, DA-16, and DA-23. Most are small native bindings.
- Grammar formatter: DA-4.
- Display differences: DA-17 and DA-18.

Suggested order: DA-20, DA-21 with DA-22, DA-1, DA-13, DA-5, DA-12, DA-16, DA-23, DA-24, DA-15, DA-2, DA-19, DA-4, DA-17, DA-18.
With DA-20 through DA-1 and DA-13, DA-5, and DA-12, the unchanged application starts and its views work.
Simplify and Generate also need DA-16 and DA-24. Commit also needs DA-23.

## Host fix

`browser/frame-bootstrap.js` keeps fragment-only link clicks in the application document.
It prevents the navigation after element handlers run, and scrolls to the target element when the fragment names one.
This matches a Salix page that the JVM serves, where `href="#"` does not load a page.
`tests/browser-counter.cjs` injects `href="#"` and `href="#target"` links, clicks them, and checks that the document, the element handler, and the counter remain.

## Reproduce

`probe.py` builds the workspace from `../drambiguity/src`, the non-demo Salix sources, and a `Main` module.
It applies the bypasses for the open gaps. Each bypass is a text edit tagged with its gap ID.
Use `--without DA-n` to run the original source for that gap. No gap has a bypass now.
Use `--main FILE` to replace the built-in `Main` module, for example with a module that imports
`analysis::grammars::dramb::GrammarEditor` and calls `formatGrammar` (the Format button).

```sh
cargo build --locked --release --features browser-salix --example workspace_probe
python3 experiments/drambiguity/probe.py 'main();' --content
python3 experiments/drambiguity/probe.py 'simplifyAction();'
python3 experiments/drambiguity/probe.py 'generateAction();'
python3 experiments/drambiguity/probe.py 'commitAction();'
```

The `--content` mode also requests `/` and `/DrAmbiguity/init`. `--main FILE` replaces the `Main` module.

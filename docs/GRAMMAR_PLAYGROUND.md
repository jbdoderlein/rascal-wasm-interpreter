# Grammar playground

Date: 2026-11-26. Status: the first version is implemented under [D29](DECISIONS.md#d29-grammar-playground-example).

## Purpose

The page shows a Rascal grammar, a program, and the parse tree of the program side by side.
The user requested a page similar to the [Langium playground](https://github.com/acherm/langium-playground).
The page is at `/examples/grammar/` on the runtime website. Its source is in `site/examples/grammar/`.

## Feasibility findings

These observations come from the native release build on 2026-11-26, before the page was written.
They use the same workspace API as the browser worker.

Supported behavior that the page uses:

- Grammar modules with `layout`, `lexical`, `keyword`, `start syntax`, production and field labels.
- Separated lists, optional symbols, `\` keyword exclusion, follow restrictions, and `$` line-end conditions.
- Priorities with `>`, grouped associativity, and `bracket`.
- `parse(#start[S], str, loc)` with a custom origin location.
- Parse errors with a source location. Ambiguity errors with the range of the ambiguous input.
- Pattern matching on `appl`, `prod`, and `regular` trees, `.src` locations, and string templates.

Initial limits and current status:

| Feature | Current result | Effect |
| --- | --- | --- |
| `implode` | The runtime supports selected conversions. | The page still needs an AST view under D29. |
| `parse(..., allowAmbiguity=true)` | Implemented on 2026-11-27 | The page shows `amb` clusters. See [parse forests](../experiments/ambiguity/README.md). |
| `catch Ambiguity(...)` | Implemented on 2026-11-27 | Not used by the page. |
| Module syntax errors | One general message | A user cannot tell a typing error from unsupported syntax. |
| Parse error message | Shows internal parser terms | The page shows only "Parse error" and the location. |

The first playground probe used the native runtime. The later
[`implode` checks](STANDARD_LIBRARY.md#parsetree) compare the runtime with the pinned JVM.

## Design

The page sends a workspace with these modules for each request:

- The grammar module from the left editor. Its source URI comes from its module name.
- `Playground.rsc`. The page adds an import of the grammar module and a `run` function.
- `PlaygroundTokens.rsc`. It computes the color categories of a tree.
- `PlaygroundRascal.rsc`. It parses the grammar text with the official Rascal grammar.
  It is a separate module, because the Rascal grammar and a user grammar can declare the same nonterminals.

The `run` function parses the program with `#start[S]` and the origin `|playground:///program|`.
It prints `{"tree": node, "tokens": [...]}` with `println`. The page reads the JSON from the `output` field.
After the program parse, a second request with `PlaygroundRascal` as the active module prints the grammar tokens.
An unchanged module keeps its loaded scope. A changed module reloads.

### Editors and colors

D30 selects CodeMirror 6 and parse-tree colors.
`tools/playground-editor/` builds `codemirror.js` with the CodeMirror versions of the BetterRascal lock file:

```sh
npm ci --prefix tools/playground-editor --ignore-scripts
npm run build --prefix tools/playground-editor
```

The site build copies the committed bundle. It does not run npm.

`PlaygroundTokens.rsc` follows `SemanticTokenizer.java` in rascal-lsp at revision `90af8b8e9`:

- A production `@category` tag sets the category of its tree.
- A tree without its own category inherits the category of its parent.
- A literal with only identifier characters or `-` is a keyword when no parent category applies.
- For the grammar panel only, labeled `Literal` productions get the `number`, `string`, or `regexp` category.

A token is `[offset, length, category]` in code points. An inner token takes precedence over an outer token.
The page maps TreeAdapter and TextMate category names to LSP token types with the rascal-lsp tables.
Category names are not case-sensitive. Other names become style classes without a defined color.
Colors move with edits until the next analysis replaces them.
A grammar that the official Rascal grammar rejects keeps its previous colors.
The examples use `@category="comment"` and `@category="number"` to show this mechanism.

The start symbol list contains each `start syntax` name in the grammar text.
A grammar without a start nonterminal gets an explanation. The page does not parse the program.

### JSON node format

Each node has a `kind`: `node`, `list`, `lexical`, `literal`, `layout`, `char`, `amb`, or `other`.
An `amb` node is an ambiguity cluster. Its children are the alternatives.
Optional members are `sort`, `label`, `field`, `text`, `at`, and `children`.
`at` contains the offset and length in Unicode code points.
Literal trees and the alternatives of list clusters have no source location.
The page places each such node after its previous sibling. Each cluster alternative starts at its cluster.
The page converts code points to UTF-16 positions before it highlights text.

### Analysis cycle

An edit starts an analysis after 250 ms.
One analysis runs at a time. A newer edit interrupts the active analysis and starts again.
A program parse stops after 5 seconds. The Interrupt button stops it at once.
A grammar color request stops after 20 seconds, because the first request loads the official Rascal grammar.
Native measurement: that load takes about 0.7 seconds. Each later grammar parse takes about 30 ms.
Interruption keeps the session, as in other runtime requests.

### Display

Errors show below the panel that contains their source location.
The page marks the error range in the grammar or program editor.
After an error, the last tree remains visible and dimmed.
Hovering over a tree row highlights its text in the program. Clicking a leaf row selects that text.
The program cursor marks the deepest tree row that contains it.
Literal and layout rows can be shown or hidden.

The program parse uses `allowAmbiguity=true` with the default `maxAmbDepth` of 2.
An ambiguous program is not an error. The status shows "ambiguous", and a warning counts the clusters.
The page underlines each cluster in the program. The tree shows each alternative with its number.
Colors use the first alternative of each cluster, as `SemanticTokenizer.collectAmb` does.

## Limits

- Colors appear only after a successful parse. A program with a parse error keeps its previous colors.
- The page has no share links and does not save edits.
- The start symbol detection uses text matching. It can read a commented declaration.
- Parameterized start nonterminals are not detected.
- Clusters deeper than `maxAmbDepth` 2 show one alternative only, as in the reference.
- The page does not yet explain the cause of an ambiguity. The Dr Ambiguity diagnosis rules are a candidate.

## Checks

```sh
python3 scripts/build-site.py
node tests/grammar-playground.cjs
node tests/grammar-playground.cjs --firefox
```

On 2026-11-26, the check passed in Chromium and Firefox, after the D30 editor change.
The check covers the three examples, tree options, program and grammar colors, keyboard input,
hover with non-ASCII text, cursor tracking, parse and grammar errors,
ambiguity, a missing start nonterminal, rapid edits, mobile width, and navigation from the home page.
On 2026-11-27, the check passed again in Chromium and Firefox with expression and list clusters.
The existing `tests/site.cjs` check passed in Chromium after the menu change.
The Pages workflow runs both checks in Chromium.
No Rust code changed. No native or Wasm interpreter checks were required.

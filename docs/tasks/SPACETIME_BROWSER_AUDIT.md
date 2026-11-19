# SpaceTime QL browser audit

Date: 2026-11-16. Status: source audit only. No implementation approval is recorded here.

Current status: this is the historical 2026-11-16 audit.
See [the current dependency report](../SPACETIME_DEPENDENCIES.md) for implemented features and measured failures.

## Result

The existing Content callback boundary is suitable for the first QL SpaceTime application.
The current Counter DOM adapter is insufficient.
The unchanged initial view requires a Cytoscape alien widget, generated JavaScript, and a stylesheet.
Thus, additional HTML elements and input decoders alone cannot satisfy this target.
A trusted widget and asset design needs user confirmation before implementation.
This design can retain the existing Content transport and isolated frame.

Image save/load is a separate feature. It does not cause the widget requirement.
However, the unchanged initial view reads the image directory before the user selects Save or Load.
Do not silently remove these controls, omit the trace, or return empty filesystem results as an approximation.

## Scope and source state

Only this report is writable: `docs/tasks/SPACETIME_BROWSER_AUDIT.md`.
Native execution, JVM checks, parser support, and runtime changes remain with the coordinating contributor.

Inspected source revisions:

- SpaceTime: `68c141d7da1bb8d651af686851cc53a5950ecbbf`.
- Pinned Salix: `3a803dfd11ede584201f43a741a9ef56b62da5c2`.
- Current interpreter browser files, including untracked files in the shared worktree.

The interpreter worktree contains staged submodules and many untracked project files.
SpaceTime contains untracked `demo/polyglot/` and `meta/Polyglot.rsc` files.
This audit does not change those files or submodule revisions.
The repository search found no `AGENTS.md` inside SpaceTime.

Read inputs include `AGENTS.md`, `docs/PLAN.md`, `docs/DECISIONS.md`, and the relevant Salix sections of `docs/DISCOVERY.md`.
The current D18 status takes precedence over older discovery paragraphs that describe a proposed host.
[D18](../DECISIONS.md:441) confirms Counter, Content callbacks, an opaque iframe, and a bundled bootstrap.
It does not approve application scripts, external assets, or alien widgets.
The [host specification](../INTERACTIVE_CONTENT.md) explicitly defers these features.

## Actual application path

1. [`Env.rsc:97`](../../../spacetime/src/main/rascal/spacetime/demo/ql/Env.rsc:97) defines `QLSpaceTimeApp()`.
   It calls `spacetime("QL", example(), spaceTimeContract, staticRoot, imageDir=...)`.
   The contract uses QL `init`, `update`, `myView`, and the QL comparison view at lines 85–95.
2. [`Base.rsc:23`](../../../spacetime/src/main/rascal/spacetime/demo/ql/Base.rsc:23) reads and parses `ql/tax.myql`.
   [`Demo.rsc:7`](../../../spacetime/src/main/rascal/spacetime/demo/Demo.rsc:7) supplies the project locations for data and static files.
   Module sources alone do not supply this program file or resolve these locations.
3. [`spacetime/App.rsc:32`](../../../spacetime/src/main/rascal/spacetime/App.rsc:32) constructs `webApp(makeApp(...), static)`.
   `withIndex` wraps `STView` with `/spacetime/spacetime.css` and `/spacetime/layout.js`.
   `wrapSubs` maps the DSL subscriptions while the application runs, and returns none while paused, at lines 12–16.
4. [`VM.rsc:501`](../../../spacetime/src/main/rascal/spacetime/VM.rsc:501) initializes one trace and selects state 0.
   It sets `paused=false`, `draft=nothing()`, empty status, and `stateEditor=false`.
   The initial image name is `session.img`. The selected image name is empty.
5. [`View.rsc:35`](../../../spacetime/src/main/rascal/spacetime/view/View.rsc:35) renders the header, image controls, application panel, source panel, and trace panel.
   The application panel maps QL messages through `subMessage` initially, at lines 33 and 125–129.
   The source panel calls the contract editor at lines 150–165.
   The trace panel calls `lcyto` unconditionally at lines 199–213.
6. [`ql/App.rsc:85`](../../../spacetime/src/main/rascal/spacetime/demo/ql/App.rsc:85) renders the questionnaire as a table.
   Each editable answer uses `fieldHole` with a partial `updateQuestion` function.
   [`Contract.rsc:38`](../../../spacetime/src/main/rascal/spacetime/core/Contract.rsc:38) defaults to a plain textarea editor.
   No Monaco, CodeMirror, or other editor library is required by this QL contract.
7. [`salix/App.rsc:87`](../../salix-core/src/main/rascal/salix/App.rsc:87) renders bare HTML during boot.
   Begin restores properties, handlers, and extra data through a patch at lines 102–104.
   [`Node.rsc:47`](../../salix-core/src/main/rascal/salix/Node.rsc:47) removes properties, events, and extra data from bare elements.
   Thus, successful HTML installation alone does not establish a working initial view.

`QLSpaceTimeApp()` is one SpaceTime level around QL.
It does not call the nested `QLSpaceTime2App()` entry point at [`Env.rsc:101`](../../../spacetime/src/main/rascal/spacetime/demo/ql/Env.rsc:101).
Importing `ControlMeta` does not make its nested view part of this initial render.

## Minimum HTML, attributes, properties, and events

The following inventory separates the initial DOM from later interaction.
“Initial” includes disabled controls and the begin patch, even when the control's action is deferred.

| Area | Minimum requirement | Source |
| --- | --- | --- |
| Panel structure | `div`, `h1`, `h2`, `span`, `button`, text nodes | `View.rsc:35–138`, `182–215` |
| Initial image controls | `input`, `select`, `option`, text input type, `selected`, `disabled`, value property, change events | `View.rsc:40–49` |
| Initial QL questionnaire | `table`, `thead`, `tbody`, `tr`, `th`, `td`, checkbox inputs, checked property, click handlers | `ql/App.rsc:85–105`, `SalixHole.rsc:47–48` |
| Initial source editor | `textarea`, class, `spellcheck="false"`, value property, input event | `Contract.rsc:41–49`, `View.rsc:164` |
| Layout controls | `data-st-toggle`, `data-st-gutter`, class, title. The layout script writes `aria-expanded` and inline flex sizes | `View.rsc:18–23`, `layout.js:19–65` |
| Presentation | `style` attribute for the QL table and graph dimensions. Existing `id`, `class`, `title`, and `disabled` support remains necessary | `ql/App.rsc:86`, `Cyto.rsc:268–271` |
| QL after an answer | Number inputs with value properties and input events. String inputs use the same string decoder when code introduces string questions | `SalixHole.rsc:31–40`, `tax.myql:12–18` |
| Comparison after migration | Third table column, gray cell styles, and `p` for old values. Read-only aligned textareas use `readonly` | `Env.rsc:8–51`, `SalixHole.rsc:23–24`, `Contract.rsc:45–46` |
| Model editor after selection | Another textarea and ordinary buttons. No additional decoder family | `View.rsc:111–123` |

All SpaceTime paths in this table start at `../spacetime/src/main/rascal/spacetime/` relative to the interpreter root.
The table's short filenames refer to the linked files above or below.

The exact initial tax form contains three Boolean questions.
Its integer questions become visible when `hasoldHouse` is true.
See [`tax.myql:1`](../../../spacetime/src/main/rascal/spacetime/demo/ql/tax.myql:1) and [`Hole.rsc:57`](../../../spacetime/src/main/rascal/spacetime/lib/holes/Hole.rsc:57).
Default Boolean values are false. Thus, number inputs are unnecessary for the first frame but necessary for normal questionnaire interaction.

Property assignment is necessary. Setting HTML attributes alone does not restore the initial editor or checkbox state.
[`HTML.rsc:166`](../../salix-core/src/main/rascal/salix/HTML.rsc:166) makes `value` a property.
[`SalixHole.rsc:47`](../../../spacetime/src/main/rascal/spacetime/lib/holes/SalixHole.rsc:47) supplies checked values as `"true"` or `""`.
The pinned client assigns these strings to DOM properties at [`salix.js:641`](../../salix-core/src/main/rascal/salix/salix.js:641).
Do not interpret the empty checked string as a present Boolean attribute.

The ordinary DOM increment needs property construction plus `setProp` and `removeProp` validation and application.
[`Diff.rsc:140`](../../salix-core/src/main/rascal/salix/Diff.rsc:140) emits these edits for property changes.
Its active child diff uses existing replace, append, and remove forms at lines 156–195.
`insertNode` occurs in commented code. This source path does not establish a need for that edit.

### Decoders and mapped handlers

- `click` plus `succeed` sends `{type:"nothing", id, maps?}` for buttons and Boolean answers.
  Boolean fields compute the next answer in Rascal. They do not use `targetChecked`.
  See [`SalixHole.rsc:43`](../../../spacetime/src/main/rascal/spacetime/lib/holes/SalixHole.rsc:43).
- `input` and `change` plus `targetValue` send `{type:"string", value, id, maps?}`.
  These cover the source editor, image name, image selection, and integer or string QL answers.
  Numeric answers remain strings and use Rascal conversion.
  See [`HTML.rsc:310`](../../salix-core/src/main/rascal/salix/HTML.rsc:310) and [`salix.js:219`](../../salix-core/src/main/rascal/salix/salix.js:219).
- The graph uses `targetValue` with a synthetic `{target:{value:nodeId}}` event.
  `nodeClick` names the Rascal handler description. Cytoscape uses its own click listener and calls `$salix.send`.
  It does not depend on a browser DOM event named `nodeClick`.
  See [`Cyto.rsc:13`](../../../spacetime/src/main/rascal/spacetime/view/Cyto.rsc:13) and lines 205–215.
- Nonempty mapper lists are required for QL answers in the initial view.
  Forward mapper IDs in their existing order, as the semicolon-separated `maps` string.
  Keep mapping in Rascal. See [`Core.rsc:360`](../../salix-core/src/main/rascal/salix/Core.rsc:360), lines 365–370, and lines 465–486.
  Later snapshots use `snapshotMessage`, rather than `subMessage`, through [`View.rsc:33`](../../../spacetime/src/main/rascal/spacetime/view/View.rsc:33).

No `targetInt`, `targetReal`, `targetChecked`, keyboard decoder, form submission, or SVG decoder is required by this QL path.
This statement does not cover other SpaceTime demos.

Preserve queued-input behavior when extending the adapter.
The pinned client captures decoded event data when the event occurs.
It decodes again with the current handler when a queued handler becomes stale.
It also prevents an older value patch from overwriting newer queued input.
See [`salix.js:500`](../../salix-core/src/main/rascal/salix/salix.js:500), lines 550–555, and lines 641–648.
The current Counter queue stores no input value because all its events decode to `nothing`.
See [`frame-bootstrap.js:80`](../../browser/frame-bootstrap.js:80) and lines 157–171.

## Mandatory graph widget and assets

[`Cyto.rsc:267`](../../../spacetime/src/main/rascal/spacetime/view/Cyto.rsc:267) creates an alien `div` with an ID and an inline `onclick` initializer.
Its children contain these assets:

1. A remote script: `https://cdn.jsdelivr.net/npm/cytoscape@3.23.0/dist/cytoscape.umd.js`.
2. A generated inline script from `lcytoScript(name,event)`.
3. A `cyto_<name>` container with width, height, and minimum height styles.

[`Cyto.rsc:15`](../../../spacetime/src/main/rascal/spacetime/view/Cyto.rsc:15) initializes Cytoscape and registers its patch function with `$salix.registerAlien`.
The generated patch function maintains graph state at lines 160–225.
It applies `setExtra` edits, reconstructs elements, applies styles, selects the current node, and runs the preset layout.
Its data keys are:

`graph`, `nodes`, `cystyle`, `nodeclasses`, `positions`, `labels`, `boxes`, `parents`, `highlight`, and `handler`.

The `handler` extra is serialized JSON text. Parse and validate it as data in any future trusted adapter.
The other extras contain relation arrays, node IDs, styles, labels, positions, and compound-box data.
See [`Cyto.rsc:253`](../../../spacetime/src/main/rascal/spacetime/view/Cyto.rsc:253).
The widget updates its handler through extra data because Salix does not apply ordinary child patches inside an alien.

Even an initial trace without edges needs this widget.
`STView` supplies state 0 through the `nodes` set and supplies its highlight at [`View.rsc:200`](../../../spacetime/src/main/rascal/spacetime/view/View.rsc:200).
The begin patch restores graph extras removed by `bareHtml`.
The original browser initializes aliens before init at [`salix.js:339`](../../salix-core/src/main/rascal/salix/salix.js:339).
It directs alien patches to the registered patch function at lines 699–707.

Asset classification:

| Asset | Initial requirement | Later or optional use |
| --- | --- | --- |
| `spacetime.css` | Required for the intended panel layout and a sized trace region | Comparison and model-editor styles use the same file |
| Cytoscape 3.23.0 | Required to render the unchanged trace widget | Graph selection, branches, and compound step boxes |
| Generated graph script and initializer | Required by the unchanged widget startup contract | Patch updates and graph events |
| `layout.js` | Included in the initial head, but does not compute the initial model or graph | Collapse, drag resize, double-click reset, and resize notification |
| `meta.css` | Not requested by `QLSpaceTimeApp()` | Nested SpaceTime through `QLSpaceTime2App()` |
| `tax.myql` | Required input data before the first render | Edited source then resides in the application model |
| Session `.img` files | Not required to create a new session | Explicit save/load |

[`spacetime.css:23`](../../../spacetime/src/main/rascal/spacetime/spacetime.css:23) defines the full-height flex layout.
Graph sizing also depends on lines 195–196.
[`layout.js:19`](../../../spacetime/src/main/rascal/spacetime/layout.js:19) handles collapse locally.
Lines 29–65 handle resizing and dispatch window resize events.
These local listeners are not Salix subscriptions and do not need new Rascal messages.
Deferring these interactions requires an explicit scope agreement if the delivered UI retains inactive layout controls.

For a nested meta target, [`ControlMeta.rsc:89`](../../../spacetime/src/main/rascal/spacetime/meta/ControlMeta.rsc:89) adds `meta.css`.
[`Meta.rsc:31`](../../../spacetime/src/main/rascal/spacetime/meta/Meta.rsc:31) renders another `STView` at level 1.
It needs multiple widget instances, nested mapper lists, and distinct trace IDs.
It does not remove the initial widget requirement or introduce a required editor framework.

## Commands, subscriptions, and image IO

No nonempty browser command or subscription list is apparent in the inspected whole-evaluation QL path.
This is a source conclusion, not an executed payload observation.
QL `init` and `update` compute models without `do` or `send`, at [`ql/App.rsc:21`](../../../spacetime/src/main/rascal/spacetime/demo/ql/App.rsc:21) and lines 78–82.
`spacetime` defaults DSL subscriptions to `[]` at [`App.rsc:29`](../../../spacetime/src/main/rascal/spacetime/App.rsc:29).
`wrapModel` and `STUpdate` can forward commands from a DSL, but this QL implementation supplies none.
See [`VM.rsc:490`](../../../spacetime/src/main/rascal/spacetime/VM.rsc:490) and lines 501–514.

The widget scripts are not `Cmd` values. The layout listeners are not `Sub` values.
Thus, empty commands and subscriptions do not imply that the initial document needs no JavaScript.
Small-step QL and timed demos are separate targets. Do not infer their requirements from this result.

Image actions use Rascal IO directly, not upload/download browser commands.
[`VM.rsc:451`](../../../spacetime/src/main/rascal/spacetime/VM.rsc:451) uses directory creation and `writeBinaryValueFile`.
Lines 465–485 use `readBinaryValueFile` and replace the stored trace.
These are saved interpreter sessions, not rendered pictures or PNG files.

The initial header always calls `savedImages(model.imageDir)` at [`View.rsc:45`](../../../spacetime/src/main/rascal/spacetime/view/View.rsc:45).
[`View.rsc:243`](../../../spacetime/src/main/rascal/spacetime/view/View.rsc:243) calls `getFileLength` for listed images.
Line 248 calls `exists`, `listEntries`, and `isFile`.
The inspected tracked image folder contains `.gitignore` only. The function filters that filename.
This does not establish browser filesystem support or authorize a fabricated empty directory.
The coordinator must resolve initial location reads separately from optional binary save/load.

## Comparison with Counter and approval boundary

| Existing behavior | QL SpaceTime gap |
| --- | --- |
| Body-only installation with a restricted element list | Add tables and form controls. The initial image text input already violates the current tag list |
| Only `type="button"` | Add text, checkbox, and number input types |
| Click and `succeed` only | Add input/change with `targetValue` and nonempty mapper lists |
| Reject every property and extra field | Support value/checked properties, property edits, and a separately approved graph-extra schema |
| Reject `salix-alien` | Define trusted widget creation, patching, event dispatch, and destruction |
| Ignore application head content | Supply approved styles and trusted widget code through an explicit asset design |
| Nonce bootstrap only, no style or network access | Current CSP blocks SpaceTime styles and the remote Cytoscape script |
| Empty commands and subscriptions only | This restriction can remain for the inspected whole-evaluation QL path, pending payload checks |

Counter restrictions are explicit in [`frame-bootstrap.js:20`](../../browser/frame-bootstrap.js:20), lines 30–52, and lines 146–153.
The body installer ignores the head at lines 130–144.
[`content-host.js:144`](../../browser/content-host.js:144) sets `style-src 'none'` and `connect-src 'none'`.
It authorizes only the bootstrap script nonce.
Adding `script`, `src`, `onclick`, and `style` to DOM lists cannot satisfy this CSP or establish trusted code ownership.

The callback routes already match this application.
[`salix/App.rsc:133`](../../salix-core/src/main/rascal/salix/App.rsc:133) returns dynamic Content and handles `/`, `/QL/init`, and `/QL/msg`.
[`content-host.js:149`](../../browser/content-host.js:149) uses the same startup sequence.
Its event operation sends JSON text through the same callback at lines 76–85.
No evidence here requires a second Rust patch encoding, a new collector, or direct `SalixApp.rr` hosting.

However, asset requests currently return `fileResponse` through [`salix/App.rsc:155`](../../salix-core/src/main/rascal/salix/App.rsc:155).
The current host contract rejects file responses.
Therefore, accepting the asset URLs also requires an explicit resolution and delivery design.

Proposed decision for coordinator review, not an approved implementation:

1. Retain the D18 Content handle, worker serialization, callback routes, iframe, and lifetime rules.
2. Specify one trusted graph widget and its permitted data schema.
3. Specify ownership and delivery of Cytoscape, graph code, CSS, and optional layout code.
4. Specify CSP changes, widget initialization order, replacement, disposal, and late-event rejection.
5. Confirm whether application-generated scripts remain forbidden through a bundled widget adaptation.
   Otherwise, request explicit approval for a different application-script trust model.
6. Confirm the initial image-read policy and the deferred image actions.

A bundled adapter for the existing graph data is one possible design.
Execution of the original generated scripts is another design with different trust requirements.
This audit selects neither design.
Both exceed the Counter target approved under D18.
Obtain confirmation before dependent implementation, as required by `AGENTS.md`.

## Checks and unresolved issues

Executed checks:

- Read source with `nl -ba`, `sed`, and `cat`.
- Searched entry points, handlers, assets, commands, subscriptions, and IO calls with `rg`.
- Inspected both worktrees with `git status --short`.
- Recorded SpaceTime and Salix revisions with `git rev-parse HEAD`.
- Reviewed the report's local source links and line references after writing it.

No application assets executed. No browser, remote web tool, server, build, JVM, or runtime test ran.
The report does not claim matching JVM/Wasm payloads, a rendered browser result, or a passing QL application.

Unresolved checks for the coordinator:

- Establish actual boot/init JSON values and handler identities after native/JVM prerequisites pass.
- Check input properties, checked coercion, mapped messages, rapid input, stale handlers, and value patch ordering.
- Check inert HTML parsing and table node indices against the supplied program and edited source.
- Check every graph-extra value against the existing JSON writer, including styles, arrays, integers, and the encoded handler string.
- Confirm packaging, license handling, offline delivery, and initialization order for trusted assets.
- Check graph resize, replacement, disposal, queued clicks, and multiple widgets if the target includes nested meta views.
- Resolve project locations, the initial program file, initial image directory reads, and optional binary image storage.
- Define the accepted first target explicitly: `QLSpaceTimeApp()` or nested `QLSpaceTime2App()`.

Changed file: `docs/tasks/SPACETIME_BROWSER_AUDIT.md` only.
Interface changes: none. Runtime, source projects, and references remain unchanged by this task.
The coordinating contributor must review this report before integration.

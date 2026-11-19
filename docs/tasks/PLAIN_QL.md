Implementation update, 2026-11-17: the selected plain QL app now runs in native Rust, Wasm, and Chromium.
See [the execution report](../../experiments/plain-ql/README.md).
The source audit below records the earlier preparation state.

# Plain QL source preparation

Date: 2026-11-16.
Status: source preparation and pinned JVM baseline are complete. Browser QL execution remains blocked.

The user authorized a minimal plain QL module and the removal of unnecessary imports and factory code.
The user confirmed D8 immutable grammar values with runtime imports.
The coordinator records D8. This task does not modify the decision record or implement grammar storage.

## Changed files and scope

Only these paths contain task changes:

- `examples/plain-ql/`: source preparation, three adapted modules, instructions, and a local output ignore rule.
- `experiments/plain-ql/`: JVM probe, cases, runner, browser probe, recorded evidence, and a build ignore rule.
- `docs/tasks/PLAIN_QL.md`: this report.

The reference checkouts, existing SpaceTime example, global scripts, runtime, and browser host remain outside this task.
The source preparation reads the sibling SpaceTime checkout. It does not write to that checkout.

## Source boundary

The reduced entry has no import of `spacetime::App`, Contract, or Demo.
No source module in the generated group imports or extends any `spacetime::` module.
The group excludes the SpaceTime VM, holes, trace, replay, view, graph widget, and image controls.
It retains the plain QL model, fixpoint evaluation, conditional visibility, computed questions, and input semantics.

The three adapted modules use the `plainql::` namespace.
`App.rsc` retains all functions before the old `plainContract` declaration.
Only imports, module names, the unused contract/factory section, and the file-based `example()` change.
`prepare.py --check` reconstructs the authorized adaptations from pinned source and checks exact equality.
The grammar retains all productions and restrictions.

The factory now calls the unchanged Salix functions directly:

```rascal
makeApp("QL",
  Model() { return init(f); },
  withIndex("QL", "QL", void(Model m) { myView(f, m); }),
  Model(Msg msg, Model m) { return update(msg, f, m); });
```

This follows the callbacks in the sibling `spacetime::App::plainApp` function.
It removes the contract indirection without changing QL function bodies.
See [the adapted entry](../../examples/plain-ql/modules/plainql/App.rsc) and
[the original wrapper](../../../spacetime/src/main/rascal/spacetime/App.rsc).

`example()` parses the original tax program from an inline string.
The executed check confirms identical yielded bytes.
This avoids a choice of interpreter IO bridge.
The unused static root in `webApp` does not supply filesystem or resource support.

## Executed checks

Command: `python3 experiments/plain-ql/run.py`.

| Check | Result |
| --- | --- |
| Source pins and adaptation equality | Pass |
| JVM observations | 26 successful observations |
| JVM source graph | Exactly the 15 collected source modules |
| SpaceTime dependencies | None |
| Inline program | Equal to the original tax file bytes |
| Boot and initialization | Content document and initial JSON obtained |
| Initial effects | Empty command and subscription lists |
| QL values | Initial values, conditional visibility, computed residue, and retained hidden values pass |
| QL input | Invalid integer retention, negative integer, boolean strings, and string input pass |
| Forward reference | Fixpoint evaluation produces the expected value |
| Native execution | Explicit UnsupportedSyntax at the module extension |
| Browser validator with JVM replies | Rejects TABLE and disposes the attachment |

The first native diagnostic is in `example:///plainql/App.rsc`, line 10, column 6, offset 165, length 1.
Its kind is `UnsupportedSyntax`. Its message reports an incomplete, invalid, or unsupported module.
The location is inside `extend plainql::Base;`.
See [the native result](../../experiments/plain-ql/native-results.json).
This is the first executed blocker. Later language requirements are source findings until execution reaches them.

No Wasm QL execution or DOM input cycle is claimed.
The checked QL updates call the original model functions inside the JVM.
They do not establish full equivalence for all QL programs.

## Input and browser requirements

These requirements come from the retained QL view and the pinned Salix sources.
They do not select or implement a new host architecture.

| Requirement | Reference evidence and current limit |
| --- | --- |
| Table markup | `myView` uses table, thead, tbody, tr, th, and td. The current frame rejects TABLE first. |
| Style and input attributes | The table has inline border styles. Inputs have checkbox, number, or text types. The frame permits only button type. |
| Properties | Boolean fields use string `checked` values `"true"` or `""`. Integer and string fields use the `value` property. The frame rejects node properties and setProp. |
| Boolean events | `field(boolean, ...)` installs click with `succeed(updateQuestion(q, "<!v>"))`. The message contains type `nothing` and a handler ID. It does not use targetChecked. |
| Integer and string events | Both call onInput with a Msg(str) callback. Salix uses targetValue and sends type `string` with `event.target.value`. The frame rejects input events and targetValue. |
| Partial callback identity | The view uses `partial(updateQuestion, q)`. Core retains function identity and closure keys. No handler maps are required by this plain view. |
| Queued input | The pinned client re-decodes a queued event when its handler becomes stale. It suppresses value/checked property writes while newer events for that element remain queued. |
| Computed values | The original view renders computed questions with the same field function. Do not add read-only behavior without reference evidence. |
| Effects | The observed initial commands and subscriptions are empty. No timer, file picker, graph widget, or application script is required by the QL view. |

Source evidence:

- [PlainBase adaptation](../../examples/plain-ql/modules/plainql/Base.rsc): `field`, `parseInput`, and `evalOp` retain the reference bodies.
- [HTML.rsc](../../salix-core/src/main/rascal/salix/HTML.rsc): `property`, `value`, `onClick`, `onInput`, `succeed`, and `targetValue`.
- [Core.rsc](../../salix-core/src/main/rascal/salix/Core.rsc): `partial`, `params2msg`, and `parseMsg`.
- [salix.js](../../salix-core/src/main/rascal/salix/salix.js): `Decoders`, `makeMessage`, `isStale`, and the setProp branch of `patch`.
- [Current frame](../../browser/frame-bootstrap.js): tag, attribute, property, decoder, and patch validation.

The initial patch already contains setProp for checked and click handlers for the three visible boolean questions.
The recorded boot page contains only the three boolean inputs because the initial condition hides the integer questions.
The string field requirement comes from the unchanged source. The tax program contains no string question.
The original prompts retain their quotes and spelling. The adaptation does not correct source text.

## Remaining blockers and interfaces

1. Complete module extension and executable grammar support under confirmed D8.
   QL also requires standard layout and identifiers, concrete patterns, typed tree fields, tree traversal, and string yield.
   Retained parser values must permit dynamic grammar imports without a Wasm rebuild.
2. Continue native and Wasm execution from the first actual language diagnostic.
   Import success alone does not establish application support.
3. Prepare the bounded browser changes for table elements, input attributes, value/checked properties, and targetValue events.
   Preserve the pinned sequential queue and stale-handler behavior.
   No host changes are implemented here.

No new public runtime type, export, request, or response field is introduced.
The source bundle uses the existing workspace interface.
The application exports `plainQLApp()` for direct Salix requests and `main()` for Content.
The existing Content wrapper supplies `/`, `/QL/init`, and `/QL/msg`.
The QL model contains the parsed form only through its factory callbacks, as in the original plain factory.

The approved OPFS backend remains a separate task.
This example does not require an IO bridge for its initial QL program.
Source notices remain present. The generated bundle also contains the Salix and Rascal license files.

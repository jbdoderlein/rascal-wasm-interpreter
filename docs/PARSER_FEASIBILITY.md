# Parser feasibility results and recommendation

Date: 2026-11-06.
Status: bounded study complete. The user approved all three proposed choices on 2026-11-06.

## Recommendation

Use one Rust generalized parser engine for the base Rascal subset and user-defined languages.
Adapt the reference parser's algorithm and observable tree behavior.
Replace generated Java methods with grammar data prepared in Rust.
Parse concrete fragments in a second phase, after grammar visibility is known.

The user approved this architecture after an explanation of the shared engine.
The study itself does not implement the Rust port.
The experiments demonstrate requirements and candidate limitations. They do not prove a Rust port's correctness or performance.

The user also approved a browser worker for the REPL.
The later confirmed decision D4 uses cooperative interruption to preserve the session.
Reset terminates the worker and starts a new session.
The first source loader can accept an explicit map from module names to source strings.
Missing modules must produce diagnostics rather than trigger remote source lookup.

## Executed evidence

### JVM baseline

The [reference experiment](../experiments/reference/README.md) builds the pinned checkout and runs fixed commands through its evaluator.
The evaluator class must originate from that build.
The reference revision is `92135ec11c531a9d92697ba4ea158f16a496d119`.
Java is Corretto 11.0.33. Maven is 3.9.16.
Both reference submodules retain clean tracked worktrees.

All 48 observations match their recorded expectations:

- 46 normal acceptance cases.
- One observation about source metadata in tree equality.
- One known internal assertion on a malformed command.

The baseline includes REPL state, module execution, runtime grammar declarations, and concrete syntax transformations.
It also executes the binary nullable-cycle grammar and distinct empty alternatives used by the Rust probes.
It also tests ambiguity policy, left recursion, nullable recursion, cycles, lexical follow restrictions, and source offsets.

The Unicode cases confirm code-point positions for the tested non-BMP input.
Do not generalize those cases to every string operation or concrete-fragment offset.

Results and tool information are stored with the experiment.
This is a JVM baseline, not a Rust implementation result.

### Existing Rust libraries

The [candidate experiment](../experiments/parser-candidates/README.md) probes Earlgrey 0.4.1 and Earley Omnitool 0.0.6.
Dependencies are pinned in its manifest and lockfile.
It tests native builds and a Wasm build executed through Node.
Node execution is not browser UI validation.

Both candidates accept basic runtime grammars, left recursion, finite ambiguity, and selected nullable rules.
They can preserve distinct finite alternatives in the tested nonempty cases.
Neither experiment supplies Rascal grammar lowering, typed UPTR values, or the complete restriction system.

| Observation | Implication |
| --- | --- |
| Earlgrey recognizes the cyclic inputs, but its `eval_all` path exceeds the experiment timeout | Recognition success does not establish cycle-safe forest conversion |
| Earlgrey enumerates duplicate trees in some optimized native and Wasm cases | Raw enumeration counts do not equal Rascal ambiguity-set cardinality |
| Omnitool's tested forest path panics on distinct empty alternatives | Empty derivations need further library or integration work |
| Omnitool also fails the tested cyclic cases through panic or timeout | The current adapter is not a complete Rascal cycle implementation |
| Earlgrey returns a generic rejection string in the tested error cases | Source position diagnostics require additional work |
| The precedence probes use manually rewritten CFGs | They do not establish Rascal priority or associativity declaration support |

Duplicate enumeration alone does not prove loss of semantic alternatives.
Rascal represents ambiguity alternatives as a set.
A conversion could deduplicate them if it preserves all required production and source information.
However, eager enumeration still creates a separate termination and resource risk.

These results do not prove that either crate is impossible to adapt.
They show that neither is a complete parser solution without substantial additional work.
Read the candidate report for source links, exact failure scope, commands, and raw output.

### Existing parser adaptation

The [source port study](PARSER_PORT.md) identifies the components that a Rust adaptation must cover.
The reference engine, generated grammar data, restrictions, forest conversion, and UPTR construction form one connected system.
Porting only the recognizer would omit required language behavior.

The reference already uses the same engine for base Rascal and user grammars.
It parses base syntax first, resolves grammar visibility, and then processes concrete fragments.
One engine therefore does not mean one merged grammar or one parse invocation.

The source study provides a fidelity argument for adaptation.
No Rust adaptation experiment ran during this study.
Its effort, speed, and memory requirements remain unmeasured.

## Comparison

| Route | Evidence | Main remaining work | Assessment |
| --- | --- | --- | --- |
| Adapt the reference parser to Rust | JVM baseline and detailed source path | Data-driven grammar preparation, engine structures, restrictions, forests, and typed trees | Recommended for the next implementation stage |
| Build a new generalized parser | Generalized parsing meets the broad grammar requirements | New algorithm implementation plus all Rascal-specific behavior | No measured advantage from this study |
| Adapt a probed Rust crate | Executable native and Wasm experiments | Restrictions, metadata, diagnostics, cycle-safe conversion, and identified failures | Keep as evidence, not a production dependency |
| Separate base and user parser implementations | The staged fragment boundary permits this arrangement | Two parsing implementations and independent base-syntax maintenance | Possible, but not the simplest long-term default for this requirement |

The recommendation favors reuse of the reference's semantic structure.
It does not claim that a source port is cheaper than every alternative.
A separate base parser could produce a small REPL sooner.
A shared engine makes the early user-syntax target part of the initial parser work.

## Approved implementation direction

### Grammar data and parsing

Represent productions, symbols, lexical conditions, and nesting restrictions explicitly.
Give productions stable identities within a prepared grammar.
Use the same engine with separate fixed base-grammar data and runtime user-grammar data.
Do not generate or compile Java in the browser.

Start with this supported subset:

- Literal strings and character classes.
- Sequences, alternatives, optional symbols, and basic repetition.
- Syntax, lexical, layout, and selected start declarations.
- Direct and indirect recursion, including selected nullable cycles.
- Basic priorities and left, right, and non-associative rules.
- The lexical follow and keyword restrictions required by the initial base subset.

Separated lists, modular priority extensions, additional lexical conditions, recovery, and semantic filters need explicit staged coverage.
Reject unsupported declarations when preparing a grammar.
Do not silently omit a restriction.

The first engine check must compare trees and forests, not only accepted strings.
Retain production identity, ordered children, layout, source spans, ambiguity sets, and cycle information.
Use code-point parser positions with explicit conversion at browser string boundaries.

Implement this approved direction in incremental steps.
Exact Rust types and memory ownership must follow the design review.
It does not select the interpreter's closure memory strategy.

### Base syntax and concrete fragments

Start with the base grammar needed by literals, declarations, assignment, simple functions, imports, and grammar declarations.
Expand it through reference comparisons.
Do not claim full Rascal source support from a subset.

Preserve concrete-fragment boundaries and typed holes during the base parse.
Process fragments after module and grammar names become available.
Preserve source correction when inserting typed holes.
A string replacement alone does not implement concrete syntax semantics.

### Browser interface

Proposed worker messages have four operations:

1. Evaluate a submitted source command.
2. Supply module names and source text.
3. Reset the session.
4. Interrupt evaluation through a shared flag and parser/evaluator checkpoints.

Results contain display text, captured output, or structured diagnostics with source positions.
Function values and parse forests remain inside the session unless an explicit inspection operation needs them.
The first interface does not require Salix callbacks or a DOM protocol.

The later confirmed decision D4 preserves session bindings after interruption.
Completed effects remain. Reset discards session state.
See [the browser REPL](REPL.md) for the implemented protocol and isolation headers.

No browser worker experiment ran in this study.
This is a host recommendation, not a verified host implementation.

## Implementation sequence

1. Create the Rust parser crate and source-position types.
2. Adapt literal, sequence, recursion, and forest operations with fixed grammar data.
3. Execute the shared semantic fixtures natively and through Wasm.
4. Add the required restrictions and grammar preparation.
5. Add the small base syntax and AST evaluator path.
6. Connect the worker REPL and explicit module sources.
7. Add runtime user grammar declarations and concrete-fragment processing.

Do not import the entire generated Java parser as the first task.
Do not retain the candidate crates as automatic fallback parsers.
Keep the JVM baseline as a development comparison tool.

## Confirmed choices

The user approved these three choices:

- A shared Rust engine adapted from the reference parser, with runtime grammar data and staged fragment parsing.
- A worker REPL where interruption preserves the session and Reset discards it.
- Explicit browser-supplied module source, without automatic remote lookup.

Rust and AST evaluation are already approved.
No further approval is required for implementation within these confirmed choices.
The interpreter closure memory strategy remains a separate decision.

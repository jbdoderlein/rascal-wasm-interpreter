# Rascal parser port feasibility

Date: 2026-11-06. Status: source study only.
The user subsequently approved architecture decision D2. See [the decision record](DECISIONS.md).
Reference: `rascal` revision `92135ec11c531a9d92697ba4ea158f16a496d119`.
Scope: browser REPL first, module execution and user syntax early, Salix later.

Porting the existing generalized parser to Rust appears technically feasible from source inspection.
It requires the grammar pipeline and tree construction, in addition to the recognition engine.
The source does not establish port effort, browser performance, or semantic equivalence.
This report selects no architecture and introduces no implementation interfaces.

The coordinating contributor handles JVM execution. Another contributor evaluates Rust crates.
This study does not repeat either task. No JVM, Rust, or browser experiment ran here.

## Observed implementation

A generalized parser retains multiple valid derivations. A parse forest stores those derivations with shared structure.
UPTR is Rascal's public parse-tree representation. The internal forest and UPTR are different structures.

| Component | Source evidence and implication |
| --- | --- |
| Generic engine | [SGTDBF.java:66–183](../rascal/src/org/rascalmpl/parser/gtd/SGTDBF.java#L66) contains parse queues, shared nodes, result stores, and failure tracking. [Lines 1397–1513](../rascal/src/org/rascalmpl/parser/gtd/SGTDBF.java#L1397) drive parsing. The Java instance permits only one parse. |
| Generated interface | [IGTD.java:25–57](../rascal/src/org/rascalmpl/parser/gtd/IGTD.java#L25) separates the start symbol, input URI, input, forest converter, node factory, actions, and optional recovery. [SGTDBF.java:196–230](../rascal/src/org/rascalmpl/parser/gtd/SGTDBF.java#L196) resolves nonterminal methods through reflection and caches their expectation arrays. |
| Generated grammar | [ParserGenerator.rsc:224–278](../rascal/src/org/rascalmpl/library/lang/rascal/grammar/ParserGenerator.rsc#L224) emits production values, stack-node allocations, expectation arrays, and item identifiers. [Lines 422–425](../rascal/src/org/rascalmpl/library/lang/rascal/grammar/ParserGenerator.rsc#L422) emit methods that return those arrays. These methods supply grammar structures, rather than separate handwritten recognition algorithms. |
| Runtime generation | [ParserGenerator.java:222–232](../rascal/src/org/rascalmpl/parser/ParserGenerator.java#L222) calls Rascal `newGenerate`, then compiles Java through `JavaBridge`. [RascalFunctionValueFactory.java:90–125](../rascal/src/org/rascalmpl/values/RascalFunctionValueFactory.java#L90) caches parser classes by grammar. A direct translation of the engine leaves this JVM dependency unresolved. |
| Base parser | [RascalParser.java:33](../rascal/src/org/rascalmpl/library/lang/rascal/syntax/RascalParser.java#L33) extends the same `SGTDBF` engine. [Bootstrap.rsc:18–27](../rascal/src/org/rascalmpl/library/lang/rascal/grammar/Bootstrap.rsc#L18) generates it from the Rascal grammar. |

The inspected files contain 1,889 lines in `SGTDBF.java` and 845 lines in `AbstractStackNode.java`.
`ListContainerNodeFlattener.java` contains 514 lines. The generated base parser contains 19,097 lines.
These counts indicate scope. They do not measure complexity or port effort.

## Components that a port must cover

1. **Grammar conversion and visibility.** Convert declarations into symbols and productions. Preserve syntax, lexical, keyword, layout, and start distinctions.
   [Productions.rsc:23–87](../rascal/src/org/rascalmpl/library/lang/rascal/grammar/definition/Productions.rsc#L23) contains this conversion.
   [Modules.rsc:23–67](../rascal/src/org/rascalmpl/library/lang/rascal/grammar/definition/Modules.rsc#L23) applies layout, combines visible grammars, and resolves references.
   Its interpreter path assumes that the interpreter already copied extended definitions.
2. **Grammar expansion and allocation.** Preserve parameter expansion, regular constructs, holes, literals, item identifiers, and restriction generation.
   [ParserGenerator.rsc:70–105](../rascal/src/org/rascalmpl/library/lang/rascal/grammar/ParserGenerator.rsc#L70) specifies the active generation sequence.
   [Lines 327–384](../rascal/src/org/rascalmpl/library/lang/rascal/grammar/ParserGenerator.rsc#L327) allocate items, including epsilon and list items.
   The Rust implementation needs equivalent runtime grammar preparation for new user grammars.
3. **Recognition structures.** Port expansion, matching, reduction, shared prefixes, nullable propagation, edge sets, and stack-node variants.
   Preserve node identity and shared mutation where the algorithm requires them.
   [ExpectBuilder.java:79–148](../rascal/src/org/rascalmpl/parser/gtd/preprocessing/ExpectBuilder.java#L79) restricts prefix sharing according to nesting restrictions and result-store groups.
   Replacing Java containers is possible, but equivalence needs checks before changing sharing rules.
4. **Forest and UPTR construction.** Preserve alternatives, productions, spans, layout flags, separators, and cyclic derivations.
   [AbstractContainerNode.java:26–73](../rascal/src/org/rascalmpl/parser/gtd/result/AbstractContainerNode.java#L26) stores alternatives and their productions.
   [Link.java:27–74](../rascal/src/org/rascalmpl/parser/gtd/result/struct/Link.java#L27) stores shared prefixes and cycle-sensitive cache state.
   Port the sort and list flatteners, cycle handling, filtering, and the UPTR factory behavior.
5. **Runtime boundary.** Replace reflection, Java compilation, class loading, and vallang-specific construction with Rust equivalents.
   Retain reified symbols, grammar definitions, typed tree values, source locations, and explicit errors.
   [RascalFunctionValueFactory.java:277–297](../rascal/src/org/rascalmpl/values/RascalFunctionValueFactory.java#L277) connects reified grammar definitions to parser functions.
6. **Concrete fragments and AST conversion.** Preserve the second parse phase, typed holes, tree replacement, and source correction described below.
   Keep the interpreter AST separate from user-language tree values.
   [Bootstrap.rsc:50–63](../rascal/src/org/rascalmpl/library/lang/rascal/grammar/Bootstrap.rsc#L50) merges Pattern into Expression for Java AST generation, independently of engine recognition.

A possible adaptation replaces generated methods with runtime grammar data behind equivalent expectation lookup.
Another adaptation generates Rust for fixed grammars during development and prepares user grammars at runtime.
Both require design confirmation. Neither follows automatically from selecting a port.
Java debugging, profiling, and saved parser classes do not establish required browser behavior.
Recovery and semantic filters need explicit supported or unsupported status if the first subset excludes them.

## Restrictions and fidelity risks

| Concern | Observed behavior and port risk |
| --- | --- |
| Priorities, associativity, and `!label` | [Priorities.rsc:28–72](../rascal/src/org/rascalmpl/library/lang/rascal/grammar/definition/Priorities.rsc#L28) computes forbidden nesting with transitive relations and recursive-position analysis. It documents limitations for mutually recursive nonterminals and deep priorities. [ParserGenerator.rsc:284–310](../rascal/src/org/rascalmpl/library/lang/rascal/grammar/ParserGenerator.rsc#L284) maps restrictions onto item identifiers, including regular constructs. A precedence number alone does not reproduce this behavior. |
| Restriction-aware sharing | [SGTDBF.java:779–834](../rascal/src/org/rascalmpl/parser/gtd/SGTDBF.java#L779) checks forbidden parents and partitions result stores. Its default hooks disable nesting restrictions at [lines 1200–1215](../rascal/src/org/rascalmpl/parser/gtd/SGTDBF.java#L1200). Porting the engine without generated restriction data loses disambiguation. |
| Lexical conditions | [ParserGenerator.rsc:518–565](../rascal/src/org/rascalmpl/library/lang/rascal/grammar/ParserGenerator.rsc#L518) creates enter and completion filters. These implement required and forbidden precede/follow conditions, match exclusion, line boundaries, and columns. Character classes, strings, and case-insensitive strings have distinct implementations. |
| Layout | [Layout.rsc:36–65](../rascal/src/org/rascalmpl/library/lang/rascal/grammar/definition/Layout.rsc#L36) selects visible layout and inserts it into context-free productions. [Lines 69–99](../rascal/src/org/rascalmpl/library/lang/rascal/grammar/definition/Layout.rsc#L69) also transform regular constructs and separators. Global whitespace skipping would lose this distinction. The source explicitly leaves selection arbitrary when several active layouts are visible. |
| Forest conversion | [SortContainerNodeFlattener.java:112–177](../rascal/src/org/rascalmpl/parser/gtd/result/out/SortContainerNodeFlattener.java#L112) detects cycles, invokes filters, and constructs ambiguity nodes. [ListContainerNodeFlattener.java:403–510](../rascal/src/org/rascalmpl/parser/gtd/result/out/ListContainerNodeFlattener.java#L403) handles nullable list cycles and list ambiguities. Eagerly enumerating all trees can remove the memory benefit of sharing. |
| Public tree semantics | [ParseTree.rsc:162–166](../rascal/src/org/rascalmpl/library/ParseTree.rsc#L162) defines `appl`, `cycle`, `amb(set[Tree])`, and `char`. [UPTRNodeFactory.java:38–125](../rascal/src/org/rascalmpl/parser/uptr/UPTRNodeFactory.java#L38) retains productions, deduplicates ambiguity alternatives through a set, and adds locations. Token text or an arbitrary AST cannot replace these values for concrete matching. |
| Ambiguity policy | [ParseTree.rsc:415–425](../rascal/src/org/rascalmpl/library/ParseTree.rsc#L415) distinguishes ambiguity errors from returned ambiguity clusters. It also documents alternative loss under `maxAmbDepth`. [Lines 481–485](../rascal/src/org/rascalmpl/library/ParseTree.rsc#L481) default to `allowAmbiguity=false` and depth 2. Test API settings explicitly. Use unlimited depth when checking complete alternative sets. |
| Actions and recovery | [RascalFunctionValueFactory.java:606–618](../rascal/src/org/rascalmpl/values/RascalFunctionValueFactory.java#L606) selects actions and optional recovery. [RascalFunctionActionExecutor.java:33–39](../rascal/src/org/rascalmpl/parser/uptr/action/RascalFunctionActionExecutor.java#L33) documents tree replacement and branch rejection through filters. These are separate from grammar restrictions. |
| Unicode and positions | [SGTDBF.java:1541–1551](../rascal/src/org/rascalmpl/parser/gtd/SGTDBF.java#L1541) converts Java characters to code points. [PositionStore.java:39–56](../rascal/src/org/rascalmpl/parser/gtd/location/PositionStore.java#L39) indexes that input and handles carriage returns. Fragment processing also uses Java string lengths. UTF-8 bytes, code points, and UTF-16 indices must not become interchangeable. |

## Import and concrete-fragment path

The current source uses a staged parse. It does not require one combined base/user grammar for each module.
This refines the broader composition description in `DISCOVERY.md`.
The observed active path is:

1. Parse the module with the fixed base parser.
   [Import.java:453–471](../rascal/src/org/rascalmpl/semantics/dynamic/Import.java#L453).
2. Load extensions, declare available types, collect local syntax, and load imports before parsing fragments.
   [Import.java:487–538](../rascal/src/org/rascalmpl/semantics/dynamic/Import.java#L487).
3. Obtain a parser for the module's visible grammar. The source permits bootstrap, saved-parser, and generated-parser paths.
   [Import.java:544–573](../rascal/src/org/rascalmpl/semantics/dynamic/Import.java#L544).
   These Java storage paths are observations, not browser requirements.
4. Find concrete expressions and patterns in the base tree.
   [Import.java:659–700](../rascal/src/org/rascalmpl/semantics/dynamic/Import.java#L659).
   The base grammar already identifies fragment parts and typed holes.
   [Rascal.rsc:32–49](../rascal/src/org/rascalmpl/library/lang/rascal/syntax/Rascal.rsc#L32).
5. Replace antiquotes with typed placeholder text. Parse that text with the requested user symbol.
   Correct source locations, restore antiquotes, and label the result `$parsed`.
   [Import.java:704–728](../rascal/src/org/rascalmpl/semantics/dynamic/Import.java#L704).
   [Lines 849–935](../rascal/src/org/rascalmpl/semantics/dynamic/Import.java#L849) handle escapes, placeholder lengths, and restored `holeType` metadata.
6. Convert the result into interpreter AST nodes.
   [ASTBuilder.java:407–429](../rascal/src/org/rascalmpl/parser/ASTBuilder.java#L407) detects `$parsed` and lifts the fragment.

[ConcreteSyntax.rsc:23–61](../rascal/src/org/rascalmpl/library/lang/rascal/grammar/ConcreteSyntax.rsc#L23) adds hole productions to the object grammar.
[Lines 63–101](../rascal/src/org/rascalmpl/library/lang/rascal/grammar/ConcreteSyntax.rsc#L63) normalize lexical and layout symbols and redirect list holes to element positions.
The path is more than delimiter extraction or string substitution.
[Import.java:730–775](../rascal/src/org/rascalmpl/semantics/dynamic/Import.java#L730) records fragment parse and ambiguity errors as tree metadata with warnings.
Check later error propagation before defining the browser result.

The REPL uses the same phase order.
[Evaluator.java:908–933](../rascal/src/org/rascalmpl/interpreter/Evaluator.java#L908) parses a command, parses its fragments with the current module grammar, then constructs the AST.
A separate base parser must support the selected command grammar as well as modules.

## One engine versus separate base and user parsers

| Option under study | Feasibility and cost |
| --- | --- |
| One Rust generalized engine, separate grammar inputs | This resembles the reference engine arrangement. Fixed base grammar data and runtime user grammar data could share recognition, restrictions, forests, and diagnostics. It avoids two implementations of these rules. It also makes the first REPL depend on porting enough grammar machinery for the base subset. Full base grammar size and startup remain unmeasured. |
| Separate base parser and generalized user parser | The staged reference path provides a possible boundary. A base parser can identify declarations, concrete parts, and typed holes before user parsing. This could reduce initial REPL work, but that benefit needs measurement. It adds independent base grammar maintenance, AST conversion, fragment boundaries, and diagnostic behavior. The base parser must preserve the selected lexical restrictions, ambiguities, and source spans. |

One engine does not require one merged grammar or one parse invocation.
Separate parsers do not remove user grammar conversion, UPTR, restrictions, or fragment source correction.
Both options require an agreed boundary between base syntax, grammar declarations, interpreter AST nodes, and user trees.
Do not fix those interfaces from this study alone.
Neither option requires Salix implementation for its first experiment.

## Empirical checks still required

The following are comparison requirements, not executed results. Give the JVM cases to the coordinating contributor.
Use the same cases later for the selected Rust prototype. Do not duplicate the crate survey.

| Check | Evidence and required observation |
| --- | --- |
| Left recursion and ambiguity | [LeftRecursion.java:81–95](../rascal/test/org/rascalmpl/test/parser/LeftRecursion.java#L81) and [Ambiguous1.java:87–94](../rascal/test/org/rascalmpl/test/parser/Ambiguous1.java#L87) provide inputs and expected trees. Compare productions and alternative sets, not only acceptance. |
| Nullable recursion and lists | [CycleEpsilon.java:100–105](../rascal/test/org/rascalmpl/test/parser/CycleEpsilon.java#L100), [NullableSharing.java:93–99](../rascal/test/org/rascalmpl/test/parser/NullableSharing.java#L93), and [AmbiguousSeparatedEpsilonList.java:91–96](../rascal/test/org/rascalmpl/test/parser/AmbiguousSeparatedEpsilonList.java#L91). Check termination, cycle values, empty alternatives, and separators. |
| Restrictions with sharing | [PrefixSharedExcept.java:37–107](../rascal/test/org/rascalmpl/test/parser/PrefixSharedExcept.java#L37) combines exclusion and shared prefixes. Check that forbidden derivations cannot return through shared results. |
| Priorities and regular constructs | [ExpressionGrammars.rsc:16–117](../rascal/src/org/rascalmpl/library/lang/rascal/syntax/tests/ExpressionGrammars.rsc#L16). Check modular priorities, mixed associativity, and exclusions inside lists, options, sequences, and alternatives. |
| Lexical rules and layout | Exercise each supported filter from `ParserGenerator.rsc:529–548`. Include longest-match boundaries, reserved words, comments, case-insensitive literals, and imported layout. Check tree yield and layout children. |
| Dynamic grammar and visibility | Define a grammar in browser input, import it, parse twice, then change the grammar. Check correct visibility and release of obsolete grammar state. New grammars must require no JVM or server. |
| Concrete fragments | Check scalar and list holes, expressions and patterns, escapes, multiline fragments, imported syntax, invalid holes, and unknown symbols. Compare tree structure, `holeType`, and source locations. |
| Diagnostics and Unicode | Check end-of-input, incomplete commands, all-results-filtered errors, ambiguity errors, non-BMP characters, combining characters, LF, CRLF, and final CR. Include failures after escaped text and holes. Record reference inconsistencies separately. |
| Browser resources | Measure Wasm size, first command latency, grammar preparation, parse time, forest conversion time, peak memory, and retained memory after repeated commands. Include long left recursion, nullable cycles, and deliberately ambiguous input. Check stack limits and cancellation under the later approved browser model. |

Compare ambiguity alternatives as sets. Preserve ordered children within each application.
Record successful, failed, unsupported, and unresolved cases separately.
Source comments and expected test values do not establish current JVM success.

## Study checks and limits

Read `AGENTS.md`, `PLAN.md`, `DECISIONS.md`, and the relevant `DISCOVERY.md` sections.
Inspected the cited sources, reference revision, worktree status, and source line counts.
Checked local Markdown source targets and line anchors after writing this report.
No language tests or performance measurements ran. No reference files or submodule revisions changed.
The parser files include Eclipse Public License notices. Preserve applicable notices if source adaptation proceeds.
Only `docs/PARSER_PORT.md` belongs to this task's write scope.

# Browser REPL

Date: 2026-11-06.
Status: the browser REPL executes the supported basic Rascal subset.
[BetterRascal](BETTERRASCAL.md) adds the BetterOCaml interface and active editor module loading.
This page also documents the standalone terminal test interface.

## Build and start

Install the Rust `wasm32-unknown-unknown` target before the first build.
Then run:

```sh
./scripts/build-repl.sh
python3 scripts/serve-repl.py
```

Open `http://127.0.0.1:8000`.
The generated Wasm file remains outside version control.
The application uses local HTML, JavaScript, and CSS. It requires no Java runtime or parser service.

Selected `util::Maybe`, `util::Math`, and `Type` bindings are available.
String `parseJSON` and `asJSON` operations are also available through `lang::json::IO`. See [the JSON support record](JSON_LIBRARY.md).
See [the examples and limits](SALIX_LIBRARIES.md).

Real signatures, literals, arithmetic, and JSON conversion are available. See [the real-number report](REAL_NUMBERS.md).

## Supported commands

The browser displays a `rascal>` prompt below the command transcript.
Enter a command and press Enter at its end to execute it.
A command can contain multiple lines.

| Control | Action |
| --- | --- |
| Enter at the input end | Submit the command. Continue on a new line if the parser reports incomplete input. |
| Shift+Enter | Insert a new line without submission. |
| Ctrl+Enter, Cmd+Enter, or Run | Submit the command as written. Show an incomplete-input diagnostic if required. |
| Up on the first input line | Recall an earlier command. |
| Down on the last input line | Recall a later command. Restore the saved draft after the most recent command. |
| Ctrl+C during execution | Interrupt the active command and preserve the session. |
| Ctrl+C at an idle prompt | Discard the current input. |
| Ctrl+C with selected text | Keep the normal copy action. |
| Ctrl+L at the prompt | Clear the transcript. Keep bindings, history, and current input. |
| Reset | Start a new session. Clear the transcript, input, and history. |

Enter within the input inserts a new line.
Incomplete input uses a `...>` continuation prompt. The interface keeps the command text for further input.
The parser classifies incomplete input before evaluation, so continuation attempts do not execute partial commands.
Completed commands and commands with errors enter history. Incomplete continuation attempts do not enter history.
History stays in memory for the current session. It is not saved across Reset or reload.
The Run and Interrupt buttons remain available for pointer and touch input.

Reference observations: [RascalReplServices.java:123](../rascal/src/org/rascalmpl/repl/rascal/RascalReplServices.java#L123) defines `rascal>`.
[RascalLineParser.java:248](../rascal/src/org/rascalmpl/repl/rascal/RascalLineParser.java#L248) uses command parsing to request continuation for incomplete input.
The browser continuation marker and controls above are project interface behavior.
They do not claim complete JLine support.

Try these commands in order:

```rascal
int counter = 4;
counter += 3;
counter
int square(int n) = n*n;
square(12)
import IO;
println("Hello");
```

Each line above is a separate submission.
Expression functions can span several lines within one submission.

| Area | Current behavior |
| --- | --- |
| Values | Arbitrary-precision decimal, hexadecimal, and octal integers, booleans, strings, lists, sets, maps, tuples, and basic ADT constructors |
| Expressions | Arithmetic, comparisons, structural equality, collection literals, membership, splicing, slice reads, stepped ranges, Boolean operators, and conditionals |
| Variables | Typed, uninitialized, and inferred declarations, multiple declarations, escaped identifiers, default assignment, and nested list/map updates |
| Functions | Named expression and block functions, anonymous functions, nested functions, captured variable updates, function types, and recursion |
| Libraries | One-argument `print` and `println` after `import IO;`; selected [collection, String, Boolean, Node, and Content functions](STANDARD_LIBRARY.md), after the corresponding import |
| Blocks | Local bindings, assignment to enclosing bindings, and the last statement result |
| Control flow | `if`/`else`, `while`, `do`/`while`, `for` with multiple generators and guards, `return`, `break`, and `continue`; single statements and blocks are supported |
| Data types | Non-parameterized `data` declarations, constructor calls, typed bindings, structural equality, and typed wildcard tests |
| Aliases | Non-parameterized aliases, with labels retained on map and tuple type arguments |
| Assertions | Boolean assertions with optional string messages |
| Diagnostics | Source identity, scalar offsets, line numbers, and columns |

Integer division truncates toward zero. Remainder keeps the dividend's sign.
`&&`, `||`, `==>`, and conditional expressions evaluate only the required branch. `<==>` evaluates both operands.
Functions resolve globals through the session, rather than a caller's parameter frame.
Functions retain their defining scopes. Returned closures can read and update captured variables.
The session owns the scope store. A tracing pass after each command removes unreachable scopes, including recursive-function cycles.
Closures inside collections retain their captured scopes. No collection occurs during evaluation.
Reset discards the scope store. The store can retain its peak slot capacity for reuse.

Empty statements use `;`. An empty loop body can therefore use `while(true){;}`.
A completed loop returns its accumulated values. A loop without `append` returns `[]`.

## Basic language examples

Submit these commands separately:

```rascal
b = int(int x){return x+1;};
b(4)
map[int,int] xa=();
xa[1]=2;
xa[1]
list[int] xs=[1,2,3];
previous=xs;
xs[1]=9;
previous
int() makeCounter(int n) { return int() { n+=1; return n; }; }
next=makeCounter(10);
next()
next()
data Nat=zero()|succ(Nat prev);
Nat n=succ(zero());
Nat _ := n
```

The closure calls return `11`, then `12`.
The `previous` list remains `[1,2,3]` after `xs` changes.
Indexed assignment returns the updated outer collection.
An inferred binding can later hold another type. An explicitly typed binding retains its declared type.
`[1..3]` returns `[1,2]`. The range end is excluded. Descending ranges are supported.
A repeated map key produces `MultipleKey`, including when both values are equal.
Single Rascal functions and constructor functions can be collection keys. Direct function comparison follows the pinned interpreter, including its distinct `==` and `!=` rules. See [callable equality](CALLABLE_EQUALITY.md) for examples and limits.

## Collection and expression examples

Submit these commands separately:

```rascal
0x2A + 052
false ==> (1 / 0 == 0)
[1,2,1] - [1]
[1,2,1] & [1]
[0,*[1,2],3]
{1} < {1,2}
(1:2) + (1:3)
[0,2..7]
"a😀bé"[3..0]
alias Numbers = list[int];
Numbers digits = [1,2];
int scalar;
scalar = { int local=2; local+3; }
scalar = if (true) 7; else 9;
void() action = () { scalar+=1; };
action()
assert scalar==8;
```

List subtraction removes one left occurrence per right occurrence. List intersection preserves matching left occurrences and their order.
Map addition lets the right map replace values. Map subtraction removes keys. Map intersection retains equal key/value pairs.
Slice reads support omitted, negative, and stepped bounds. String indices count Unicode scalar values.
Slice bounds follow the selected reference clamping rules. A zero step yields an empty collection.
An assertion returns `true` when it succeeds. Its message expression is evaluated only when it fails.
Block expressions retain the final statement value. A return inside a block expression leaves its enclosing function.

## Session and interruption

Successful commands retain globals, named functions, and the IO import in the worker.
An ordinary parse, type, or runtime error leaves the session available for another command.
Errors do not undo earlier assignments or output.
Local block and function scopes unwind when evaluation returns an error.

Interrupt sets a shared flag. The parser and evaluator check this flag and return an `Interrupted` diagnostic.
The worker and session remain available for the next command.
Globals, named functions, imports, completed assignments, and captured output remain available.
Temporary block and function scopes unwind. An interrupt does not roll back completed effects.
Reset terminates the worker, starts a new session, and clears the transcript.

The main thread owns a four-byte `SharedArrayBuffer`.
The worker supplies the Wasm import `host.interrupt_requested`, which reads the flag with `Atomics.load`.
The runtime calls it at the first evaluation step of a command, and then once for each 32 steps.
The main thread clears the flag before each command and sets it when the user selects Interrupt.
This works while synchronous Wasm execution prevents the worker from receiving ordinary messages.

The page requires a secure context with cross-origin isolation.
The local server uses loopback HTTP and sends these headers on all responses:

```text
Cross-Origin-Opener-Policy: same-origin
Cross-Origin-Embedder-Policy: require-corp
```

Other hosts must supply these headers and make `SharedArrayBuffer` available.
The REPL reports an error if isolation is absent. It does not replace Interrupt with a session reset.

Checkpoints occur before parser work items, during literal matching, and at evaluator command, expression, and statement boundaries.
An interrupt waits for the next checkpoint. Source indexing, AST conversion, individual arithmetic operations, and result encoding do not have internal checkpoints.
There is no fixed response-time guarantee for large inputs or individual large operations.

## Strings and generators

Strings support margins, expression interpolation, and `if`, `if`/`else`, `for`, `while`, and `do`/`while` templates.
Nested strings use parsed expressions. Interpolation applies the reference margin indentation to subsequent lines.

```rascal
"value=<1+2>"
"<for (x <- [1,2]) {>v<x><}>"
[x*x | x <- [1..5], x%2==0]
(x:x*x | x <- [1..3])
(0 | it+x | x <- [1..5])
any(x <- [1,2], x==2)
```

List and set comprehensions accept multiple result expressions and splices.
Map comprehensions accept one key/value pair. A later result replaces an earlier value with the same key.
Generators currently enumerate lists and sets. Bindings can use the supported structural patterns.
Clauses run from left to right. Later generators can use earlier bindings.
List splits, set selection, and their guard alternatives are supported. See [core matching](MATCHING.md).

Scope behavior follows the pinned interpreter. Comprehensions reuse generator scopes; closures can therefore see a later generator value.
Reducers create a new scope after each complete result. `it` holds the current accumulator in the result expression.
A nested reducer can update an enclosing `it` binding.
`all` removes its local bindings. `any` leaves bindings in the current scope.
Both return `false` for an empty generator. A failed final match can also make `all` return `false`.
See [the reference observations](STRING_GENERATORS_REFERENCE.md) for scope, evaluation order, and remaining limits.

## Definedness and updates

```rascal
map[str,int] counts=();
counts["a"] ?= 2;
counts["a"] ?= 99;
counts["b"] ? 0 += 3;
counts["missing"]?
counts["missing"] ? 7
list[int] xs=[0,1,2,3,4];
xs[1..4]=[8,9];
int \if=3, \with-hyphen=4;
\if+\with-hyphen
```

The second assignment keeps `counts["a"]` at 2. The target default initializes `counts["b"]` to 3.
The missing-key checks return `false` and 7. Slice replacement produces `[0,8,9,8,4]`.
Short slice replacements repeat. Long replacements insert remaining elements.
String slice assignment uses Unicode scalar positions.

`?=` evaluates its right side before it checks the target. An existing value then remains unchanged.
Binary `?` can evaluate its left expression twice. The fallback remains lazy.
Definedness behavior depends on the expression shape. An error in a subscript receiver can propagate instead of selecting the fallback.
Static errors and interruption remain visible.

Multiple declarations execute in source order. `do`/`while` supports `break`, `continue`, and function returns.
Bracketed assignment targets remain unsupported. Tuple and constructor destructuring and field assignment are supported.
See [the pinned reference](DEFINEDNESS_UPDATES_REFERENCE.md) for exact cases, error spans, and reference failures.

## Fields and destructuring

```rascal
data Tree = leaf(int number) | branch(Tree left, Tree right) | empty();
Tree tree = branch(leaf(1), empty());
Tree previous = tree;
tree.left.number += 2;
previous.left.number
tree is branch && tree has left

tuple[int x, str label] point = <2, "old">;
copied = point;
copied.x
point[label="new"]
point<label, x>

int a=0, b=0;
<a,b> = <3,4>;
leaf(a) = leaf(9);
<a,b>
```

The previous tree retains number 1. The changed tree contains number 3.
The predicate returns `true`. The inferred tuple copy retains label `x` and returns 2.
The immutable tuple update returns `<2,"new">`. Projection returns `<"old",2>`.
The final destructured values are `<9,4>`.

Named tuple types supply visible field labels through declarations, arguments, and returns.
A declaration as `value` can restrict operations even when its runtime value is a tuple or constructor.
Forward data declarations and later constructor extensions are supported.
Destructuring and data extension preserve completed changes if a later component fails.
See [the reference checks](FIELDS_REFERENCE.md) for error classes, locations, and limits.

## Explicit limits

The REPL supports generic functions and ADTs, keyword parameters and fields, varargs, overloads, guards, default clauses, formal patterns, switch, and function failure retry.
It also supports map generators, accumulating statements, labels, and current-value visit strategies.
See [the traversal report](TRAVERSAL.md) for examples and limits.
See [the prerequisite report](SALIX_PREREQUISITES.md) for scope and checks.
Editor modules can import other open editor modules. Current types support `#T`, `type[T]`, and type-value reconstruction.
See [module dependencies and reification](MODULES_REIFICATION.md) for semantics, examples, and limits.
General nodes support string-call construction, keyword updates, patterns, indexing, slices, and visits. See [general nodes](NODES.md) for examples and limits.
Try, catch, finally, and function throws syntax are supported.
See [exception handling](EXCEPTIONS.md) for selected runtime values and explicit limits.
Core matching supports bindings, tuples, lists, sets, splices, positional constructors, and backtracking in conditions and comprehensions.
Becomes patterns and constructor keyword-field patterns are supported.
Selected regex patterns and match enumeration are supported. See [the regex report](REGEX.md) for limits.
Interpolated string patterns support matches, generators, formals, and catch handlers.
Switch and visit interpolation remain explicitly unsupported. See [string patterns](STRING_PATTERNS.md).
Descendant, anti, and concrete syntax patterns remain unsupported. Matching directly inside `<==>` reports `UnsupportedOperation`.
See [the matching report](MATCHING.md) for scope, examples, and reference checks.
Only the documented [standard-library subset](STANDARD_LIBRARY.md) is available.
This includes selected [Relation operations](RELATION_LIBRARY.md) and [typed text value input](VALUE_IO.md).
The original `analysis::graphs::Graph` source also loads through the [D20 native binding path](SOURCE_NATIVE_BINDINGS.md).
Grammar source preparation remains available through the separate Rust API and example.
Direct grammar declarations, `parse(#Nonterminal, text)`, and concrete syntax fragments remain required work.

The evaluator permits at most 64 active function call/default levels in this implementation.
See [the stack report](EVALUATOR_STACK.md) for the measured limits.
Exceeding that limit produces `ResourceLimit` before the tested native and Wasm stack limits.
The interpreter does not implement all Rascal subtype, dispatch, or static-checking rules.
`mod` supports positive divisors. Negative divisors produce an explicit unsupported-operation diagnostic.
The syntax subset does not include real or rational values.

Parser failures at the input end produce `IncompleteInput`.
Other unsupported or invalid syntax produces `UnsupportedSyntax`.
This classification uses parser positions, rather than brace counting.
It does not claim complete Rascal syntax diagnosis.

Long string chunks still require quadratic parser work and can use substantial memory.
Parsing and string decoding check for interruption. Ambiguity inspection checks before and after traversal; it does not yet stop within that traversal.
This increment does not establish acceptable performance for large modules or long generated strings.

## Browser interface

The main thread owns the prompt, session history, and transcript.
A dedicated worker owns the Wasm instance and one `Session`.
Results, output, and diagnostics use JSON. Integer values travel as text, so JavaScript does not round them.
The interface uses `textContent` for source and results.
Replies from a terminated worker cannot update the new session.

The Wasm transport owns an input buffer and an output buffer.
The host must refresh its memory view after input resizing and evaluation.
No external pointers become Rust references through this interface.

## Verify

```sh
cargo test --locked --all-targets
cargo test --locked --release --all-targets
cargo clippy --locked --all-targets -- -D warnings
./scripts/build-repl.sh
node scripts/repl-wasm-smoke.cjs
npm ci --prefix experiments/browser-checks
node experiments/browser-checks/run.cjs
```

The browser checks use an installed Chromium executable at `/usr/bin/chromium`.
Set `CHROMIUM_PATH` to use another installed Chromium binary.
They start and stop an isolated local server.
Screenshots and the result report go to `experiments/browser-checks/artifacts/`.

Executed results: 226 native tests pass in debug and release builds.
The original JVM baseline has 71 matching observations.
The separate basic-language probe has 40 matching observations, also compared with Rust and production Wasm.
The production Wasm transport passes 764 Node checks. The count includes explicit checks for reference issues and unsupported operations. Chromium passes 208 interaction checks with no page errors.
The default release runtime is 1,332,934 bytes and requires one Wasm host import, `host.interrupt_requested`.
The optional Content build is 1,338,788 bytes. It passes 764 Wasm checks and 213 Chromium checks.

The browser checks cover persistent bindings, Enter submission, parser-driven continuation, explicit multiline input, command history, draft restoration, text copying, transcript clearing, output, diagnostics, literal text rendering, repeated interruption, early interruption, isolation errors, reset, and mobile layout.


The [user language exercise](LANGUAGE_EXERCISE.md) supplies a separate broad coverage base.
All 82 complete cases pass on the JVM; 35 pass in the Rust REPL adapter and 47 require unsupported syntax or operations.
Production Wasm matches all 82 native outcomes. This is a strict case count, not a language-feature percentage.

The [collection and expression reference](COLLECTION_EXPRESSIONS_REFERENCE.md) contains 45 additional JVM observations.
Rust and production Wasm check 44 value/error-kind targets. The negative-divisor `mod` observation remains explicitly outside the supported target.
The new error checks validate source identity and valid spans. Exact parity with every recorded JVM error span remains incomplete.

The optional [Content display feature](CONTENT.md) renders static HTML in a sandboxed iframe.
The default build keeps ordinary result text. Build with `--features browser-content` to enable the structured display output.

## Module tags and Boolean enumeration

Module headers and declarations accept selected inert documentation tags.
These include `description`, as used by SpaceTime.
The original `salix::Node` file now executes as workspace source.
Enumeration expressions can search alternatives inside Boolean conditions.
See [the module tag and enumeration report](MODULE_TAGS_ENUMERATION.md) for examples, reference checks, and limits.
Expression tags, tagged REPL and local declarations, and additional tag names remain unsupported.

The `o` operator supports map composition, binary set relation composition, and binary list relation composition.
It follows Rascal precedence and left associativity. Function composition remains unsupported.
See [the SpaceTime dependency report](SPACETIME_DEPENDENCIES.md) for reference checks.
The [relation closure operators](RELATION_CLOSURE.md) support `r+` and `r*` for binary relations and list relations.
Use parentheses for a subsequent selector: `(r+)[key]`.

## Location values

The REPL supports location literals, interpolation, source regions, field updates, and location keys.
For example, `loc region = |memory:///example.rsc|(3,4,<1,3>,<1,7>);` creates a complete location.
Use `region.path`, `region.begin.line`, or `region[path="/other.rsc"]` to inspect or update it.
See [the location report](LOCATIONS.md) for reference behavior and limits.
The proposed browser filesystem scheme requires a separate IO interface.

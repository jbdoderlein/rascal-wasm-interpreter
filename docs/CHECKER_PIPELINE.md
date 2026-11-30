# How Rascal checks a module

The checker reads a program as data. It parses the source into a Rascal tree, collects names and type constraints, and solves those constraints. It can report a type error before the program runs.

The JVM and this project run the same Rascal checker and TypePal solver. In this project, a Rust interpreter runs that code natively or through WebAssembly. The current comparison uses the same checker component on all three targets. It also measures what changes when the modules import a JVM `.tpl` file.

## Follow one error through the checker

```rascal
module FeasibilityBad
int f()="oops";
```

```mermaid
flowchart LR
    Source["Module source"] --> Parse["Parse an official Module tree"]
    Models["Library type models"] --> Read["Read and decode .tpl files"]
    Read --> Collect
    Parse --> Collect["Collect scopes, names, and constraints"]
    Collect --> Model["Build the type model"]
    Model --> Solve["Resolve names and solve constraints"]
    Solve --> Report["Return diagnostics with source ranges"]
```

1. **Parse the module.** The official grammar recognizes the function declaration and its body. The parse tree includes the source range of `"oops"`. The parser accepts the module because its syntax is valid.
2. **Collect scopes, names, and constraints.** The checker walks the tree. It records the function declaration, the declared return type, and the body expression. It registers a requirement that the type of the body must fit the declared return type. For a module with imports, this stage can also bring in definitions and facts from dependency models.
3. **Build the type model.** The collector packages known types, definitions, uses, scopes, links between scopes, and pending type work into a `TModel`. A *calculator* derives a type when the necessary facts are available. A *requirement* checks a rule when its inputs are available.
4. **Solve the constraints.** TypePal builds a scope graph and uses it to find the definitions that a name can refer to. It registers calculators and requirements, and tries the ones that are ready. The main loop retries work as new facts arrive. It stops when the tracked state stops changing. For this example, the body has type `str`. The return requirement expects `int` and records a failure.
5. **Return diagnostics.** TypePal turns failures into messages and maps them back to physical source locations. The component attaches the messages to the module. The test sees `Return type int expected, found str` on line 2, columns 8–14. The valid control declares `int increment(int n)=n+1;` and returns an empty error list.

[Checker component and import handling](https://github.com/usethesource/rascal/blob/92135ec11c531a9d92697ba4ea158f16a496d119/src/org/rascalmpl/compiler/lang/rascalcore/check/Checker.rsc#L429) · [Return requirement](https://github.com/usethesource/rascal/blob/92135ec11c531a9d92697ba4ea158f16a496d119/src/org/rascalmpl/compiler/lang/rascalcore/check/CollectDeclaration.rsc#L682) · [Verified inputs and results](../experiments/checker-feasibility/checker-component-probe.json)

## Where the full driver fits

The full `check` driver resolves the module dependency graph before checking its components. It groups cycles and orders the groups by their dependencies. It also decides which previously saved type models it can reuse. After solving, it performs more checks, prepares the model for reuse, and writes a `.tpl` file.

The measured probe writes the sample files to `memory:`, parses each one, and supplies its tree to `rascalTModelComponent`. It measures two versions of the same pair of modules. One version has no imports. The other imports `Map` and supplies its saved type model. Both use the same module bodies. The comparison includes the component and its inputs. The full dependency graph and writes of `.tpl` files are outside the measured phases.

[Full driver](https://github.com/usethesource/rascal/blob/92135ec11c531a9d92697ba4ea158f16a496d119/src/org/rascalmpl/compiler/lang/rascalcore/check/Checker.rsc#L122) · [Milestone scope](DECISIONS.md#d34-first-small-module-checker-milestone)

## Current profile

The measurements use runtime commit `b93f2ee`, the pinned JVM checkout, and
TypePal 0.17.3. All phase runs used logical CPU 0. Each run checked one valid
module and one invalid module, then repeated the pair five times. The tables
report medians of those five warm pairs. The three runtimes returned the same
return-type error and source range.

### Check two modules with no imports

| Phase per warm pair | JVM | Native Rust | Wasm under Node |
| --- | ---: | ---: | ---: |
| Write source and configure paths | 3.62 ms | 0.22 ms | 0.26 ms |
| Parse the module text | 13.08 ms | 17.50 ms | 23.18 ms |
| Create module status and checker configuration | 6.30 ms | 3.33 ms | 3.28 ms |
| Find the module and retrieve its parse tree | 5.26 ms | 2.20 ms | 2.41 ms |
| Prepare the collector and load available import models | 5.28 ms | 4.08 ms | 3.78 ms |
| **Walk the tree and collect constraints** | **49.13 ms** | **240.18 ms** | **207.11 ms** |
| Build the type model | 9.24 ms | 4.03 ms | 4.94 ms |
| Construct the solver and its scope graph | 3.70 ms | 6.50 ms | 6.22 ms |
| Run the solver | 40.13 ms | 42.98 ms | 49.75 ms |
| Attach diagnostics to the module | 0.11 ms | 0.12 ms | 0.14 ms |
| **Total across phases** | **135.75 ms** | **319.01 ms** | **299.24 ms** |

The total uses the median of the pair totals. The solver rows below describe
work inside **Run the solver**.

| Solver step per warm pair | JVM | Native Rust | Wasm under Node |
| --- | ---: | ---: | ---: |
| Resolve initial names and schedule ready work | 23.64 ms | 31.68 ms | 35.68 ms |
| Retry pending work until stable | 0.60 ms | 0.78 ms | 0.85 ms |
| Finalize types and messages | 15.05 ms | 10.01 ms | 10.48 ms |
| Run validation hooks | 0.14 ms | 0.48 ms | 0.47 ms |

| Startup and first pair | JVM | Native Rust | Wasm under Node |
| --- | ---: | ---: | ---: |
| Load and initialize checker modules | 20.24 s | 29.04 s | 23.81 s |
| First pair after initialization | 9.88 s | 1.98 s | 2.81 s |
| Peak process RSS across all six pairs | 787 MiB | 1,678 MiB | 1,161 MiB |

The JVM column measures the import command after evaluator creation. Native
Rust and Wasm measure separate fresh loads with a trivial command. The Wasm
timer starts after the Wasm instance and source bundle are ready. Node's RSS
includes its own memory. These are single runs on one logical CPU.

The tree walk accounts for about 75% of a warm native pair and 69% of a warm
Wasm pair. The fixed-point loop uses less than 1 ms on every target.

### Check the same modules with `import Map`

The probe reads the original JVM `Map.tpl` and installs its type model for
each module. The read includes the local file read, decompression, binary decoding,
and type reification for the `ValueIO` call. The install makes the model
available to the collector. The checker then processes the imported
definitions as part of its normal work.

| Phase per warm pair | JVM | Native Rust | Wasm under Node |
| --- | ---: | ---: | ---: |
| Read the binary type model | 34.73 ms | 4.64 ms | 6.39 ms |
| Install the type model | 0.45 ms | 0.22 ms | 0.25 ms |
| Write source and configure paths | 3.59 ms | 0.23 ms | 0.29 ms |
| Parse the module text | 10.72 ms | 17.22 ms | 23.69 ms |
| Create module status and checker configuration | 8.03 ms | 3.12 ms | 3.00 ms |
| Find the module and retrieve its parse tree | 7.69 ms | 2.17 ms | 3.52 ms |
| Prepare the collector and load available import models | 12.41 ms | 9.80 ms | 14.95 ms |
| **Walk the tree and collect constraints** | **64.31 ms** | **246.17 ms** | **208.81 ms** |
| Build the type model | 9.04 ms | 12.35 ms | 17.60 ms |
| Construct the solver and its scope graph | 11.24 ms | 7.37 ms | 7.01 ms |
| **Run the solver** | **160.88 ms** | **165.31 ms** | **194.51 ms** |
| Attach diagnostics to the module | 0.13 ms | 0.12 ms | 0.14 ms |
| **Total across phases** | **337.81 ms** | **472.54 ms** | **484.37 ms** |

| Solver step per warm pair | JVM | Native Rust | Wasm under Node |
| --- | ---: | ---: | ---: |
| Resolve initial names and schedule ready work | 100.81 ms | 133.94 ms | 154.99 ms |
| Retry pending work until stable | 0.33 ms | 0.78 ms | 0.80 ms |
| Finalize types and messages | 62.38 ms | 29.75 ms | 38.61 ms |
| Run validation hooks | 0.16 ms | 0.48 ms | 0.43 ms |

The first pair after initialization took 10.25 s on the JVM, 2.07 s in native
Rust, and 2.96 s in Wasm. The first JVM parse accounts for 9.66 s of that
run. Peak process RSS was 846 MiB, 1,681 MiB, and 1,157 MiB, respectively.

With `Map`, the import adds more solver work on all three runtimes. Most of
that time goes to initial name resolution, scheduling, and finalization. In
Wasm, reading and installing the model takes about 7 ms per warm pair, while
the tree walk and solver together take about 403 ms.

### Native CPU samples

Samply recorded one first pair and sixteen warm pairs from the same native
`Map` benchmark at 299 Hz. The rows count samples with a matching function
anywhere on the stack. One sample can appear in several rows. The profiler
estimates the phase boundaries and excludes 100 ms on each side. Some
frames in the release build have no resolved function name.

| Function on the stack | Startup, 8,498 samples | First pair, 580 samples | Warm pairs, 2,270 samples |
| --- | ---: | ---: | ---: |
| Parser and grammar | 87% | 50% | 4% |
| Scope and import lookup | <1% | 10% | 34% |
| Pattern preparation and matching | <1% | 76% | 28% |
| Concrete syntax | 2% | 70% | 8% |
| Type, expression, or value copies | <1% | 9% | 20% |
| Allocation and release | 8% | 6% | 6% |
| Binary reader or decompression | <1% | <1% | <1% |

During native startup, parser scheduling and hash table growth were the
most frequent named leaf frames. The first pair also spent time computing
grammar restrictions for concrete patterns. In the warm checks, scope
lookup and pattern work appeared much more often than parsing or binary
model reads.

### Save and check in BetterRascal

Chromium loaded BetterRascal commit `cd4a442` and a checker-enabled SDK
built from runtime commit `b93f2ee`. A local HTTP server supplied the
files. The test saved one small module that imports `Map` and calls
`domain`. The timer starts just before the test sends the save shortcut
and stops when the editor reports the result.

| Save measurement | Time |
| --- | ---: |
| First save to the start of checking | 26.40 s |
| Start of checking to the first result | 3.22 s |
| First save to the first result | **29.62 s** |
| Median of five later saves | **397 ms** |
| Range of five later saves | 391–425 ms |

All six saves reported no errors. The browser loaded the checker workspace
once, on the first save. The browser recorded a request for `Map.tpl` on
each save. The request count does not show whether the response came from
the browser cache. This measurement covers the editor and one module. The
phase comparisons use two modules and measure the checker directly.

[Current inputs, per-run timings, memory measurements, and artifact hashes](../experiments/checker-feasibility/checker-current-profile.json)

A follow-up experiment measures how build-time parsing changes native
startup time and peak memory.
[Prepared checker startup](CHECKER_PREPARED_STARTUP.md)

## Earlier phase timings

Each value measures a pair of checks, one valid module and one invalid module.
Each target ran one first pair, then five more pairs in the same process.
The tables use the median of those five warm pairs. All targets ran on the
same logical CPU, one at a time.

| Measured phase | JVM | Native Rust | Wasm under Node |
| --- | ---: | ---: | ---: |
| Write source and configure paths | 1.91 ms | 0.22 ms | 0.26 ms |
| Parse the module text | 12.73 ms | 16.10 ms | 23.40 ms |
| Create module status and checker configuration | 2.87 ms | 3.09 ms | 3.13 ms |
| Find the module and retrieve its parse tree | 7.60 ms | 2.01 ms | 2.23 ms |
| Prepare the collector and load available import models | 2.40 ms | 3.86 ms | 3.55 ms |
| **Walk the tree and collect constraints** | 54.88 ms | 228.10 ms | 199.99 ms |
| Build the type model | 9.83 ms | 3.69 ms | 3.91 ms |
| Construct the solver and its scope graph | 6.88 ms | 6.10 ms | 5.85 ms |
| **Run the solver** | 53.93 ms | 40.42 ms | 48.70 ms |
| Attach diagnostics to the module | 0.09 ms | 0.11 ms | 0.15 ms |

The median total across the measured phases was **151 ms on the JVM,
302 ms in native Rust, and 290 ms in Wasm**. Each total is the median of the
per-pair totals. It can differ from the sum of the row medians.

The following rows show work inside **Run the solver**. That parent
measurement also includes the instrumented solver's timing output.

| Measured phase | JVM | Native Rust | Wasm under Node |
| --- | ---: | ---: | ---: |
| Resolve initial names and schedule or run ready constraints | 29.22 ms | 29.64 ms | 35.54 ms |
| Repeat pending work until the tracked state stops changing | 0.51 ms | 0.73 ms | 0.81 ms |
| Finalize types and messages | 16.25 ms | 9.22 ms | 10.58 ms |
| Run final validation hooks | 0.16 ms | 0.45 ms | 0.46 ms |

[Raw measurements and artifact hashes](../experiments/checker-feasibility/checker-phase-timings.json)

### Findings from the earlier runs

**For repeated checks, start with the tree walk that collects constraints.**
It takes about three quarters of measured native Rust time and two thirds of
Wasm time in this probe. It is about four times slower in native Rust than
on the JVM. A profile limited to `collect(...)` can show how much of the
gap comes from scope and overload lookup, concrete pattern matching, or
another interpreter operation.

**The fixed-point loop is small on these inputs.** The solver resolves
names and tries ready constraints before that loop. It also finalizes the
model and diagnostics after the loop. A larger module with dependencies
can shift the balance.

**The first check has a different cost.** After the checker modules loaded,
the first pair spent **9.33 s in the JVM parse phase**, out of 9.63 s across
the measured phases. The native Rust and Wasm parse phases took 21 ms and
31 ms. Their first tree walks took **1.61 s** and **2.27 s**, respectively.
A phase-specific profile can identify the operations responsible for those first-use costs.

For a fresh session, the earlier initialization study measured about 8.6 s on the JVM, 24.9 s in native Rust, and 23.2 s in Wasm under Node. These figures come from separate runs. In the native startup profile, parsing appeared in 87% of samples. Full module parsing appeared in 66%. Those figures describe loading the checker and its dependencies.

The earlier native profile of repeated checks found scope or import lookup in 39% of sampled stacks. Concrete matching appeared in 13% and parser or grammar code in 5%. The groups overlap. These percentages describe where the evaluator spends time across phases. The phase table measures elapsed time at specific points in the Rascal code.

[Startup and repeated-check profiles](CHECKER_FEASIBILITY.md)

## Earlier larger examples

### SpaceTime QL through the full JVM checker

The entry point was `spacetime::demo::ql::App` in the original SpaceTime
checkout. The probe used Rascal 0.43.0 and the library artifacts from the
SpaceTime project configuration. It wrote project models to a fresh
`memory:` cache. The installed Rascal and Salix library models were available.

The first check took **62.2 s after the checker loaded**. A second check
with another empty cache in the same JVM took **41.0 s**. The checker
timed 17 SpaceTime source components. Its first verbose log reports about
**30.0 s of CPU time** across those components. The full 62.2 s is elapsed
time and also covers work outside those component timers. The two clocks
do not give a separate time for parsing or saving models.

| Source component | First check, checker CPU time |
| --- | ---: |
| `spacetime::VM` | 4.84 s |
| `spacetime::core::Trace` | 3.09 s |
| `spacetime::view::View` | 3.08 s |
| `spacetime::view::TraceCache` | 2.97 s |
| `spacetime::demo::ql::App` | 2.12 s |

Both checks completed with one type error. The release checker could not
resolve the two-argument call to `min` in `Trace.rsc`, line 88. A third
call with the second cache raised `EmptyList`, so there is no successful
cache-reuse time for this probe. The cause of that exception is unknown.
This is a full JVM driver measurement. The native Rust and Wasm milestone
covers the checker component.

### Four modules in one import cycle

The controlled example has four modules, 65 function declarations, and 32
calls to functions from imported modules. The checker processes the four
modules as one component. One function returns a string where it declares
an integer. The check must report that error with a six-character range
in `Bench0.rsc`.

The pinned JVM takes about two seconds per check after the first pass.
The example supplies the four parse trees and the import edges to the
same component used for the small-module measurements. The production
native run reaches the limit of eight active `try` statements during
solving. A separate diagnostic build with a limit of 16 completes the
checks. Its deepest recorded native nesting is 14.

The table shows the mean of the second and third checks in each process.
The Rust and Wasm columns are from the isolated 16-try builds.
All three targets reported the expected error in all three checks.

| Phase | Pinned JVM | Native Rust trial | Wasm trial under Node |
| --- | ---: | ---: | ---: |
| Parse four modules | 66 ms | 84 ms | 99 ms |
| Walk the trees and collect constraints | **1.23 s** | **9.88 s** | **7.58 s** |
| Run the solver | 0.79 s | 2.05 s | 1.97 s |
| ↳ Initial lookup and constraint scheduling | 0.70 s | 1.93 s | 1.85 s |
| ↳ Repeat pending work until stable | 0.16 ms | 0.35 ms | 0.35 ms |
| Whole checker component | **2.07 s** | **11.97 s** | **9.59 s** |

The gap in tree collection grows on this example. It accounts for most
of the extra component time in the Rust and Wasm trials. The solver also
takes longer. Its extra time appears mostly in initial lookup and
constraint scheduling. This example contains only one import cycle and
simple functions. The measurements do not predict a SpaceTime runtime.

[Input programs, per-run timings, and diagnostics](../experiments/checker-feasibility/checker-larger-cases.json)

### Inside tree collection

The follow-up profile covers the second and third tree walks of the
four-module case. It excludes checker initialization, parsing, and solver
execution. Samply collected 3,514 native samples in the isolated 16-try
build. Java Flight Recorder collected 91 JVM execution samples from the
same phase. Both runs reported the expected return-type error.

| Native operation in the sampled stack | Samples | Share |
| --- | ---: | ---: |
| Scope and import lookup | 1,579 | 45% |
| Resolve imported function candidates | 991 | 28% |
| Prepare patterns | 1,274 | 36% |
| Prepare concrete syntax patterns | 641 | 18% |
| Execute matchers | 159 | 5% |

Each row counts a sample once. The rows overlap. For example, pattern
preparation can look up a binding or check an import collision.

The baseline profile shows a specific lookup cost in `imported_function`. Import resolution
and cloning of types, expressions, or values appear together in 482 samples.
When imports left the order of overloads uncertain, the resolver used
`Arc::make_mut` to mark a candidate. Setting the flag could copy the
function and its body. A trial put the flag on the resolved candidate and
shared the original function. The dispatcher could still reject a call
when it reached a matching candidate with uncertain order.

The before-and-after runs used the same four-module case and the same
diagnostic limit of 16 active `try` statements. Each process ran three
checks. The table uses the mean of checks two and three from two native
processes per build and one Wasm process per build.

| Phase | Native before | Native after | Wasm before | Wasm after |
| --- | ---: | ---: | ---: | ---: |
| Walk the trees and collect constraints | 10.58 s | **6.13 s** | 8.86 s | **6.49 s** |
| Whole checker component | 12.75 s | **8.03 s** | 11.21 s | **8.63 s** |

The native component took 37% less time. The Wasm component took 23%
less time. The before and after builds on each target produced the
same diagnostic and interruption poll count.
[Benchmark observations](../experiments/checker-feasibility/checker-candidate-performance.json)

A separate trial compared concrete-pattern text and hole names by reference
and checked the resolved hole types before it copied any fragments. A cache
hit also shared the immutable child patterns. Matching used the current input
to bind each capture.

| Warm native phase | D35 baseline | Borrow cache key | Also share child patterns |
| --- | ---: | ---: | ---: |
| Walk the trees and collect constraints | 6.08 s | 5.62 s | **5.01 s** |
| Whole checker component | 8.02 s | 7.44 s | **7.05 s** |

Each version ran in one isolated process with the 16-active-`try` limit.
The figures are the means of the second and third checks. The expected
diagnostic and interruption-poll count match across all three versions.
[Run data and concrete visit benchmark](../experiments/checker-feasibility/checker-pattern-performance.json)

On the JVM, 44 of 91 samples include Vallang type operations. Of 28 samples
that end in `HashMap.getNode`, 26 come from Vallang's type store. They
include alias, datatype, constructor, and keyword lookups. The JVM result
is a small sample from a different profiler.

[Import resolver](../src/session/modules.rs) · [Concrete pattern preparation](../src/session/concrete.rs) · [Collected profiles and counts](../experiments/checker-feasibility/checker-collector-profile.json)

### Local variable reads

The evaluator now returns an unambiguous local variable as soon as it
finds the binding. Its short lookup stops when an import or the REPL's
external module can affect the result. Calls and constructor names still
use the existing resolution path when they require it.

A loop of 30,000 calls reads variables through nested blocks. Native Rust
improved from 199 ms to 175 ms. Wasm under Node improved from 1.07 s to
0.93 s. These are medians of three runs per build. All runs returned the
same result and checked for interruption the same number of times.

The native four-module check varied between processes. Its warm
component means were 8.69 s and 5.89 s before the change, and 6.36 s
and 6.08 s after it. One comparison improved and the other slowed.
This run does not establish a checker-wide speedup.
[Loop and checker results](../experiments/checker-feasibility/checker-lexical-performance.json)

## Reproduce the comparison

Prepare the pinned Rascal checkout, TypePal sources, and JVM classpath. Build
the release native probe and the Wasm library with the commands in the
experiment guide. Run these commands from the repository root.

```sh
python3 experiments/checker-feasibility/phase_timings.py --cpu 0 --startup
python3 experiments/checker-feasibility/phase_timings.py --cpu 0 --map-model
python3 experiments/checker-feasibility/sample_checker.py --cpu 0
```

Use a CPU number in the process affinity mask. The script writes the
instrumented sources, logs, and JSON to `experiments/checker-feasibility/build/`.
It checks the returned diagnostics against the saved JVM result before it
accepts the measurements. The last command uses the generated `Map` workspace
and requires Samply with Linux performance-event access.

For the editor measurement, install the BetterRascal development dependencies
and build the editor with the checker-enabled SDK. Run the browser probe with
the BetterRascal directory and a path for its JSON output.

```sh
python3 scripts/package.py --checker
npm --prefix ../BetterRascal run build -- "$PWD/dist/runtime"
node experiments/checker-feasibility/profile_betterrascal.cjs ../BetterRascal /tmp/betterrascal-checker-profile.json
```

[Experiment setup](../experiments/checker-feasibility/README.md)

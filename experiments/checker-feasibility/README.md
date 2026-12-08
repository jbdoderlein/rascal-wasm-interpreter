# Checker feasibility study

The user requested this study on 2026-11-19.
Use the pinned Rascal checker as a language-coverage target for the browser runtime.
This study does not select a new checker architecture or add editor diagnostics.
Keep source inspection, syntax preparation, module loading, and successful type checking as separate results.
Do not treat an import graph or a successful parse as evidence that the checker executes.

The reference checkout is optional and ignored. Fetch it with `python3 scripts/fetch-references.py rascal`.
The checker uses Rascal revision `01991b1c25ea380044ce082eac799ac8ab44cccc` and TypePal `0.17.4`, as specified in its POM ([D44](../../docs/DECISIONS.md#d44-rascal-reference-revision-01991b1c25)).
The current Java language server is an integration reference, not a pinned execution oracle.

## Reproduce

Use Linux, Rust, Python 3, Git, Java 11 or later, Maven, and the selected TypePal artifact.
The native runner uses RLIMIT_AS. Its address-space bound is not a measured Wasm memory requirement.

```sh
python3 scripts/fetch-references.py rascal
python3 experiments/checker-feasibility/prepare.py
cargo build --locked --release --example checker_probe
python3 experiments/checker-feasibility/run.py
python3 experiments/checker-feasibility/run_followup.py
python3 experiments/checker-feasibility/run_features.py
python3 experiments/checker-feasibility/run_grammar.py
```

`prepare.py` accepts `--typepal-jar /path/to/typepal-0.17.4.jar`.
It defaults to the Maven cache and verifies the recorded SHA-256.
Maven compilation below downloads that dependency if it is absent. Run preparation again afterward.
The script generates `build/checker-browser-workspace.json` for Wasm execution.
That copy uses monotonic elapsed time in the checker log and removes an unused
save timer. Use `build/checker-workspace.json` for comparisons with the original
checker. [D32](../../docs/DECISIONS.md#d32-browser-checker-timing)

Build the pinned JVM and its classpath from the repository root:

```sh
mvn -B -f references/rascal/pom.xml \
  -Drascal.compile.skip -Drascal.tutor.skip -DskipTests -Dlicense.skip=true \
  compile dependency:build-classpath \
  -Dmdep.outputFile="$PWD/experiments/checker-feasibility/build/classpath.txt"
python3 experiments/checker-feasibility/run_jvm.py
python3 experiments/checker-feasibility/run_jvm.py feature-cases.json
```

The JVM helper is generated from `experiments/reference/ReferenceProbe.java` with a new class name and exception stack traces.
It verifies that Evaluator loads from the pinned source build.
The native source probes do not execute module initializers. The separate load probes can execute initializers if preparation succeeds.
The checker JVM cases use memory-backed source and generated-resource locations.

To verify initialization, run the unchanged generated Checker workspace in both runtimes.
Each run allows 300 million interruption polls.

```sh
cargo build --locked --release --example checker_probe
cargo build --locked --release --lib --target wasm32-unknown-unknown
workspace=experiments/checker-feasibility/build/checker-workspace.json
timeout 85s prlimit --as=3221225472 --core=0 \
  target/release/examples/checker_probe load "$workspace" 'true;' 300000000
timeout 110s node --wasm-max-mem-pages=32768 experiments/repeated-syntax-types/wasm.cjs "$workspace"
```

Use the generated solver workspaces to check the two small Rascal modules
with `rascalTModelComponent`.
The expected result contains an empty list for the valid module and one return
type error for the invalid module. The error starts at offset 30 and has length 6.
[JVM results](checker-memory-jvm.json)

```sh
study=experiments/checker-feasibility/build
command='solverResults();'
timeout 85s prlimit --as=3221225472 --stack=2097152 --core=0 \
  target/release/examples/checker_probe load "$study/checker-solver-native-workspace.json" "$command" 300000000
timeout 110s node --wasm-max-mem-pages=32768 experiments/repeated-syntax-types/wasm.cjs \
  "$study/checker-solver-browser-workspace.json" "$command"
```

The solver passes with the production limit of eight active try statements.
The generated `checker-memory-*-workspace.json` workspaces retain the full
driver probe. Its `.tpl` persistence is deferred.
[Component results](checker-component-probe.json)

Use the same initialization probe for CPU sampling. Use one permitted CPU
to keep the Samply buffers within the system limit.

```sh
CARGO_TARGET_DIR=target/checker-sampling CARGO_PROFILE_RELEASE_DEBUG=1 \
  RUSTFLAGS=-Cforce-frame-pointers=yes cargo build --locked --release --example checker_probe
taskset -c 0 samply record --rate 199 --save-only --unstable-presymbolicate \
  -o /tmp/rascal-checker-init-sample.json.gz -- prlimit --as=3221225472 --core=0 \
  target/checker-sampling/release/examples/checker_probe load "$workspace" 'true;' 300000000
```

The JVM comparison uses the basic evaluator in a fresh process for each sample.
Its timer starts after evaluator setup and stops after the Checker import and
the `true;` command. GNU time measures peak resident memory for the Java process.

## Results

- [Checker initialization](checker-initialization.json) records the successful native Rust and Wasm runs of the unchanged Checker workspace. The runs load the active Checker and evaluate `true;`.
- [Startup comparison](checker-startup-performance.json) records fresh JVM imports and the native startup profile.
- [First checker call](checker-execution-frontier.json) records the Rust diagnostic and the JVM results for small modules.
- `dependencies.json`: static closure and source hashes.
- `preparation-results.json`: 80 bounded individual-source preparation attempts.
- `higher-budget-results.json`: follow-up for the three initial interruption bounds.
- `group-results.json`: complete Checker and Summary preparation/load frontiers.
- `load-controls.json`: three successful unchanged module loads.
- `feature-cases.json`, `feature-results.json`, `feature-rust-results.json`: JVM/native language comparisons.
- `fragment-cases.json`, `fragment-results.json`: module syntax reductions.
- `summary-frontier.json`: original Summary and a preparation-only local-memo reduction.
- `grammar-results.json`: grammar API contract and rules-only probes.
- `checker-jvm-cases.json`, `checker-jvm-results.json`: imports and five checker behavior checks.
- `environment.json`: runtime revision, probe/source hashes, compiler version, and host bounds.

The 2026-11-22 scan reports 31 own-source syntax acceptances, 45 own-source blockers, and four budget limits.
All four budget limits reach explicit preparation diagnostics in the higher-budget pass.
The combined result is 31 accepted and 49 blocked sources. Acceptance does not establish executable checker support.
Checker stops at its `bootstrapParser` tag. Summary stops at its local annotated helper.
The JVM passes all 12 checker harness cases and eight reduced feature cases.
The runtime passes seven of those eight reduced cases. Multi-column relation selection remains unsupported.

`coverage-refresh.json` records the refresh commands, baseline runtime revision, and artifact hashes.
The selected next milestone is [official Module-tree parity](../../docs/CHECKER_MILESTONE.md).

See [the study report](../../docs/CHECKER_FEASIBILITY.md), [language audit](language-audit.md), and [dependency audit](dependency-audit.md).
Raw generated inputs, extracted upstream sources, JVM classes, and logs stay in ignored `build/`.
The default SDK omits the checker sources. `scripts/package.py --checker`
adds the pinned browser checker and its source notices. See
[the packaging guide](../../docs/PACKAGING.md#optional-checker).

`runtimeCommit` identifies the unchanged interpreter baseline. The new study probe is identified separately by its source hash.
The current refresh changes probe records, reviewed expectations, documentation, and the plan. The production interpreter is unchanged.

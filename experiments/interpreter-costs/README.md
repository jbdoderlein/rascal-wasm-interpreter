# Interpreter costs outside concrete pattern preparation

This experiment analyzes CPU stacks from the production Wasm runtime.
It makes no runtime or Rascal source changes.
It reuses the actual SpaceTime browser harness and enables Chromium CPU sampling.

Run from the repository root:

```sh
PERF_OUTPUT=experiments/interpreter-costs/run-1 node experiments/runtime-performance/browser.cjs
PERF_OUTPUT=experiments/interpreter-costs/run-2 node experiments/runtime-performance/browser.cjs
PERF_OUTPUT=experiments/interpreter-costs/run-3 node experiments/runtime-performance/browser.cjs
python3 experiments/interpreter-costs/analyze.py
```

Each run uses a fresh browser context and four checkbox changes.
The analyzer selects only the runtime worker's event profile.
It excludes idle time, resource-worker activity, startup, and stacks outside the Wasm callback.
It then removes stacks with `concrete_template` or `concrete_pattern` frames.
This separates the remaining interpreter work from the previously measured pattern preparation.

The analysis provides two separate views:

- Operation owners select the nearest recognized operation in each stack, from leaf toward root.
- Leaf operations classify only the sampled executing function, such as allocation, copying, or comparison.

Each view is a disjoint partition of the remaining samples.
Do not add percentages from the two views.
Helper context percentages are inclusive. They can overlap owner and leaf categories.
The classification rules are explicit in `analyze.py`.

These are CPU sample estimates, not function stopwatches or instruction counts.
Compiler inlining and unresolved frames limit attribution.
A missing helper frame does not establish zero execution cost.
The short runs support broad priorities. Small percentage differences are not decisive.

`summary.json` contains aggregate and per-run measurements, function names, profile hashes, and classification details.
The raw profiles are ignored generated output. The summary and browser timing records remain available.
The [report](../../docs/INTERPRETER_COSTS.md) explains the findings and source paths.

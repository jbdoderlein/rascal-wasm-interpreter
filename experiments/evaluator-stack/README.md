# Evaluator stack experiment

See [the task report](../../docs/tasks/EVALUATOR_STACK_CASES.md) for cases, commands, results, and limits.

Run native debug with a 2 MiB thread:

```sh
python3 experiments/evaluator-stack/run.py --backend native --profile debug --stack-bytes 2097152 --expected-limit 64 --depths 32 48 64 128 256
```

Run the same command with `--profile release` for the release build.
Use `--family loop-block` to select the loop/block cases.
Use `--backend wasm --wasm web/rascal_wasm_interpreter.wasm` for an existing Wasm artifact.
The expected limit changes assertions. It does not change the runtime policy.

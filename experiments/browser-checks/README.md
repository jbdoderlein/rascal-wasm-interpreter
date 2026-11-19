# Browser REPL checks

Build the runtime before executing the checks:

```sh
./scripts/build-repl.sh
npm ci --prefix experiments/browser-checks
node experiments/browser-checks/run.cjs
```

The checks launch installed Chromium at `/usr/bin/chromium` in headless mode.
Set `CHROMIUM_PATH` if its location differs.
The test starts `scripts/serve-repl.py` on an available loopback port.
It also checks that a server without isolation headers produces a clear error.
It closes the browser and server after the test.
No browser binary download is required when Chromium is already installed.

The result report and desktop/mobile screenshots are written to `artifacts/`.
These generated files are outside version control.
The check count covers user interactions, results, closures and captured variables, collections, constructors, control flow, assignment side effects, terminal keyboard controls, multiline continuation, history, draft restoration, text copying, transcript clearing, interruption with retained session state, reset, isolation errors, and layout assertions.

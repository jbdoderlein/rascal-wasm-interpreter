# Project resource IO capability probe

This independent probe tests the confirmed D21 execution boundary in Chromium.
It uses a synchronous JavaScript host-call simulation. It does not load Wasm or Rust.
It does not select a production interface.
All probe files are in this directory. No production or reference files changed.

Run this command from the repository root:

```sh
node experiments/project-resources/run.cjs
```

The runner uses `betterrascal/node_modules/playwright` and `/usr/bin/chromium`.
Set `CHROMIUM_PATH` to use another Chromium executable.
The runner starts a local HTTP server on an available port.
The server supplies COOP `same-origin` and COEP `require-corp` headers.
The runner replaces `results.json` with the result of each run.
A failed assertion gives a nonzero exit status.

## Files

| File | Purpose |
| --- | --- |
| `run.cjs` | HTTP fixtures, Chromium tests, time limits, cleanup, and result capture |
| `index.html` | Page controls, interrupt flag, worker ownership, and test access |
| `protocol.js` | Probe constants for the shared channel |
| `interpreter.js` | Synchronous read call and persistent statement counters |
| `io.js` | Asynchronous fetch, chunk publication, and fetch cancellation |
| `results.json` | Recorded checks, browser version, events, requests, and cleanup |

## Probe protocol

The page owns two dedicated workers. A MessageChannel connects them.
The interpreter worker sends a URL and a new shared response buffer for each read.
The page receives the same buffer so it can interrupt the blocked caller directly.
The IO worker fetches the URL only after the read request arrives.

Each response buffer contains a 16-byte header and a 4,096-byte payload.
The four header fields are state, chunk length, HTTP status, and chunk count.
States are EMPTY, DATA, DONE, HTTP, FAILED, and CANCELED.
The IO worker copies one chunk, then atomically changes EMPTY to DATA.
The interpreter copies that chunk, then changes DATA to EMPTY.
The IO worker uses `Atomics.waitAsync` for backpressure. Its event loop remains available for cancellation.
Only the interpreter worker uses blocking `Atomics.wait`.

The host call keeps its JavaScript stack while it waits.
A local object survives the call. Session counters mark statements before and after each read.
The caller does not replay evaluation. Successful reads increment both counters once.
Failed reads increment only the counter before the read. Later reads retain these counters.

The page shares a separate four-byte interrupt flag with the interpreter worker.
This matches the existing interrupt flag shape. It does not connect to the production flag.
To interrupt, the page sets that flag, marks the response CANCELED, and notifies the caller.
The page also sends cancellation directly to the IO worker, which aborts fetch through AbortController.
The blocked interpreter event loop does not process that cancellation message.

Each request has its own fixed-size response buffer. A later read never reuses a canceled buffer.
Atomic publication cannot replace CANCELED with a successful response state.
After each canceled fetch, the probe injects a late completion against its old buffer.
The runner checks that publication fails while the next read is still pending.
The server also attempts its delayed response after the client connection closes.
The injected completion tests a race that fetch cancellation normally prevents from reaching JavaScript.

## Executed checks

The final recorded run passed nine checks in Chromium 157.0.8103.78:

1. Cross-origin isolation is active. No data request occurs before a read.
2. A delayed 97-byte read returns exact bytes. The page processes timers and a button click during the wait.
3. A delayed 1,048,613-byte read returns exact bytes through 257 chunks. The shared payload remains 4,096 bytes.
4. HTTP 404 returns `HTTP404`.
5. HTTP 500 returns `HTTP500`.
6. A disconnected HTTP request returns `FetchFailed`.
7. Interrupt during the header wait returns `Interrupted`. Fetch aborts, and the next read returns exact bytes.
8. Interrupt after consumption of 13 body bytes returns `Interrupted`. Fetch aborts, and the next read returns exact bytes.
9. The server observes both canceled connections close before response completion. It later attempts both delayed responses.

Both interruption checks also reject an injected late completion during the next read.
Each successful read checks both statement counters and the local object.
Both caller wake times were below 0.1 ms in the final run.
Both fetch abort times were below 0.3 ms. These values are observations, not latency guarantees.
The runner enforces a 500 ms limit for each wake and fetch abort.
It also checks prompt connection closure at the server.

Each host call and fetch has an eight-second limit. Each browser test wait has a ten-second limit.
The caller polls at intervals of at most 50 ms and rejects files larger than two MiB.
A 60-second watchdog closes Chromium and its server connections if the run stalls.
The runner terminates both workers, closes Chromium, clears server timers, and closes the server.
The final report records a closed browser, a closed server, and zero pending server timers.

## Limits and interface observations

This result establishes the browser capability for the selected two-worker design.
It does not establish production Rust integration, Wasm memory access, or Rascal semantics.
The probe tests raw bytes. It does not test text decoding or parser source locations.
It does not implement project URI resolution, path validation, directory operations, indexes, metadata, caching, or persistence.
It does not run SpaceTime. The coordinator verifies SpaceTime separately.

The shared response allocation is bounded. The caller collects the complete file in ordinary worker memory.
Browser fetch can also buffer received bytes internally. This probe does not measure that memory.
The oversize and deadline error paths exist, but this run does not test them.
No unresolved failure remains in the nine executed checks.

Production integration must map this capability to the confirmed runtime requirements.
In particular, the synchronous host import, byte ownership, error mapping, and channel lifetime need implementation review.
`Atomics.waitAsync` is available in the tested Chromium. Other browsers were not tested.
The constants and message fields in this directory remain probe details.
No production interface changed or was selected.

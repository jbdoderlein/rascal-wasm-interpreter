# Private packages

D28 confirms this repository split. No remote or public package registry is required.
The runtime repository builds the SDK. `../BetterRascal` builds the IDE from that SDK.
Both source repositories can remain private. A public Pages site exposes all deployed assets.

## Build the runtime

Install Rust with the `wasm32-unknown-unknown` target, Python 3.11 or later, and Node.js.
Build the core archive:

```sh
python3 scripts/package.py
```

The output is `dist/runtime/` and `dist/archives/rascal-wasm-runtime-<version>.tar.gz`.
The runtime enables static Content and interactive Content support.
It does not include Salix or SpaceTime library sources or assets by default.
The standard library is embedded in Wasm. The archive also retains its source and notices.
A source module can still require an unsupported native service.

Select optional library packs explicitly:

```sh
python3 scripts/package.py --library salix --library spacetime
```

The output also contains `dist/libraries/salix/` and `dist/libraries/spacetime/`, with separate archives.
SpaceTime selects its Salix dependency. `dist/archives/checksums.json` records archive hashes.
Each runtime manifest records the hashes of its packaged files.
Each library has a manifest for its module, asset, and project roots.
Module source is fetched on demand through those roots.
A pack does not establish full language support for every module it contains.
The tested SpaceTime QL adaptation is in the standalone example source snapshot.

### Optional checker

Fetch the pinned Rascal checkout and build it before you build a checker SDK.
The Maven build puts TypePal in the default local repository. It also runs the
pinned checker on the standard library and writes the type model files to
`references/rascal/target/classes/rascal/` ([D44](DECISIONS.md#d44-rascal-reference-revision-01991b1c25)).
The library check takes several minutes.

```sh
python3 scripts/fetch-references.py rascal
mvn -B -f references/rascal/pom.xml -Drascal.tutor.skip -DskipTests -Dlicense.skip=true compile
python3 scripts/package.py --checker
```

The package records the checker entry in `dist/runtime/manifest.json`. The
`dist/runtime/checker/` directory contains the checker in two forms, source
records, and upstream notices. See [D73](DECISIONS.md#d73-standalone-checker).

| Manifest entry | Files | Use |
| --- | --- | --- |
| `checker` | `workspace.json`, `modules.prepared` | The interpreter runs the checker sources ([D36](DECISIONS.md#d36-optional-betterrascal-checker)) |
| `compiledChecker` | `checker.wasm` | The compiled checker, without an interpreter |

The two forms use the same type models. BetterRascal uses the compiled
checker. It enables its opt-in control when the manifest contains that entry,
and fetches the file on the first browser save after opt-in. The compilation
needs about 3 minutes.
The SDK includes JVM type model files for standard-library modules whose
source matches the pinned SDK source. The checker requests these files on
demand. See [D37](DECISIONS.md#d37-jvm-compatible-type-model-files).

The browser copy qualifies the list-relation and subtype queries that the
checker uses to match generic types. It also qualifies the overload filters
`filterOverloadsByAType` and `filterAndRetypeOverloads`. These calls use the
declarations in `ATypeUtils` and `AType` when the checker has several
inherited copies.

With the interpreter, SDK callers can pass `modelOutput=|memory:///Main.tpl|`
to `checkSavedModule` to write the prepared model of the entry module. Use
`ValueIO` to read the file in the same session. BetterRascal's save action
uses diagnostic mode.

Start the compiled checker as an application with its expression
`checkerApplication()`. A `content` request checks one module. Its path is `/`
and the name of the module. Its parameters are the texts of the saved modules:

```js
const checker = new RascalRuntime({
  wasmURL: new URL('./checker/checker.wasm', runtimeURL).href,
  projectRoots: { 'checker-models': new URL('./checker/models/', runtimeURL).href },
});
await checker.ready;
const { preview } = await checker.evaluate({
  source: 'checker:///start', code: 'checkerApplication()', captureContent: true,
});
const { output, diagnostic } = await checker.content({
  op: 'request', handle: preview.handle, path: '/Main', parameters: { Main: 'module Main' },
});
```

A `diagnostic` ends the application. Evaluate the expression again before the
next check. On success, the final output line is a JSON object with `diagnostics`,
`types`, and `definitions` arrays. A type entry contains `source`, `offset`,
`length`, and `type`. A definition entry gives the reference range and a
`target` object with the definition range. Both ranges contain `source`,
`offset`, and `length`. Offsets and lengths count Unicode scalar values.
Definition links point to files in the checked workspace.

## Release the SDK and update BetterRascal

Install the checker build dependencies listed above. Install Git, GitHub CLI,
Node.js, npm, and Chromium. Set `CHROMIUM_PATH` if Chromium is installed at a
different path from `/usr/bin/chromium`. Sign in with `gh auth login` and
provide push access to both private repositories.

Push the source commits for both repositories before the release. The script
builds from `origin/main` in temporary worktrees. It accepts a local `main`
that matches or is behind `origin/main`. Fetch missing commits before you
start.

```sh
python3 scripts/release-sdk.py 0.1.9 --dry-run
python3 scripts/release-sdk.py 0.1.9
```

Use `--ide PATH` if BetterRascal is in a directory other than
`../BetterRascal`. Dry run checks the repository and version information
without building the SDK. The release builds the checker-enabled archive,
tests the extracted archive in BetterRascal, and publishes two verified
assets. It then pushes the version and checksum pin together. The
BetterRascal push starts the Pages workflow.

If publishing stops partway through, run the same command with the same
version from the same two clones. The script keeps the tested archive,
checksum, and commit IDs under `sdk-releases/v<version>/` in the runtime's
local Git directory. It verifies assets that GitHub already has before it
uploads missing draft assets or pushes the IDE pin. If a remote branch
moves away from the prepared commits, the script stops.

The script pushes the release commits from the temporary worktrees. Bring
those commits into your regular checkouts with `git pull --ff-only` when
you are ready.

## Build BetterRascal

```sh
cd ../BetterRascal
npm ci
npm run build -- ../rascal-wasm-interpreter/dist/runtime
npm start
```

This build has no optional libraries. To include a pack:

```sh
npm run build -- ../rascal-wasm-interpreter/dist/runtime \
  --library ../rascal-wasm-interpreter/dist/libraries/salix
```

Select both packs when adding SpaceTime. See the IDE README for its build and test commands.
The IDE build requires no Rust installation, parent source tree, or reference checkout.
An extracted runtime archive supplies the same build input.

## Use the runtime directly

Import `RascalRuntime`, `mountContent`, `launchSalix`, and `wasmURL` from `runtime/index.js`.
Keep the runtime directory intact. Supply application sources through `moduleRoots` or an explicit workspace.
Configure optional pack `assetRoots` and `projectRoots` when the application requires them.
The browser adapter does not select a Salix asset directory implicitly.
See [the adapter API](../browser/README.md) and [the standalone examples](../examples/standalone/README.md).

## Hosting and isolation

Serve Wasm with `Content-Type: application/wasm`. Serve ES modules with a JavaScript MIME type.
The parent page requires these response headers:

```text
Cross-Origin-Opener-Policy: same-origin
Cross-Origin-Embedder-Policy: require-corp
```

The runtime requires `crossOriginIsolated` and `SharedArrayBuffer`.
Interruption and synchronous resource reads use this shared memory.
Use the supplied development servers to set the headers locally.
GitHub Pages does not provide direct control of these headers.
BetterRascal supplies an isolation service worker for GitHub Pages. A first visit reloads once before editor startup.
See its `docs/GITHUB_PAGES.md` for deployment and browser requirements.

## Source and reference records

`stdlib/` and `libraries/` retain pinned sources, original notices, and provenance manifests.
The prepared QL source snapshots retain the approved browser adaptations.
The reference Git submodules are removed after verification.
Optional JVM comparison tooling requires separate pinned checkouts. See `experiments/README.md`.
Archived measurements retain the source paths and commands used at the time.
They do not establish that an old command works unchanged with this package layout.

The original interpreter code is licensed under MIT. See [LICENSE](../LICENSE).
Copied upstream code retains its own license. The SpaceTime project license remains unresolved for public redistribution.
See [the notices](../THIRD_PARTY.md).

## Executed checks on 2026-11-19

- All 551 all-feature native tests pass with the owned sources.
- All 539 default-feature native tests pass after reference removal.
- All 2,353 Wasm checks pass against the packaged artifact.
- A clean source export passes offline Cargo checks for all targets and features.
- An isolated IDE source export builds against an extracted runtime archive without Rust or sibling source checkouts.
- The extracted SDK passes Chromium checks for file hashes, exports, standard-library use, dynamic grammar use, lazy imports, and preserved interrupt context.
- Counter, plain QL, seven SpaceTime interactions, and 12 application document checks pass in Chromium.
- Packaging and example Python syntax and Rust formatting checks pass.
- BetterRascal passes nine build checks, the SDK smoke check, 87 IDE browser checks, and 16 Salix preview cases.
- The IDE rejects SpaceTime without Salix. A combined-pack build passes its manifest and root checks. Full SpaceTime execution through the IDE remains unchecked.

Run `npm ci`, then `npm test` and `npm run test:package` after building the SDK.
These checks do not establish a GitHub Pages deployment or complete SpaceTime feature coverage.

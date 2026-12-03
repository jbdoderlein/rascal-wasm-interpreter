# Dr Ambiguity in the browser

This example runs Dr Ambiguity through Salix and Wasm.
Dr Ambiguity diagnoses ambiguous grammars. It shows the parse trees of a sentence,
explains how the alternatives differ, and suggests disambiguations.

The application source is unchanged. It is in [libraries/drambiguity](../../libraries/drambiguity).
`src/demo/DrAmbiguity.rsc` starts it on the grammar `syntax E = "e" | E "+" E;` and the sentence `e+e+e`.

From the repository root:

```sh
python3 scripts/build-standalone.py --example drambiguity
python3 scripts/serve-standalone.py --example drambiguity --port 8004
```

Open `http://127.0.0.1:8004`.
The site build (`scripts/build-site.py`) publishes the same page at `examples/drambiguity/`.

## Sources and assets

`libraries/drambiguity/provenance.json` records the origin, revision, and SHA-256 hash of each file:

- `src/`: `https://github.com/cwi-swat/drambiguity` at `a165d2339842d38ae7eebfa7cf69733ba01d943b`.
- `assets/`: the Bootstrap, jQuery, and Popper files that `DrAmbiguity.rsc` loads from CDN URLs.

`index.html` maps those CDN URLs to the local assets with `assetRoots`, as `library.json` declares.
The page requests no external files.

## Check

```sh
node tests/drambiguity.cjs
```

The test opens each tab, formats and commits a grammar, and checks for browser errors and external requests.
The native probe in [experiments/drambiguity](../../experiments/drambiguity/README.md) runs the same sources without a browser.

// Build the playground editor bundle and the notices of the bundled packages.
import {build} from 'esbuild';
import {readFileSync, writeFileSync, existsSync} from 'node:fs';
import {fileURLToPath} from 'node:url';
import {dirname, resolve} from 'node:path';

const root = dirname(fileURLToPath(import.meta.url));
const output = resolve(root, '../../site/examples/grammar');
const result = await build({
  entryPoints: [resolve(root, 'entry.js')], bundle: true, minify: true, format: 'esm',
  legalComments: 'none', metafile: true, outfile: resolve(output, 'codemirror.js'),
});

const lock = JSON.parse(readFileSync(resolve(root, 'package-lock.json'), 'utf8'));
const used = new Set(Object.keys(result.metafile.inputs)
  .map(input => /node_modules\/((?:@[^/]+\/)?[^/]+)\//.exec(input)?.[1]).filter(Boolean));
const notices = ['Licenses of the packages in codemirror.js.\n'];
for (const name of [...used].sort()) {
  const directory = `node_modules/${name}`;
  const filename = ['LICENSE', 'LICENSE.md', 'LICENSE.txt'].map(file => resolve(root, directory, file)).find(existsSync);
  if (!filename) throw new Error(`The license file is missing: ${directory}`);
  notices.push(`${name} ${lock.packages[directory].version}\n\n${readFileSync(filename, 'utf8').trim()}\n`);
}
writeFileSync(resolve(output, 'codemirror-licenses.txt'), notices.join('\n---\n\n'));
console.log(`Bundled packages: ${[...used].sort().join(', ')}`);

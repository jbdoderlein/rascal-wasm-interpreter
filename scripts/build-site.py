#!/usr/bin/env python3
"""Build the runtime home page and SpaceTime gallery for GitHub Pages."""
from pathlib import Path
import shutil
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[1]
subprocess.run([sys.executable, str(ROOT / 'scripts/package.py')], cwd=ROOT, check=True)
subprocess.run([sys.executable, str(ROOT / 'scripts/build-standalone.py'), '--example', 'spacetime-dsls'], cwd=ROOT, check=True)
output = ROOT / 'dist/site'
shutil.copytree(ROOT / 'site', output)
shutil.copytree(ROOT / 'dist/runtime', output / 'runtime')
loader = (ROOT / 'browser/logo-loader.html').read_text()
p = output / 'index.html'
p.write_text(p.read_text().replace('<!-- REPL_LOADER -->', loader))
example = output / 'examples/spacetime'
shutil.copytree(ROOT / 'examples/spacetime-dsls/dist', example)
# Both pages use the packaged runtime. The home page does not load demo modules.
shutil.rmtree(example / 'runtime')
(example / 'rascal_wasm_interpreter.wasm').unlink()
p = example / 'gallery.js'
p.write_text(p.read_text().replace("'./runtime/content-host.js'", "'../../runtime/content-host.js'")
             .replace("'./rascal_wasm_interpreter.wasm'", "'../../runtime/rascal_wasm_interpreter.wasm'"))
p = example / 'index.html'
p.write_text(p.read_text().replace('./runtime/logo-loader.css', '../../runtime/logo-loader.css')
             .replace('<body>', '<script src="../../isolation.js"></script>\n<body>', 1)
             .replace('<header>', '<header>\n  <a href="../../">← Home</a>', 1)
             .replace('src="./gallery.js"', 'src="./start.js"'))
shutil.copyfile(output / 'gallery-start.js', example / 'start.js')
(output / 'gallery-start.js').unlink()
# Dr Ambiguity uses the packaged runtime as well.
subprocess.run([sys.executable, str(ROOT / 'scripts/build-standalone.py'), '--example', 'drambiguity'], cwd=ROOT, check=True)
example = output / 'examples/drambiguity'
shutil.copytree(ROOT / 'examples/drambiguity/dist', example)
shutil.rmtree(example / 'runtime')
(example / 'rascal_wasm_interpreter.wasm').unlink()
p = example / 'index.html'
p.write_text(p.read_text().replace('./runtime/', '../../runtime/')
             .replace("new URL('./rascal_wasm_interpreter.wasm'", "new URL('../../runtime/rascal_wasm_interpreter.wasm'")
             .replace('<body>', '<script src="../../isolation.js"></script>\n<body>', 1)
             .replace('<header>', '<header>\n  <a href="../../">← Home</a>', 1))
(output / '.nojekyll').touch()
shutil.copyfile(ROOT / 'LICENSE', output / 'LICENSE')
shutil.copyfile(ROOT / 'THIRD_PARTY.md', output / 'THIRD_PARTY.md')
print(f'Runtime site: {output}')

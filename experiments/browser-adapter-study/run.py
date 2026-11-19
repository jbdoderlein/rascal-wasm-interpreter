"""Compare current Counter Content payloads. Do not change the interpreter or references."""
from pathlib import Path
import hashlib
import json
from html.parser import HTMLParser
import subprocess

here = Path(__file__).resolve().parent
root = here.parents[1]

# This decoder reads probe display strings only. The proposed host must use typed values.
def rascal_string(text):
    assert text[0] == text[-1] == '"'
    result = []
    i = 1
    escapes = {'n': '\n', 'r': '\r', 't': '\t', 'b': '\b', 'f': '\f', '"': '"', "'": "'", '\\': '\\', '<': '<', '>': '>'}
    while i < len(text) - 1:
        c = text[i]
        i += 1
        if c == '\\':
            c = text[i]
            i += 1
            if c in ('u', 'U', 'a'):
                width = {'u': 4, 'U': 6, 'a': 2}[c]
                c = chr(int(text[i:i + width], 16))
                i += width
            else:
                c = escapes[c]
        result.append(c)
    return ''.join(result)

cases = [
    {'name': 'import-study', 'command': 'import BrowserAdapterStudy;', 'expected': 'void'},
    *[{'name': name, 'command': command, 'expected': ''} for name, command in [
        ('document', 'documentJSON();'), ('initial', 'initialJSON();'), ('increment', 'incrementJSON();')]],
]
(here / 'cases.json').write_text(json.dumps(cases, indent=2) + '\n')
classpath = ':'.join([str(root/'experiments/reference/build'), str(root/'references/rascal/target/classes'), (root/'experiments/reference/build/classpath.txt').read_text().strip()])
command = ['java', '-Xmx2g', '-cp', classpath, 'ReferenceProbe', str(here/'cases.json'), str(here/'modules'), str(here/'reference-results.json'), str(root/'references/rascal/target/classes'), str(root/'references/salix-core/src/main/rascal')]
probe = subprocess.run(command, cwd=root, text=True, capture_output=True)
(here/'reference.log').write_text(probe.stdout + probe.stderr)
assert probe.returncode in (0, 1), probe.stderr
observations = json.loads((here/'reference-results.json').read_text())
assert all('error' not in r for r in observations), observations
assert '[ERROR]' not in probe.stderr, probe.stderr
for case, result in zip(cases, observations):
    case['expected'] = result['actual']
(here/'cases.json').write_text(json.dumps(cases, indent=2) + '\n')
subprocess.run(command, cwd=root, check=True, capture_output=True, text=True)
subprocess.run(['node', str(here/'wasm.cjs')], cwd=root, check=True)
reference = [json.loads(rascal_string(r['actual'])) for r in observations[1:]]
wasm = [json.loads(rascal_string(r['actual'])) for r in json.loads((here/'wasm-results.json').read_text())]
class Document(HTMLParser):
    def __init__(self, source):
        super().__init__(convert_charrefs=False)
        self.tokens = []
        self.feed(source)
    def handle_starttag(self, tag, attrs):
        self.tokens.append(('start', tag, sorted(attrs)))
    def handle_endtag(self, tag):
        self.tokens.append(('end', tag))
    def handle_data(self, data):
        self.tokens.append(('data', data))
    def handle_entityref(self, name):
        self.tokens.append(('entity', name))
    def handle_charref(self, name):
        self.tokens.append(('char', name))
    def handle_comment(self, text):
        self.tokens.append(('comment', text))

assert wasm[1:] == reference[1:], 'JSON payload values differ. Object order is ignored.'
assert {k:v for k,v in wasm[0].items() if k != 'body'} == {k:v for k,v in reference[0].items() if k != 'body'}
assert Document(wasm[0]['body']).tokens == Document(reference[0]['body']).tokens, 'HTML documents differ. Attribute order is ignored.'
(here/'wasm-document.json').write_text(json.dumps(wasm[0], indent=2)+'\n')
for name, value in zip(['document', 'initial', 'increment'], reference):
    (here/f'{name}.json').write_text(json.dumps(value, indent=2) + '\n')
assert reference[0]['mimeType'] == 'text/html'
assert '/salix/salix.js' in reference[0]['body']
assert reference[1]['commands'] == reference[1]['subs'] == []
assert reference[2]['commands'] == reference[2]['subs'] == []
assert reference[2]['patch']['patches'][0]['patches'][0]['edits'][0]['contents'] == '1'
(here/'environment.json').write_text(json.dumps({
    'reference': subprocess.check_output(['git','-C',str(root/'references/rascal'),'rev-parse','HEAD'],text=True).strip(),
    'salix': subprocess.check_output(['git','-C',str(root/'references/salix-core'),'rev-parse','HEAD'],text=True).strip(),
    'wasm_sha256': hashlib.sha256((root/'web/rascal_wasm_interpreter.wasm').read_bytes()).hexdigest(),
    'source_fixture_sha256': hashlib.sha256((root/'experiments/content-runtime/counter-source.json').read_bytes()).hexdigest(),
    'study_sha256': hashlib.sha256((here/'modules/BrowserAdapterStudy.rsc').read_bytes()).hexdigest(),
    'commands': 4,
    'payloads_compared': 3,
    'comparison': 'Decoded JSON values. Object order is ignored. HTML attribute order is ignored.',
},indent=2)+'\n')
print('JVM and Wasm match all three Content payloads. No browser host was implemented.')

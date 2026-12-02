#!/usr/bin/env python3
"""Run the unchanged Dr Ambiguity sources in the native runtime with tagged probe bypasses.

Usage:
  probe.py [--drambiguity PATH] [--without DA-n ...] [--content] [--requests FILE] COMMAND

Each bypass is a text edit for one open gap. --without DA-n removes the bypasses
for that gap, so the run shows whether the runtime handles the original source.
The bypasses are probe changes only. They are not proposed fixes.
"""
import argparse
import json
from pathlib import Path
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[2]
HERE = Path(__file__).resolve().parent
BINARY = ROOT / 'target/release/examples/workspace_probe'

MAIN = '''module Main

import ParseTree;
import List;
import salix::App;
import analysis::grammars::dramb::Model;
import analysis::grammars::dramb::DrAmbiguity;

syntax E = "e" | E "+" E;

App[Model] main() = drAmbiguity(#E, "e+e+e");

Model initial() = model(parse(#E, "e+e+e", allowAmbiguity=true), #E);

// Model updates behind the main buttons.
value simplifyAction() = update(Msg::simplify(), initial()).input;
value generateAction() = size(update(Msg::freshSentence(), initial()).examples);
value commitAction() {
  m = initial();
  m.grammarText = "syntax E = \\"e\\" | E \\"+\\" E | \\"(\\" E \\")\\";";
  m.input = "(e+e)+e";
  m2 = update(Msg::commitGrammar(-1), m);
  return <m2.errors, size(m2.grammarHistory), "<m2.tree>">;
}
'''

# Stub for DA-4: lang::rascal::format::Grammar does not load.
FORMAT_GRAMMAR_STUB = '''module lang::rascal::format::Grammar

import ParseTree;
import Grammar;

public str grammar2rascal(Grammar g) = "<g>";
public str grammar2rascal(Grammar g, str name) = "<g>";
public str topProd2rascal(Production p) = "<p>";
public str symbol2rascal(Symbol sym) = "<sym>";
'''

# Gap ID -> [(module path relative to the source root, old text, new text)].
# A path that starts with "stdlib:" replaces a standard-library module with new text.
BYPASSES = {
    'DA-1': [
        ('analysis/grammars/dramb/Simplify.rsc', 'list[Tree] args: ![_]): {', 'list[Tree] args): {'),
        ('analysis/grammars/dramb/Simplify.rsc', 'list[Tree] args: ![]): {', 'list[Tree] args): {'),
    ],
    'DA-2': [
        ('analysis/grammars/dramb/DrAmbiguity.rsc', 'td(printDateTime(stamp, "dd-MM-yyyy HH:mm:ss"));', 'td("<stamp>");'),
    ],
    'DA-4': [
        ('stdlib:lang/rascal/format/Grammar.rsc', None, FORMAT_GRAMMAR_STUB),
    ],
    'DA-13': [
        ('analysis/grammars/dramb/DrAmbiguity.rsc', 'for (Symbol x <- sort(sorts(m.grammar))) {',
         'for (Symbol x <- sort(sorts(m.grammar), bool (Symbol a, Symbol b) { return "<a>" < "<b>"; })) {'),
        ('analysis/grammars/dramb/Diagnose.rsc', 'sort(pX - pY)', 'sort(pX - pY, bool (Production a, Production b) { return "<a>" < "<b>"; })'),
        ('analysis/grammars/dramb/Diagnose.rsc', 'sort(pY - pX)', 'sort(pY - pX, bool (Production a, Production b) { return "<a>" < "<b>"; })'),
        ('analysis/grammars/dramb/Diagnose.rsc', 'void rules(set[Production] r) = rules(sort(r));',
         'void rules(set[Production] r) = rules(sort(r, bool (Production a, Production b) { return "<a>" < "<b>"; }));'),
    ],
    'DA-19': [
        ('analysis/grammars/dramb/GrammarEditor.rsc', 'import lang::rascal::format::Rascal;', ''),
        ('analysis/grammars/dramb/GrammarEditor.rsc', 'newModule = formatRascalModule(', 'newModule = ('),
    ],
}


def apply_edit(code, old, new, where):
    if code.count(old) < 1:
        raise SystemExit(f'Bypass text is absent in {where}: {old!r}')
    return code.replace(old, new)


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('command')
    parser.add_argument('--drambiguity', type=Path, default=ROOT.parent / 'drambiguity')
    parser.add_argument('--without', action='append', default=[], help='Remove the bypasses of a gap ID')
    parser.add_argument('--content', action='store_true', help='Also request / and /DrAmbiguity/init')
    parser.add_argument('--workspace', type=Path, default=HERE / 'build/workspace.json')
    parser.add_argument('--main', type=Path, help='Use this Main module instead of the built-in one')
    args = parser.parse_args()
    unknown = set(args.without) - set(BYPASSES)
    if unknown:
        raise SystemExit(f'Unknown gap IDs: {sorted(unknown)}')
    source = args.drambiguity / 'src'
    modules = {}

    def add(base, path, prefix='example'):
        modules[str(path.relative_to(base))] = {'source': f'{prefix}:///{path.relative_to(base)}', 'code': path.read_text()}

    salix = ROOT / 'libraries/salix/src'
    for path in sorted(salix.rglob('*.rsc')):
        if '/demo/' not in str(path):
            add(salix, path)
    for path in sorted(source.rglob('*.rsc')):
        add(source, path)
    active = [gap for gap in BYPASSES if gap not in args.without]
    for gap in active:
        for where, old, new in BYPASSES[gap]:
            if where.startswith('stdlib:'):
                relative = where[len('stdlib:'):]
                modules[relative] = {'source': f'example:///{relative}', 'code': new}
            else:
                modules[where]['code'] = apply_edit(modules[where]['code'], old, new, where)
    modules['Main.rsc'] = {'source': 'example:///Main.rsc', 'code': args.main.read_text() if args.main else MAIN}
    args.workspace.parent.mkdir(parents=True, exist_ok=True)
    args.workspace.write_text(json.dumps({'active': 'example:///Main.rsc', 'modules': list(modules.values())}))
    command = [str(BINARY), str(args.workspace), args.command]
    if args.content:
        command.append('--content')
    output = subprocess.run(command, capture_output=True, text=True, timeout=1200)
    try:
        data = json.loads(output.stdout)
    except ValueError:
        print(output.stdout[-2000:], output.stderr[-2000:])
        return 1
    report = {'bypasses': active}
    result = data['result']
    diagnostic = result.get('diagnostic')
    if diagnostic:
        location = diagnostic.get('location') or {}
        report['diagnostic'] = {'kind': diagnostic.get('kind'), 'message': diagnostic.get('message'),
                                'at': f"{location.get('source')}:{(location.get('begin') or {}).get('line')}:{(location.get('begin') or {}).get('column')}"}
    else:
        report['value'] = str(result.get('value'))[:500]
    for request in data.get('requests', []):
        response = request['result']
        problem = response.get('diagnostic')
        if problem:
            location = problem.get('location') or {}
            report.setdefault('requests', []).append({'path': request['path'], 'message': problem.get('message'),
                'at': f"{location.get('source')}:{(location.get('begin') or {}).get('line')}:{(location.get('begin') or {}).get('column')}"})
        else:
            report.setdefault('requests', []).append({'path': request['path'], 'chars': len(json.dumps(response.get('response')))})
    print(json.dumps(report, indent=1))
    return 0


if __name__ == '__main__':
    sys.exit(main())

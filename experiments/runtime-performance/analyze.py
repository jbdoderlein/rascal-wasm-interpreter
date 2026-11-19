#!/usr/bin/env python3
"""Summarize worker CPU samples and measured exchange times."""
import argparse
import collections
import json
from pathlib import Path
import subprocess

parser=argparse.ArgumentParser(description=__doc__)
parser.add_argument('--directory',type=Path,default=Path(__file__).resolve().parent)
HERE=parser.parse_args().directory.resolve()
reports=json.loads((HERE/'profiles.json').read_text())
summary=[]
for report in reports:
    if not report['url'].endswith('runtime-worker.js'):
        continue
    profile=report['profile']
    nodes={node['id']:node for node in profile['nodes']}
    parents={child:node['id'] for node in profile['nodes'] for child in node.get('children',[])}
    names={node['callFrame']['functionName'] for node in nodes.values()}
    rendered=subprocess.run(['c++filt'],input='\n'.join(sorted(names))+'\n',capture_output=True,text=True,check=True).stdout.splitlines()
    pretty=dict(zip(sorted(names),rendered))
    own=collections.Counter();inclusive=collections.Counter();categories=collections.Counter();clone_callers=collections.Counter()
    for sample,delta in zip(profile['samples'],profile['timeDeltas']):
        name=nodes[sample]['callFrame']['functionName'];own[name]+=delta
        if name=='(idle)': category='idle'
        elif 'hash' in name.lower() or 'Hasher' in name: category='hashing-and-hash-tables'
        elif 'clone' in name.lower(): category='cloning'
        elif 'drop' in name.lower() or 'dealloc' in name.lower(): category='destruction'
        elif 'dlmalloc' in name: category='allocator'
        else: category='other'
        categories[category]+=delta
        seen=set();current=sample;caller=None
        while current:
            ancestor=nodes[current]['callFrame']['functionName']
            if ancestor not in seen:inclusive[ancestor]+=delta;seen.add(ancestor)
            if caller is None and 'session' in ancestor and 'rascal_wasm_interpreter' in ancestor:caller=ancestor
            current=parents.get(current)
        if 'value..Value' in name and 'clone' in name and caller:clone_callers[caller]+=delta
    total=sum(profile['timeDeltas'])
    top=lambda counter:[dict(function=pretty[name],seconds=round(value/1e6,3),percent=round(value/total*100,2)) for name,value in counter.most_common(25)]
    summary.append(dict(phase=report['phase'],sampledSeconds=total/1e6,
        selfCategories={name:dict(seconds=round(value/1e6,3),percent=round(value/total*100,2)) for name,value in categories.items()},
        self=top(own),inclusive=top(inclusive),valueCloneCallers=top(clone_callers)))
(HERE/'cpu-summary.json').write_text(json.dumps(summary,indent=2)+'\n')
for row in summary:
    print(row['phase'],row['sampledSeconds'],row['selfCategories'])
    print('Value clone callers:',row['valueCloneCallers'][:8])

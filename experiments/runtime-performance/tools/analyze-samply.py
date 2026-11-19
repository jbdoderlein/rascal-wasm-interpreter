#!/usr/bin/env python3
"""Resolve a Samply sidecar and summarize unique stacks by execution phase."""
from pathlib import Path
import argparse
import collections
import gzip
import json

parser=argparse.ArgumentParser(description=__doc__)
parser.add_argument('--input',type=Path,default=Path(__file__).resolve().parent)
HERE=parser.parse_args().input.resolve()
profile=json.loads(gzip.decompress((HERE/'native-phases.json.gz').read_bytes()))
sidecar=json.loads((HERE/'native-phases.json.syms.json').read_text())
strings=sidecar['string_table']
libraries={entry['debug_name']:entry for entry in sidecar['data']}
address_maps={name:dict(entry['known_addresses']) for name,entry in libraries.items()}
timings=json.loads((HERE/'samply-phases-results.json').read_text())
windows=[('startup',timings['startupStartedNs']/1e6,timings['startupEndedNs']/1e6)]
windows += [('boot' if i==0 else 'init' if i==1 else 'first-answer' if i==2 else 'later-events',r['startedNs']/1e6,r['endedNs']/1e6) for i,r in enumerate(timings['requests'])]
phases={name:dict(self=collections.Counter(),inclusive=collections.Counter(),samples=0) for name in ['startup','boot','init','first-answer','later-events','other']}
for thread in profile['threads']:
    if not thread['samples']['length']:continue
    frames=thread['frameTable'];functions=thread['funcTable'];resources=thread['resourceTable'];stacks=thread['stackTable']
    resolved=[]
    for index,address in enumerate(frames['address']):
        function=frames['func'][index];resource=functions['resource'][function]
        fallback=thread['stringArray'][functions['name'][function]]
        if resource is None or resource<0:resolved.append([fallback]);continue
        library=profile['libs'][resources['lib'][resource]]['debugName']
        symbol_index=address_maps.get(library,{}).get(address)
        if symbol_index is None:resolved.append([fallback]);continue
        symbol=libraries[library]['symbol_table'][symbol_index]
        inline=symbol.get('frames')
        resolved.append([strings[frame['function']] for frame in inline] if inline else [strings[symbol['symbol']]])
    cache={}
    def stack_names(index):
        if index in cache:return cache[index]
        names=[]
        while index is not None:
            names.extend(resolved[stacks['frame'][index]])
            index=stacks['prefix'][index]
        return names
    for stack,weight,timestamp in zip(thread['samples']['stack'],thread['samples']['weight'],thread['samples']['time']):
        if stack is None:continue
        if stack not in cache:cache[stack]=stack_names(stack)
        names=cache[stack]
        if not names:continue
        phase=next((label for label,start,end in windows if start<=timestamp<=end),'other')
        data=phases[phase];data['samples']+=weight;data['self'][names[0]]+=weight
        for name in set(names):data['inclusive'][name]+=weight
out={}
for phase,data in phases.items():
    def rows(counter):return [dict(function=name,samples=count,percent=round(100*count/data['samples'],2)) for name,count in counter.most_common(35)]
    out[phase]=dict(samples=data['samples'],self=rows(data['self']),inclusive=rows(data['inclusive']),focus=[dict(function=name,samples=count,percent=round(100*count/data['samples'],2)) for name,count in data['inclusive'].most_common() if any(key in name for key in ['ModuleEnvironment','environment_for_scope','restrictions::','Scopes::collect','CommandParser::module_header','CommandParser::parse_module'])])
(HERE/'samply-phases-summary.json').write_text(json.dumps(out,indent=2)+'\n')
for phase,data in out.items():
    print(phase,data['samples']);print('SELF',data['self'][:8]);print('INCLUSIVE',data['inclusive'][:12])

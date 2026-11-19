#!/usr/bin/env python3
"""Sum disjoint callback phases and retain nested diagnostic timings."""
from pathlib import Path
import argparse,importlib.util,json,statistics

HERE=Path(__file__).resolve().parent;ROOT=HERE.parents[1]
labels={1:'decode-handles',2:'model-update',3:'view-construction',4:'diff',5:'asJSON',6:'parseJSON',7:'scope-collection',8:'response-encoding',9:'session-request',10:'wasm-export',11:'SpaceTime-view',12:'graph-widget-view',13:'graph-layout',14:'SpaceTime-update',15:'QL-update',16:'QL-view',17:'QL-evaluate-form',18:'concrete-template',19:'concrete-pattern',20:'grammar-restrictions',21:'QL-eval-expression',22:'input-conversion',23:'diff-attributes',24:'diff-events',25:'diff-extras',26:'diff-children',27:'LCS-functions'}
primary={1:'event-decoding',2:'model-update',3:'view-construction',4:'diff',6:'event-decoding',7:'scope-collection',8:'response-encoding'}
parser=argparse.ArgumentParser(description=__doc__);parser.add_argument('--directory',type=Path,default=HERE/'results');results=parser.parse_args().directory.resolve()
rows=[]
for file in sorted(results.glob('instrumented-*.json')):
 for index,row in enumerate(json.loads(file.read_text())['rows']):
  stack=[];by_id={};phases={};nested_by_phase={};last=None
  for id,enter,timestamp in row['events']:
   if last is not None and stack:
    # The first selected phase contains all nested work in that phase.
    category=next((primary[f['id']] for f in stack if f['id'] in primary), 'callback-other' if any(f['id']==9 for f in stack) else 'wasm-envelope')
    phases[category]=phases.get(category,0)+timestamp-last
    for active_id in {f['id'] for f in stack}:
     by_phase=nested_by_phase.setdefault(labels[active_id],{})
     by_phase[category]=by_phase.get(category,0)+timestamp-last
   last=timestamp
   if enter:stack.append(dict(id=id,start=timestamp,children=0))
   else:
    frame=stack.pop();assert frame['id']==id,(file,id,frame)
    elapsed=timestamp-frame['start'];entry=by_id.setdefault(id,dict(calls=0,inclusiveMs=0,selfMs=0,outermostMs=0))
    entry['calls']+=1;entry['inclusiveMs']+=elapsed;entry['selfMs']+=elapsed-frame['children']
    if not any(f['id']==id for f in stack):entry['outermostMs']+=elapsed
    if stack:stack[-1]['children']+=elapsed
  assert not stack and 9 in by_id and 10 in by_id and 3 in by_id and 4 in by_id,(file,index,by_id)
  phases['javascript-envelope']=row['totalMs']-by_id[10]['outermostMs']
  assert abs(sum(phases.values())-row['totalMs'])<0.001,(phases,row['totalMs'])
  rows.append(dict(run=file.stem,index=index,totalMs=row['totalMs'],phases=phases,nestedByPhase=nested_by_phase,nested={labels[k]:v for k,v in by_id.items()}))
# Compare identical event requests and replies across control and instrumented builds.
spec=importlib.util.spec_from_file_location('comparison',ROOT/'experiments/spacetime-ql/compare-content.py');comparison=importlib.util.module_from_spec(spec);spec.loader.exec_module(comparison)
controls=[]
for file in sorted(results.glob('control-*.json')):
 data=json.loads(file.read_text());matching=json.loads((results/file.name.replace('control','instrumented')).read_text())
 for a,b in zip(data['rows'],matching['rows']):
  assert a['parameters']==b['parameters'] and comparison.patch(json.loads(a['result']['response']['body']))==comparison.patch(json.loads(b['result']['response']['body']))
  controls.append(a['totalMs'])
assert len(controls)==len(rows)==12
phase_names=sorted({key for row in rows for key in row['phases']})
nested_names=sorted({key for row in rows for key in row['nested']})
def distribution(xs):return dict(medianMs=statistics.median(xs),minMs=min(xs),maxMs=max(xs))
# Means add to the total. Medians of separate phases need not add to a median total.
summary=dict(total=distribution([r['totalMs'] for r in rows]),controlTotal=distribution(controls),meanTotalMs=statistics.mean(r['totalMs'] for r in rows),phases={name:dict(meanMs=statistics.mean(r['phases'].get(name,0) for r in rows),**distribution([r['phases'].get(name,0) for r in rows])) for name in phase_names},nested={name:dict(meanOutermostMs=statistics.mean(r['nested'].get(name,{}).get('outermostMs',0) for r in rows),meanCalls=statistics.mean(r['nested'].get(name,{}).get('calls',0) for r in rows),byPhaseMeanMs={phase:statistics.mean(r['nestedByPhase'].get(name,{}).get(phase,0) for r in rows) for phase in phase_names}) for name in nested_names},events=rows,repliesMatch=True,scope='Disjoint phases use outermost phase ownership. Nested timings are diagnostic subsets and must not be added to phases. Includes attempted overload alternatives within selected boundaries. Each small sample includes marker overhead. Equal-weight aggregation across four events and three contexts.')
(results/'summary.json').write_text(json.dumps(summary,indent=2)+'\n')
print(json.dumps({k:v for k,v in summary.items() if k!='events'},indent=2))

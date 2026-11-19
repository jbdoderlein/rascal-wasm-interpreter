"""Select pinned node observations for shared native and Wasm checks."""
import json
from pathlib import Path
root=Path(__file__).resolve().parents[2]
reference=root/'experiments/reference'
cases=json.loads((reference/'node-cases.json').read_text())
results=json.loads((reference/'node-results.json').read_text())
diags={d['name']:d for d in json.loads((reference/'node-diagnostics.json').read_text())}
selected=[]
unsupported=[]
for case,result in zip(cases,results):
    assert case['name']==result['name'] and result['passed']
    name=case['name']
    if name=='node-empty' or name.startswith('node-library-'):
        unsupported.append({'name':name,'reason':'Additional Node library exports remain unsupported.'})
        continue
    check={'name':name,'code':case['command']}
    error=result.get('error')
    if error:
        d=diags[name]
        if error=='ClassCastException':
            check.update(error='UnsupportedOperation',referenceLimit=error)
        else:
            kind=d['exceptionValue'].split('(')[0] if error=='Throw' else error
            check.update(error=kind,referenceLocation=d['location'])
    else:
        check['value']=None if result['actual']=='void' else result['actual']
    selected.append(check)
extra_names={
 'ta-visit-order-default','ta-visit-order-top','ta-visit-order-bottom',
 'ta-visit-top-break-action-match','ta-visit-bottom-break-action-match',
 'ta-visit-top-replacement-children','ta-visit-bottom-replacement-children',
 'ta-visit-node-explicit-keyword','ta-visit-fixedpoint-order-innermost',
 'ta-visit-fixedpoint-order-outermost',
}
extra=[]
for case,result in zip(json.loads((reference/'traversal-accumulation-cases.json').read_text()),json.loads((reference/'traversal-accumulation-results.json').read_text())):
    if case['name'] in extra_names:
        assert result['passed'] and 'error' not in result
        extra.append({'name':case['name'],'code':case['command'],'value':result['actual']})
assert len(extra)==10
suite={'groups':[{'cases':selected},{'cases':extra}],'unsupported':unsupported}
text=json.dumps(suite,indent=2)+'\n'
(root/'experiments/nodes/checks.json').write_text(text)
(root/'tests/wasm/fixtures/node-checks.json').write_text(text)
print(sum(len(g['cases']) for g in suite['groups']),'common checks;',len(unsupported),'excluded library observations')

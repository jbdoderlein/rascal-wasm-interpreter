"""Prepare explicit module-tag adaptations and unchanged Salix source checks."""
import hashlib
import json
from pathlib import Path
root=Path(__file__).resolve().parents[2]
reference=root/'experiments/reference'
groups=[]
for case,result in zip(json.loads((root/'experiments/enumeration-runtime/cases.json').read_text()),json.loads((root/'experiments/enumeration-runtime/results.json').read_text())):
    assert result['passed'] and case['name']==result['name']
    if case.get('freshSession') or not groups: groups.append({'cases':[]})
    check={'name':case['name'],'code':case['command']}
    if 'error' in result: check.update(error=result['error'],referenceLocation=result['errorLocation'])
    else: check['value']=None if result['actual']=='void' else result['actual']
    groups[-1]['cases'].append(check)
results=json.loads((reference/'tags-results.json').read_text())
cases=json.loads((reference/'tags-cases.json').read_text())
module_forms={'tags-doc','tags-license','tags-contributor','tags-synopsis','tags-exercise','tags-empty','tags-whitespace','tags-nested','tags-escaped-braces','tags-backslash','tags-multiline','tags-duplicate','tags-spaced'}
adapted=[]
for case,result in zip(cases,results):
    if case['name'] not in module_forms: continue
    assert result['passed'] and result['actual']=='true'
    body=case['command'].split('(bool(){',1)[1].split(' return f()==7;',1)[0]
    source='workspace:///ModuleTag.rsc'
    code='module ModuleTag\n'+body+'\n'
    groups.append({'active':source,'modules':[{'source':source,'code':code}],'cases':[{'name':case['name']+'-module','code':'f()==7;','value':'true'}]})
    adapted.append(case['name'])
fixture=(reference/'tags-modules/TagsFixture.rsc').read_text()
removed=['@Flag\n','@x=missingModuleTagName\n']
for line in removed:
    assert fixture.count(line)==1
    fixture=fixture.replace(line,'')
source='workspace:///TagsFixture.rsc'
checks=[{'name':'tags-fixture-check','code':'fixtureCheck();','value':'true'}, {'name':'tags-fixture-visible','code':'visible(2)==9;','value':'true'}, {'name':'tags-fixture-fields','code':'tagged(1).n==1 && global==7;','value':'true'}]
case=next(c for c in cases if c['name']=='tags-module-private')
result=next(r for r in results if r['name']==case['name'])
checks.append({'name':case['name'],'code':case['command'],'error':result['error'],'referenceLocation':result['errorLocation']})
groups.append({'active':source,'modules':[{'source':source,'code':fixture}],'cases':checks})
node_path=root/'libraries/salix/src/salix/Node.rsc'
node=node_path.read_text()
wrapper=(reference/'tags-modules/TagsNode.rsc').read_text()
source='workspace:///TagsNode.rsc'
checks=[]
for case,result in zip(cases,results):
    if case['name'].startswith('tags-node-') and case['name']!='tags-node-import-original':
        assert result['passed'] and result['actual']=='true'
        checks.append({'name':case['name'],'code':case['command'],'value':result['actual']})
groups.append({'active':source,'modules':[{'source':source,'code':wrapper},{'source':'workspace:///salix/Node.rsc','code':node}],'cases':checks})
suite={'groups':groups,'adaptedReferenceCases':adapted,'remainingScope':['REPL/local tagged declarations','Expression tags','Tags outside doc/license/contributor/synopsis/exercise','Tag reflection']}
text=json.dumps(suite,indent=2)+'\n'
(root/'experiments/module-tags/checks.json').write_text(text)
(root/'tests/wasm/fixtures/module-tags-checks.json').write_text(text)
manifest={'salixSource':'salix-core/src/main/rascal/salix/Node.rsc','salixSourceSha256':hashlib.sha256(node_path.read_bytes()).hexdigest(),'salixSourceChanged':False,'wrapper':'experiments/reference/tags-modules/TagsNode.rsc','wrapperChanged':False,'tagFixture':'experiments/reference/tags-modules/TagsFixture.rsc','tagFixtureRemovedLines':removed,'moduleAdaptation':'Move each selected local function declaration into a module. Keep its tags and body unchanged. Call the same f()==7 expression.','moduleAdaptedCases':adapted}
(root/'experiments/module-tags/adapter.json').write_text(json.dumps(manifest,indent=2)+'\n')
print(sum(len(g['cases']) for g in groups),'shared checks;',len(adapted),'explicit module adaptations;',len(checks),'unchanged Salix module checks')

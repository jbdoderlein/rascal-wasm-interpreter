#!/usr/bin/env python3
"""Analyze Wasm interpreter stacks with concrete template work removed."""
from pathlib import Path
import argparse,collections,hashlib,json,re,subprocess

parser=argparse.ArgumentParser(description=__doc__)
parser.add_argument('--directory',type=Path,default=Path(__file__).resolve().parent)
HERE=parser.parse_args().directory.resolve()
paths=sorted(HERE.glob('run-*/profiles.json'));assert len(paths)==3
records=[];names=set()
for path in paths:
 for report in json.loads(path.read_text()):
  if report['phase']=='events' and report['url'].endswith('/runtime-worker.js'):
   records.append((path,report['profile']));names.update(n['callFrame']['functionName'] for n in report['profile']['nodes'])
assert len(records)==3
ordered=sorted(names);pretty=dict(zip(ordered,subprocess.check_output(['c++filt'],input='\n'.join(ordered)+'\n',text=True).splitlines()))
def type_frame(name):
 return any(k in name for k in ['command::Type','::types::','::generics::','::Value::ty::','::Value::matches::','::resolve_type::','::instantiate_type::','::field_type::'])
def owner(stack):
 for name in stack:
  if type_frame(name):return 'type construction and checks'
  if any(k in name for k in ['::Value::equal::','::Value::language_equal::','::value::contains::','::value::map_find::','::value::equal_values::']):return 'value comparison and collection search'
  if any(k in name for k in ['::fields::','::field_result::','::keyword_default::','::parse_tree::']):return 'field access and keyword defaults'
  if any(k in name for k in ['::resolve_name::','::check_import_collision::','::binding_value::','::lookup_constructor::']):return 'name and import lookup'
  if '::Scopes::collect::' in name:return 'scope collection'
  if any(k in name for k in ['::patterns::','::matching::','::regex::']):return 'pattern matching and conditions'
  if any(k in name for k in ['::prepare_function_arguments::','::bind_typed_formals::','::bind_function','::prepare_keyword','::construct::']):return 'argument binding and constructors'
  if '::library::' in name or '::library_call::' in name or '::call_builtin::' in name:return 'library dispatch'
  if '::Evaluator::' in name or '::functions::' in name:return 'other evaluator work'
 return 'other'
def leaf_category(name):
 if any(k in name for k in ['dlmalloc::','::__rdl_','::__rust_alloc','::__rust_dealloc','::__rust_realloc','alloc::alloc::alloc','alloc::alloc::dealloc']):return 'allocation and deallocation'
 if any(k in name for k in ['::clone::','::drop_in_place','::drop::','memcpy','memmove']):return 'copying and destruction'
 if any(k in name for k in ['memcmp','::Value::equal::','::Value::language_equal::','core::cmp::','core::slice::cmp::']):return 'comparison'
 if any(k in name for k in ['alloc::collections::','hashbrown::','core::hash::','::Hasher']):return 'collection internals'
 if type_frame(name):return 'type operations'
 if any(k in name for k in ['::resolve_name::','::check_import_collision::','::binding_value::']):return 'name and import lookup'
 if 'interrupt_requested' in name or '::Evaluator::check::' in name:return 'interruption checks'
 if '::Scopes::collect::' in name:return 'scope collection'
 if '::patterns::' in name or '::matching::' in name:return 'pattern and condition dispatch'
 if 'rascal_wasm_interpreter::' in name:return 'other interpreter code'
 return 'other'
all_self=collections.Counter();residual_self=collections.Counter();owners=collections.Counter();leaves=collections.Counter();allocation_owners=collections.Counter();types_consumers=collections.Counter();helper_contexts=collections.Counter();per_run=[];sample_count=0;residual_sample_count=0
for path,profile in records:
 nodes={n['id']:n for n in profile['nodes']};parents={c:n['id'] for n in nodes.values() for c in n.get('children',[])};cache={};active=excluded=residual=0;counts=collections.Counter()
 def stack_for(id):
  if id not in cache:
   stack=[];current=id
   while current is not None:
    stack.append(pretty[nodes[current]['callFrame']['functionName']]);current=parents.get(current)
   cache[id]=stack
  return cache[id]
 for sample,delta in zip(profile['samples'],profile['timeDeltas']):
  stack=stack_for(sample)
  if not any('rascal_wasm_interpreter::' in s or s.startswith('content_request') for s in stack):continue
  if stack[0].startswith('('):continue
  active+=delta;sample_count+=1;all_self[stack[0]]+=delta
  if any('::concrete_template::' in s or '::concrete_pattern::' in s for s in stack):excluded+=delta;continue
  residual+=delta;residual_sample_count+=1
  for label,needle in [('builtin schema construction','::reification::schemas::'),('imported function lookup','::imported_function::'),('import collision checks','::check_import_collision::'),('runtime value type construction','::Value::ty::'),('runtime value/type matching','::Value::matches::'),('type cloning','command::Type as core::clone::Clone'),('name lookup','::resolve_name::')]:
   if any(needle in name for name in stack):helper_contexts[label]+=delta
  residual_self[stack[0]]+=delta;owners[owner(stack)]+=delta;leaves[leaf_category(stack[0])]+=delta;counts[owner(stack)]+=delta
  if leaf_category(stack[0])=='allocation and deallocation':allocation_owners[owner(stack)]+=delta
  if owner(stack)=='type construction and checks':
   consumer=next((s for s in stack if 'rascal_wasm_interpreter::' in s and not type_frame(s)), 'unknown');types_consumers[consumer]+=delta
 per_run.append(dict(file=str(path.relative_to(HERE)),activeUs=active,concreteUs=excluded,residualUs=residual,owners=dict(counts)))
active=sum(r['activeUs'] for r in per_run);residual=sum(r['residualUs'] for r in per_run)
def table(counter,total,limit=None):return [dict(name=name,sampledMs=value/1000,percent=100*value/total) for name,value in counter.most_common(limit)]
assert sum(owners.values())==sum(leaves.values())==residual
out=dict(activeSampleCount=sample_count,residualSampleCount=residual_sample_count,activeSampledMs=active/1000,excludedConcreteSampledMs=(active-residual)/1000,residualSampledMs=residual/1000,perRun=per_run,residualOwners=table(owners,residual),residualLeafOperations=table(leaves,residual),allocationOwners=table(allocation_owners,sum(allocation_owners.values())),helperContexts=table(helper_contexts,residual),typeConsumers=table(types_consumers,owners['type construction and checks'],15),residualSelf=table(residual_self,residual,35),allSelf=table(all_self,active,20),scope='Actual production Wasm, three fresh browser contexts, four answer changes each. Exclude stacks containing concrete_template or concrete_pattern. Owner labels select the nearest recognized operation from leaf toward root. Self operations classify only the sampled leaf. These are separate non-overlapping views and cannot be added to each other. Native timing or instruction counts are not used for these percentages.',profileHashes={str(p.relative_to(HERE)):hashlib.sha256(p.read_bytes()).hexdigest() for p in paths})
(HERE/'summary.json').write_text(json.dumps(out,indent=2)+'\n')
print(json.dumps({k:v for k,v in out.items() if k not in ['residualSelf','allSelf','typeConsumers']},indent=2))

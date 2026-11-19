#!/usr/bin/env python3
"""Summarize native instruction and peak-heap profiles."""
from pathlib import Path
import json
import re
import subprocess

HERE=Path(__file__).resolve().parent
for inclusive,name,tree in [('no','self','none'),('yes','inclusive','calling')]:
    text=subprocess.check_output(['callgrind_annotate','--auto=no','--inclusive='+inclusive,'--threshold=95','--tree='+tree,str(HERE/'callgrind-answer.out.1')],text=True)
    (HERE/f'callgrind-answer-{name}.txt').write_text(text)
text=subprocess.check_output(['ms_print','--threshold=2',str(HERE/'massif.out')],text=True)
(HERE/'massif-summary.txt').write_text(text)
raw=(HERE/'massif.out').read_text()
snapshots=re.split(r'#-----------\nsnapshot=',raw)[1:]
peak=max(snapshots,key=lambda b:int(re.search(r'mem_heap_B=(\d+)',b)[1])+int(re.search(r'mem_heap_extra_B=(\d+)',b)[1]))
(HERE/'massif-peak.txt').write_text('snapshot='+peak)
heap=int(re.search(r'mem_heap_B=(\d+)',peak)[1])
resize=max(int(match[1]) for line in peak.splitlines() if 'hashbrown::raw::RawTable<T,A>::reserve_rehash' in line and (match:=re.search(r'n\d+: (\d+)',line)))
self_text=(HERE/'callgrind-answer-self.txt').read_text()
total=int(re.search(r'([\d,]+) \(100\.0%\)\s+PROGRAM TOTALS',self_text)[1].replace(',',''))
inclusive=(HERE/'callgrind-answer-inclusive.txt').read_text()
focus=[]
for line in inclusive.splitlines():
    if ' * ' not in line:continue
    if ('ModuleEnvironment as core::clone::Clone>::clone' in line and '/src/session/modules.rs:' in line) or 'drop_in_place<rascal_wasm_interpreter::session::modules::ModuleEnvironment>' in line:
        match=re.match(r'\s*([\d,]+)\s+\(\s*([\d.]+)%\)',line)
        focus.append(dict(line=line.strip(),instructions=int(match[1].replace(',','')),percent=float(match[2])))
result=dict(firstAnswerInstructions=total,firstAnswerFocus=focus,peakUsefulHeapBytes=heap,peakExtraHeapBytes=int(re.search(r'mem_heap_extra_B=(\d+)',peak)[1]),largestStateTableResizeBranchBytes=resize,stateTableResizePercent=round(100*resize/heap,2),scope='Callgrind instruction counts for the first answer only. Massif useful live heap during the full sequence. Inclusive recursive rows can exceed 100%; do not sum overlapping entries.')
(HERE/'native-summary.json').write_text(json.dumps(result,indent=2)+'\n')
print(json.dumps(result,indent=2))

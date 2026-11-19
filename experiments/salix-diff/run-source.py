"""Check Diff patches against unchanged pinned Salix sources."""
from pathlib import Path
import json,subprocess
root=Path(__file__).resolve().parents[2];here=Path(__file__).resolve().parent
cp=":".join([str(root/"experiments/reference/build"),str(root/"references/rascal/target/classes"),(root/"experiments/reference/build/classpath.txt").read_text().strip()])
command=["java","-Xmx2g","-cp",cp,"ReferenceProbe",str(here/"source-cases.json"),str(here/"modules"),str(here/"source-results.json"),str(root/"references/rascal/target/classes"),str(root/"references/salix-core/src/main/rascal")]
probe=subprocess.run(command,cwd=root,capture_output=True,text=True)
print(probe.stderr)
assert probe.returncode==0, probe.stdout
results=json.loads((here/"source-results.json").read_text())
assert all(r["passed"] for r in results)
(here/"source-environment.json").write_text(json.dumps({"command":command,"checks":len(results),"reference":subprocess.check_output(["git","-C","references/rascal","rev-parse","HEAD"],cwd=root,text=True).strip(),"salix":subprocess.check_output(["git","-C","references/salix-core","rev-parse","HEAD"],cwd=root,text=True).strip()},indent=2)+"\n")
print(json.dumps(results,indent=2))

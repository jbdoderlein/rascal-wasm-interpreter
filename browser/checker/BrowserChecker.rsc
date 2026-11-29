module BrowserChecker

import lang::rascalcore::check::Checker;
import lang::rascalcore::CompilerPathConfig;
import lang::rascal::\syntax::Rascal;
import lang::json::IO;
import ParseTree;
import Message;
import String;
import IO;

public void checkSavedModule(str entry, map[str, str] sources) {
  loc root = |memory://browser-checker/|;
  loc src = root + "src";
  pcfg = lang::rascalcore::CompilerPathConfig::pathConfig(projectRoot=root, srcs=[src], bin=root+"bin", generatedResources=root+"generated");
  ms = newModuleStatus(rascalCompilerConfig(pcfg));
  set[loc] pending = {moduleName2moduleId(entry)};
  while (pending != {}) {
    set[loc] next = {};
    for (loc mid <- pending, mid notin ms.parseTrees) {
      str name = moduleId2moduleName(mid);
      if (name notin sources) {
        IO::println(asJSON(("unavailableImport": name)));
        return;
      }
      str path = replaceAll(name, "::", "/");
      loc file = src + "<path>.rsc";
      str source = sources[name];
      Module pt = parse(#start[Module], source, file).top;
      mkDirectory(file.parent);
      writeFile(file, source);
      ms.moduleLocs[mid] = file;
      ms.parseTrees[mid] = pt;
      <ms, edges> = getModulePaths(pt, ms);
      next += {target | <_, _, loc target> <- edges};
    }
    pending = next;
  }
  <tm, _> = rascalTModelComponent({mid | mid <- ms.parseTrees}, ms);
  IO::println(asJSON([("source": m.at.path, "severity": m is error ? "error" : m is warning ? "warning" : "info",
    "message": m.msg, "offset": m.at.offset ? 0, "length": m.at.length ? 0) | m <- tm.messages]));
}

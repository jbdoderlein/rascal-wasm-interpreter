module BrowserChecker

import lang::rascalcore::check::Checker;
import lang::rascalcore::CompilerPathConfig;
import lang::rascal::\syntax::Rascal;
import lang::json::IO;
import ParseTree;
import Message;
import String;
import IO;
import ValueIO;
import Exception;
import analysis::typepal::TModel;
import analysis::typepal::Version;
import lang::rascalcore::check::BasicRascalConfig;

public void checkSavedModule(str entry, map[str, str] sources, loc modelOutput = |unknown:///|) {
  loc root = |memory://browser-checker/|;
  loc src = root + "src";
  pcfg = lang::rascalcore::CompilerPathConfig::pathConfig(projectRoot=root, srcs=[src], bin=root+"bin", generatedResources=root+"generated");
  ms = newModuleStatus(rascalCompilerConfig(pcfg));
  set[loc] pending = {moduleName2moduleId(entry)};
  while (pending != {}) {
    set[loc] next = {};
    for (loc mid <- pending, mid notin ms.parseTrees, mid notin ms.tmodels) {
      str name = moduleId2moduleName(mid);
      str path = replaceAll(name, "::", "/");
      if (name notin sources) {
        loc library = |project://checker-models/| + "<path>.tpl";
        try {
          TModel model = readBinaryValueFile(#TModel, library);
          if (model.modelName != name || !isValidTplVersion(model.version) || !isValidRascalTplVersion(model.rascalTplVersion)) {
            throw "Incompatible type model for <name>.";
          }
          ms.tmodels[mid] = model;
          ms = addProperty(mid, ms, tpl_uptodate(), tpl_from_library(), tpl_saved());
        } catch PathNotFound(loc _): {
          IO::println(asJSON(("unavailableImport": name)));
          return;
        }
        continue;
      }
      loc file = src + "<path>.rsc";
      str source = sources[name];
      Module pt = ParseTree::parse(#start[Module], source, file).top;
      mkDirectory(file.parent);
      writeFile(file, source);
      ms.moduleLocs[mid] = file;
      ms.parseTrees[mid] = pt;
      <ms, edges> = getModulePaths(pt, ms);
      next += {target | <_, _, loc target> <- edges};
    }
    pending = next;
  }
  set[loc] component = {mid | mid <- ms.parseTrees};
  <tm, ms> = rascalTModelComponent(component, ms);
  if (modelOutput != |unknown:///|) {
    for (loc mid <- component) {
      ms = addProperty(mid, ms, tpl_uptodate(), checked());
    }
    map[loc,set[loc]] imports = (mid: ms.paths[mid, importPath()] | loc mid <- component);
    map[loc,set[loc]] extensions = (mid: ms.paths[mid, extendPath()] | loc mid <- component);
    <prepared, ms> = prepareForCompilation(component, imports, extensions, ms, tm);
    ms = doSaveModule(component, imports, extensions, ms, prepared, ms.compilerConfig);
    writeBinaryValueFile(modelOutput, ms.tmodels[moduleName2moduleId(entry)]);
  }
  IO::println(asJSON([("source": m.at.path, "severity": m is error ? "error" : m is warning ? "warning" : "info",
    "message": m.msg, "offset": m.at.offset ? 0, "length": m.at.length ? 0) | m <- tm.messages]));
}

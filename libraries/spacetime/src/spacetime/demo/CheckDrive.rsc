module spacetime::demo::CheckDrive

// Runs the Rascal type checker on every module under lang/spacetime (Drives excepted)
// and prints its errors and warnings, one per line, sorted.

import IO;
import List;
import Message;
import Node;
import String;
import util::Eval;
import util::FileSystem;
import util::Reflective;

int line(loc l) {
  try {
    return l.begin.line;
  }
  catch: return 0;
}

int main(list[str] _) {
  loc root = |cwd:///|;
  PathConfig pcfg = getProjectPathConfig(root, mode = interpreter());
  list[loc] compiler = [ s.parent + "compiler" | loc s <- pcfg.srcs, s.file == "library", exists(s.parent + "compiler") ];
  PathConfig withChecker = pcfg;
  withChecker.srcs += [compiler[0], compiler[0].parent + "typepal"];
  RascalRuntime rt = createRascalRuntime(pcfg = withChecker);
  rt.eval(#void, "import lang::rascalcore::check::Checker;");
  rt.eval(#void, "import lang::rascalcore::check::RascalConfig;");
  rt.eval(#void, "import Message;");
  list[loc] files = sort([ f | loc f <- find(pcfg.projectRoot + "src/main/rascal/lang/spacetime", "rsc"), !endsWith(f.file, "Drive.rsc") ]);
  str config = "rascalCompilerConfig(<pcfg>, warnUnusedFormals = false)";
  if (result(list[Message] msgs) := rt.eval(#list[Message],
        "[ m | program(_, set[Message] ms) \<- check(<files>, <config>), Message m \<- ms ];")) {
    list[str] lines = sort([ "<m.at.path>:<line(m.at)> <getName(m)>: <m.msg>" | Message m <- msgs ]);
    for (str l <- lines) {
      println(l);
    }
    println("<size(lines)> messages");
  }
  return 0;
}

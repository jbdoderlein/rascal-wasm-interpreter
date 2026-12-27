module CheckerProgram

import BrowserChecker;
import IO;
import lang::json::IO;
import util::Benchmark;

@synopsis{Check a case. The file has a list with the name of the entry module and the text of each module.}
private void check(loc file) {
  <entry, sources> = readJSON(#tuple[str, map[str, str]], file);
  try checkSavedModule(entry, sources);
  catch value error: println("thrown: <error>");
}

@synopsis{Check each case in one session. The option `--time` also prints the time of each check.}
void main(list[str] arguments) {
  bool timed = "--time" in arguments;
  for (str path <- arguments, path != "--time") {
    int begin = getNanoTime();
    check(|file:///| + path);
    if (timed) println("nanoseconds: <getNanoTime() - begin>");
  }
}

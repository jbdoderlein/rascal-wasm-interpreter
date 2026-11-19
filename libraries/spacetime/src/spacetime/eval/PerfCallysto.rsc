module spacetime::eval::PerfCallysto

import spacetime::eval::Perf;
import spacetime::eval::Variants;
import spacetime::demo::callysto::Env;
import spacetime::demo::callysto::Callysto;

import List;
import Map;
import Set;
import String;
import util::ShellExec;
import ParseTree;



str callystoEdit(start[Notebook] code, Model _) {
  str src = "<code>";
  str edited = replaceFirst(src, "a = 5", "a = 6");
  if (edited == src) throw "callystoEdit: no cell a = 5";
  return edited;
}

set[int] killed = {};

void killKernel(Model m) {
  if (python() in m.kernels, m.kernels[python()] notin killed) {
    killed += {m.kernels[python()]};
    try killProcess(m.kernels[python()], force = true); catch _: ;
  }
}

Bench[Model, start[Notebook]] callystoBench(str program) {
  start[Notebook] code = parse(#start[Notebook], programDir + "callysto/<program>.callysto");
  list[int] cells = sort([ toInt("<c.id>") | Cell c <- code.top.cells, unpackCell(c).cellType is python ]);
  return bench("Callysto", plainContract, spaceTimeContract, code,
    Msg(start[Notebook] _, Model _, int r) { return runCell(cells[r % size(cells)]); },
    callystoEdit, dispose = killKernel, program = program,
    dir = "callysto", ext = "callysto", mutable = {"Cell", "Content"},
    // the kernels' process ids differ on every run
    observe = value(Model m) { return <m.cells, m.outputs>; });
}

int main(str commit = "unknown", int warmup = 2, int runs = 5, int n = 1000,
         str sizes = "10,100,1000", str parts = "loop", str programs = "small,medium,large",
         int variants = 10) {
  for (str p <- programList(programs)) {
    runParts(callystoBench(p), parseConfig(commit, warmup, runs, n, sizes, parts, variants = variants));
  }
  return 0;
}

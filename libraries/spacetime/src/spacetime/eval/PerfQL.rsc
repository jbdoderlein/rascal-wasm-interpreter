module spacetime::eval::PerfQL

import spacetime::eval::Perf;
import spacetime::eval::Variants;
import spacetime::eval::QLInputs;
import spacetime::demo::ql::Env;
import spacetime::demo::ql::QL;

import ParseTree;

Bench[Model, start[Form]] qlBench(str program) {
  start[Form] code = parse(#start[Form], programDir + "ql/<program>.myql");
  list[str] questions = answerable(code);
  return bench("QL", plainContract, spaceTimeContract, code,
    Msg(start[Form] _, Model m, int r) { return qlAnswer(questions, m.schema, r); },
    str(start[Form] f, Model _) { return qlEdit(f); },
    program = program, dir = "ql", ext = "myql", mutable = {"Question", "Expr", "Type"});
}

int main(str commit = "unknown", int warmup = 2, int runs = 5, int n = 2000,
         str sizes = "10,100,1000", str parts = "loop", str programs = "small,medium,large",
         int variants = 10) {
  for (str p <- programList(programs)) {
    runParts(qlBench(p), parseConfig(commit, warmup, runs, n, sizes, parts, variants = variants));
  }
  return 0;
}

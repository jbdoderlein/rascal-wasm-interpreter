module spacetime::eval::PerfSML

import spacetime::eval::Perf;
import spacetime::eval::Variants;
import spacetime::demo::sml::Env;
import spacetime::demo::sml::StateMachine;

import List;
import Map;
import Set;
import ParseTree;

Msg smlInput(start[Machine] code, Model m, int r) {
  list[str] events = sort(toList(domain(getTransitions(code, m.current))));
  return events == [] ? fire("none") : fire(events[r % size(events)]);
}

str smlEdit(start[Machine] code, Model m)
  = "machine <code.top.name>\n"
  + intercalate("\n", [ "<d>" | Decl d <- code.top.vars ]) + "\n"
  + intercalate("\n", [ stateWithout(s, m.current) | State s <- code.top.states, "<s.name>" != m.current ]);

str stateWithout(State s, str gone)
  = intercalate("\n", ["state <s.name>"] + [ "  <st>" | Stmt st <- s.statements ]
                     + [ "  <t>" | Trans t <- s.transitions, "<t.target>" != gone ]);

Bench[Model, start[Machine]] smlBench(str program)
  = bench("SML", plainContract, spaceTimeContract,
          parse(#start[Machine], programDir + "sml/<program>.stm"), smlInput, smlEdit, program = program,
          dir = "sml", ext = "stm", mutable = {"State", "Decl", "Stmt", "Trans", "Expr", "Type"});

int main(str commit = "unknown", int warmup = 2, int runs = 5, int n = 2000,
         str sizes = "10,100,1000", str parts = "loop", str programs = "small,medium,large",
         int variants = 10) {
  for (str p <- programList(programs)) {
    runParts(smlBench(p), parseConfig(commit, warmup, runs, n, sizes, parts, variants = variants));
  }
  return 0;
}

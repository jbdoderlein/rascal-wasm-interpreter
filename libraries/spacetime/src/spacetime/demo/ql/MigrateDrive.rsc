module spacetime::demo::ql::MigrateDrive

// Headless check of QL's migrateMsg on doSteps: replayed on code that needs fewer or
// more steps, every old evaluation becomes one complete evaluation, and so one step.

import spacetime::core::Trace;
import spacetime::view::Step;
import spacetime::core::Contract;
import spacetime::VM;
import spacetime::demo::ql::SmallStepEnv;

import IO;
import List;
import Set;
import Map;
import String;
import util::Maybe;

STModel[Model, start[Form]] steps(STModel[Model, start[Form]] m, int n) {
  for (int _ <- [0..n]) {
    m = STUpdate(selfMessage(doStep()), m);
  }
  return m;
}

@synopsis{Answer, then step until the form is stable, as the client would.}
STModel[Model, start[Form]] answer(STModel[Model, start[Form]] m, str q, str v) {
  m = STUpdate(subMessage(updateQuestion(q, v)), m);
  while (m.trace.states[m.trace.head].rts.conf is running) {
    m = STUpdate(selfMessage(doStep()), m);
  }
  return m;
}

str ending(RState[Model, start[Form]] s) {
  str r = s.rts.conf is done ? "stable" : "RUNNING";
  if (just(int other) := s.align) {
    r += ", aligned with <other>";
  }
  return r;
}

void check(str label, STModel[Model, start[Form]] m) {
  if (just(d) := m.draft) {
    <_, l> = stepsOf(m);
    set[int] nodes = { l.shownAs[i] | int i <- d.states };
    list[int] loose = sort([ n | n <- nodes, n notin l.group ]);
    list[str] ends = [ "<n> <l.group[n].label>: <ending(d.states[n])>" | n <- sort(toList(nodes)), n in l.group ];
    println("<label>
            '   draft from <d.base>: <size(d.states)> states, loose nodes <loose> (expected only the migration)
            '   <intercalate("\n   ", ends)>");
  } else {
    println("<label>: no draft, status <m.status>");
  }
}

int main(list[str] _) {
  loc src = |project://lipvm-salix/src/main/rascal/lang/spacetime/demo/ql/tax.myql|;
  str old = readFile(src);
  str fewer = replaceAll(replaceAll(old, "\"Did you dfkkjbuy a house in 2010?\"", ""), "hasBoughtHouse: boolean", "");
  str more = replaceAll(old, "hasoldHouse: boolean", "hasoldHouse: boolean \"Anything else?\" extra: boolean");

  STModel[Model, start[Form]] m = wrapModel(example(), smallStepContract)();
  m = STUpdate(selfMessage(startForm()), m);
  m = steps(m, 4);
  m = answer(m, "hasoldHouse", "true");
  m = answer(m, "hasMaintLoan", "true");
  println("old trace: <size(m.trace.states)> states, head <m.trace.head>; old steps end at <sort([ d | <_, l> := stepsOf(m), d <- l.group ])>");

  m = STUpdate(selectState("0"), m);
  m = STUpdate(sourceEdit(fewer), m);
  check("a question fewer", m);

  m = STUpdate(sourceEdit(more), m);
  check("a question more", m);
  return 0;
}

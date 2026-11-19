module spacetime::demo::ql::SafePointDrive

// Headless check of migration at safe points, with QL's small steps: a state is a safe
// point when no pass is running.

import spacetime::core::Trace;
import spacetime::core::Contract;
import spacetime::VM;
import spacetime::demo::ql::SmallStepEnv;

import IO;
import Map;
import String;
import util::Maybe;

void show(str label, STModel[Model, start[Form]] m)
  = println("<label>
            '   head=<m.trace.head> sel=<m.selected> states=<size(m.trace.states)> pending=<m.pendingCode != nothing()> draft=<just(d) := m.draft ? "base <d.base>" : "none"> status=<m.status>
            '   migrations=<{ <p, q> | <p, migration(_, _), q> <- m.trace.graph }>");

int main(list[str] _) {
  loc src = |project://lipvm-salix/src/main/rascal/lang/spacetime/demo/ql/tax.myql|;
  str newSource = replaceAll(readFile(src), "Did dnter a loan?", "Did you enter a loan?");
  DSLContract[Model, start[Form]] c = smallStepContract;
  c.safePoint = safePoint;
  // a migrated model starts a new pass, so the state after a migration is not a safe point
  c.migrateModel = Model(start[Form] _, start[Form] newCode, Model old) {
    return old[conf = startPass(newCode, (), 1)];
  };
  STModel[Model, start[Form]] m = wrapModel(example(), c)();
  m = STUpdate(selfMessage(startForm()), m); // 1, what init asks for: the first pass

  m = STUpdate(sourceEdit(newSource), m);
  show("edit at the head mid-pass: expected pending, no migration", m);

  for (int i <- [1..4]) {
    m = STUpdate(selfMessage(doStep()), m);
  }
  show("3 steps, pass still running: expected still pending", m);

  m = STUpdate(selfMessage(doStep()), m);
  show("step that ends the pass: expected migration 5 -\> 6, nothing pending", m);

  m = STUpdate(selectState("3"), m);
  m = STUpdate(sourceEdit(newSource), m);
  show("edit on 3 (1, 2, 3 mid-pass, 0 the empty form): expected a draft from 0", m);

  m = STUpdate(discardDraft(), m);
  m = STUpdate(goLive(), m);
  m = STUpdate(pause(), m); // making the draft paused the program
  for (int i <- [1..5]) {
    m = STUpdate(selfMessage(doStep()), m);
  }
  m = STUpdate(subMessage(updateQuestion("hasoldHouse", "true")), m);
  m = STUpdate(selfMessage(doStep()), m);
  show("after the migration: stable at 10, then an answer (11) and a step (12)", m);
  for (int i <- [0..13]) {
    println("   <i>: <m.trace.states[i].rts.conf is done ? "done" : "running">");
  }

  m = STUpdate(selectState("11"), m);
  m = STUpdate(sourceEdit(readFile(src)), m);
  show("edit on 11 (mid-pass): expected a draft from 10, the safe state before it", m);

  m = STUpdate(discardDraft(), m);
  m = STUpdate(selectState("7"), m);
  m = STUpdate(sourceEdit(readFile(src)), m);
  show("edit on 7 (mid-pass, only 6 before it, reached by the migration): expected status unsafe", m);
  return 0;
}

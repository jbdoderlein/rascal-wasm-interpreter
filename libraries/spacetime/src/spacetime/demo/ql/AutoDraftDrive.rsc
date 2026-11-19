module spacetime::demo::ql::AutoDraftDrive

// Headless check of spacetime without autoDraft: a code edit waits for runMigration().

import spacetime::core::Trace;
import spacetime::core::Contract;
import spacetime::VM;
import spacetime::demo::ql::SmallStepEnv;

import IO;
import Map;
import String;
import util::Maybe;

void show(str label, STModel[Model, start[Form]] m, str newSource) {
  str unapplied = just(<int at, _>) := m.unapplied ? "on <at>" : "none";
  println("<label>
          '   head=<m.trace.head> sel=<m.selected> states=<size(m.trace.states)> unapplied=<unapplied> editor shows new code=<contains("<shownCode(m)>", "Did you enter")>
          '   pending=<m.pendingCode != nothing()> draft=<just(d) := m.draft ? "base <d.base>" : "none"> migrations=<{ <p, q> | <p, migration(_, _), q> <- m.trace.graph }> status=<m.status>");
}

STModel[Model, start[Form]] steps(STModel[Model, start[Form]] m, int n) {
  for (int _ <- [0..n]) {
    m = STUpdate(selfMessage(doStep()), m);
  }
  return m;
}

int main(list[str] _) {
  loc src = |project://lipvm-salix/src/main/rascal/lang/spacetime/demo/ql/tax.myql|;
  str newSource = replaceAll(readFile(src), "Did dnter a loan?", "Did you enter a loan?");
  STModel[Model, start[Form]] m = wrapModel(example(), smallStepContract, autoDraft = false)();
  m = STUpdate(selfMessage(startForm()), m);
  m = steps(m, 4); // stable at 5

  m = STUpdate(selectState("3"), m);
  m = STUpdate(sourceEdit(newSource), m);
  show("edit on 3: expected kept on 3, no draft, the editor shows it", m, newSource);

  m = STUpdate(selectState("5"), m);
  show("select 5: expected still kept on 3, the editor shows 5 own code", m, newSource);

  m = STUpdate(runMigration(), m);
  show("migrate: expected a draft from 0 (3 is in the folded startForm step), nothing kept", m, newSource);

  m = STUpdate(discardDraft(), m);
  m = STUpdate(goLive(), m);
  m = STUpdate(pause(), m); // making the draft paused the program
  m = STUpdate(sourceEdit(newSource), m);
  show("edit at the head 5: expected kept on 5, no migration", m, newSource);

  m = STUpdate(subMessage(updateQuestion("hasoldHouse", "true")), m);
  show("an answer runs (6): expected the edit follows the head, kept on 6", m, newSource);

  m = STUpdate(runMigration(), m);
  show("migrate mid-pass: expected pending, applied at the next safe point", m, newSource);

  m = steps(m, 13);
  show("pass done: expected a migration after the stable state, nothing pending", m, newSource);
  return 0;
}

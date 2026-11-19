module spacetime::demo::ql::NestingDrive

// Headless check of steps from `nesting`, with QL's small steps: the evaluation an
// answer starts (up to the stable form) is one step. Only messages open steps: not the
// root, not a migration.

import spacetime::core::Trace;
import spacetime::view::Step;
import spacetime::core::Contract;
import spacetime::view::View;
import spacetime::VM;
import spacetime::demo::ql::SmallStepEnv;

import salix::Core;
import IO;
import List;
import Set;
import Map;
import String;
import util::Maybe;

void show(str label, STModel[Model, start[Form]] m) {
  <_, l> = stepsOf(m);
  println("<label>
          '   sel=<m.selected> head=<m.trace.head> expanded=<m.expanded> draft=<just(d) := m.draft ? "base <d.base>" : "none">
          '   nodes=<sort(toList(range(l.shownAs)))>
          '   groups=<sort([ <d, l.group[d].label> | d <- l.group ])>
          '   boxes=<[ <boxName(b), l.boxes[b].label> | b <- l.boxes ]>");
}

STModel[Model, start[Form]] steps(STModel[Model, start[Form]] m, int n) {
  for (int _ <- [0..n]) {
    m = STUpdate(selfMessage(doStep()), m);
  }
  return m;
}

int main(list[str] _) {
  loc src = |project://lipvm-salix/src/main/rascal/lang/spacetime/demo/ql/tax.myql|;
  STModel[Model, start[Form]] m = wrapModel(example(), smallStepContract)();
  m = STUpdate(selfMessage(startForm()), m);                           // 1, what init asks for
  m = steps(m, 4);                                                     // 2-5: first evaluation
  m = STUpdate(subMessage(updateQuestion("hasoldHouse", "true")), m); // 6
  m = steps(m, 13);                                                    // 7-19
  show("expected: 0 the empty form, 5 the folded startForm 1-5, 19 the folded answer 6-19", m);

  m = STUpdate(stepPrev(), m);
  show("step back over the answer: expected sel 5", m);

  m = STUpdate(stepNext(), m);
  m = STUpdate(stepIn(), m);
  show("step in on 19: expected box around 6-19, sel 6", m);

  m = STUpdate(stepNext(), m);
  m = STUpdate(stepNext(), m);
  show("two steps over inside: expected sel 8", m);

  m = STUpdate(stepOut(), m);
  show("step out: expected folded again, sel 19", m);

  <_, l> = stepsOf(m);
  println("   safe display nodes: <sort([ d | d <- range(l.shownAs), isSafe(m, m.trace.states[d]) ])> (expected 0, 5 and 19)");

  str newSource = replaceAll(readFile(src), "Did dnter a loan?", "Did you enter a loan?");
  m = STUpdate(sourceEdit(newSource), m); // on 19, the head: applied at once (20), it is stable
  m = STUpdate(selectState("19"), m);
  m = STUpdate(sourceEdit(readFile(src)), m);
  show("edit on the folded answer 19 (not the head any more): expected a draft from 5, before the step", m);
  m = STUpdate(discardDraft(), m);
  m = STUpdate(discardBranch("20"), m);

  m = STUpdate(selectState("5"), m);
  m = STUpdate(sourceEdit(newSource), m);
  show("edit on the folded startForm 5: expected a draft from 0, the replayed startForm and answer each one folded step", m);

  m = STUpdate(discardDraft(), m);
  m = STUpdate(goLive(), m);
  m = STUpdate(pause(), m); // making the draft paused the program
  m = STUpdate(sourceEdit(newSource), m);                              // 21: migration at the head (20 was discarded)
  m = steps(m, 7);                                                     // 22-28: its evaluation
  m = STUpdate(subMessage(updateQuestion("hasoldHouse", "false")), m); // 29
  m = steps(m, 7);                                                     // 30-36
  show("migration at the head: 21-28 each a node, 36 the folded answer 29-36", m);

  // the view renders with boxes and groups
  m = STUpdate(stepIn(), m);
  render(m, void(STModel[Model, start[Form]] x) { STView(x); });
  println("view rendered");
  return 0;
}

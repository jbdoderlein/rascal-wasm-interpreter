module spacetime::demo::clock::StateEditDrive

// Headless check of state edits (setState) with the clock.

import spacetime::core::Trace;
import spacetime::core::Contract;
import spacetime::view::View;
import spacetime::VM;
import spacetime::view::TraceCache;
import spacetime::demo::clock::Env;

import salix::Core;
import IO;
import List;
import Map;
import util::Maybe;

int failures = 0;

void check(str label, bool ok) {
  if (!ok) {
    failures += 1;
  }
  println("<ok ? "ok  " : "FAIL"> <label>");
}

set[tuple[int,int]] edits(STModel[Model, start[Clock]] m, bool inl)
  = { <p, q> | <p, ModelStep[Msg, start[Clock]] s:stateEdit(_), q> <- m.trace.graph, s.inline == inl };

int main(list[str] _) {
  DSLContract[Model, start[Clock]] c = spaceTimeContract;
  STModel[Model, start[Clock]] m = wrapModel(example(), c)();
  for (int _ <- [0..3]) {
    m = STUpdate(subMessage(tick(0)), m); // states 1, 2, 3
  }
  check("3 ticks", m.trace.head == 3 && m.trace.states[3].rts.time == 4);

  // R1: a state edit pauses; R6: at the leaf of the head, inline
  m = STUpdate(setState("model(42, true)"), m);
  check("inline edit pauses", m.paused);
  check("inline edit: new head after 3", m.trace.head == 4 && edits(m, true) == {<3, 4>} && m.status == []);
  check("inline edit: model set, code kept", m.trace.states[4].rts == model(42, true) && m.trace.states[4].code == m.trace.states[3].code);
  check("R8: selection on the new head", m.selected == 4);
  check("inline edit not aligned", m.trace.states[4].align == nothing());
  check("cache class inlinestateedited", <"4", "inlinestateedited"> in m.cache.classes);

  // the program goes on from the edited model
  m = STUpdate(pause(), m);
  m = STUpdate(subMessage(tick(0)), m); // 5
  check("runs on from the edited model", m.trace.head == 5 && m.trace.states[5].rts.time == 43);

  // R7: in the past, a new branch; the old future stays
  m = STUpdate(pause(), m);
  m = STUpdate(selectState("1"), m);
  m = STUpdate(setState("model(7, false)"), m);
  check("branch edit: new node from 1", m.trace.head == 6 && edits(m, false) == {<1, 6>});
  check("branch edit: aligned with 1", m.trace.states[6].align == just(1));
  check("branch edit: old future kept", 5 in m.trace.states && m.selected == 6);
  check("cache class stateedited", <"6", "stateedited"> in m.cache.classes);
  check("branchFuture of 1 does not cross the branch edit", 6 notin branchFuture(m.trace, 1));
  check("branchFuture of 3 crosses the inline edit", branchFuture(m.trace, 3) == [4, 5]);

  // errors
  m = STUpdate(setState("model(\"x\")"), m);
  check("parse error", m.status == ["state parse"] && size(m.trace.states) == 7);
  STModel[Model, start[Clock]] g = wrapModel(example(), c)();
  g = STUpdate(setState("5"), g);
  check("R4: not a model", g.status == ["state parse"] && size(g.trace.states) == 1);
  DSLContract[Model, start[Clock]] unsafe = c;
  unsafe.safePoint = bool(start[Clock] _, Model x) { return x.time != 1; };
  STModel[Model, start[Clock]] u = wrapModel(example(), unsafe)();
  u = STUpdate(setState("model(3, true)"), u);
  check("R3: not a safe point", u.status == ["unsafe state"] && size(u.trace.states) == 1);

  // R9: a draft from before the inline edit replays the ticks only, not the edit
  m = STUpdate(selectState("2"), m);
  m = STUpdate(sourceEdit("incr 2"), m);
  if (just(Draft[Model, Msg, start[Clock]] d) := m.draft) {
    check("draft skips the state edit", !any(<_, ModelStep[Msg, start[Clock]] s, _> <- d.graph, stateEdit(_) := s));
    check("draft replays the ticks around it", size([ 1 | <_, modelInteraction(_, _), _> <- d.graph ]) == 2);
  } else {
    check("draft built", false);
  }
  // R2: no state edit with a draft open
  m = STUpdate(setState("model(1, true)"), m);
  check("refused with a draft open", m.status == ["draft"]);
  m = STUpdate(discardDraft(), m);

  // a branch state edit can be discarded
  m = STUpdate(discardBranch("6"), m);
  check("discard the state-edit branch", 6 notin m.trace.states && m.trace.head == 1);

  // the view renders the model editor, paused on a committed state
  m = STUpdate(selectState("2"), m);
  m = STUpdate(stateSourceEdit("model(9, true)"), m);
  str html = "<render(m, void(STModel[Model, start[Clock]] x) { STView(x); })>";
  check("editor closed by default", /st-state-edit/ !:= html && /Edit model/ := html);
  m = STUpdate(toggleStateEditor(), m);
  html = "<render(m, void(STModel[Model, start[Clock]] x) { STView(x); })>";
  check("view shows the model editor", /st-state-edit/ := html && /model\(9, true\)/ := html);
  println(failures == 0 ? "all ok" : "<failures> failure(s)");
  return failures;
}

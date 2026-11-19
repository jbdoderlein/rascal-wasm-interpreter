module spacetime::demo::callysto::Drive

// Headless check of code edits sent by the notebook view (codeEdit), not run as messages.

import spacetime::core::Trace;
import spacetime::core::Contract;
import spacetime::VM;
import spacetime::demo::callysto::Env;
import spacetime::demo::callysto::Callysto;

import salix::Core;
import salix::Node;
import IO;
import Map;
import String;
import util::Maybe;

void show(str label, STModel[Model, start[Notebook]] m) {
  println("<label>
          '   head=<m.trace.head> sel=<m.selected> states=<size(m.trace.states)> paused=<m.paused> status=<m.status>
          '   msgs=<[ s | <_, modelInteraction(Msg s, _), _> <- m.trace.graph ]> migrations=<{ <p, q> | <p, migration(_, _), q> <- m.trace.graph }>
          '   draft=<just(d) := m.draft ? "base <d.base>" : "none">
          '   shown code=<replaceAll("<shownCode(m)>", "\n", " | ")>");
}

int main(list[str] _) {
  start[Notebook] code = example();
  println("parseCell 2: <replaceAll("<parseCell(code, "2", " b = 7 ")>", "\n", " | ")>");

  STModel[Model, start[Notebook]] m = wrapModel(code, spaceTimeContract)();
  m = STUpdate(subMessage(runCell(2)), m);
  show("run cell 2: expected one msg", m);

  m = STUpdate(subMessage(codeEdit("2", " a = 10 ")), m);
  show("edit cell 2 at the head: expected a migration, no new msg, code has a = 10", m);

  m = STUpdate(pause(), m);
  m = STUpdate(subMessage(codeEdit("3", " a * 2 ")), m);
  show("edit cell 3 while paused: expected applied anyway", m);

  m = STUpdate(selectState("0"), m);
  m = STUpdate(snapshotMessage(codeEdit("1", " #Other ")), m);
  show("edit cell 1 on past state 0: expected a draft", m);

  m = STUpdate(discardDraft(), m);
  m = STUpdate(goLive(), m);
  m = STUpdate(subMessage(codeEdit("2", " x £ y ")), m);
  show("edit with a pound sign: expected status parse, nothing changed", m);

  m = STUpdate(sourceEdit("[1] {markdown} £ #T £ [2] {python} £ a = 1 £"), m);
  show("whole edit from the source pane: expected 2 cells", m);

  m = STUpdate(subMessage(subMessage(codeEdit("2", " a = 3 "))), m);
  show("codeEdit one level down (nested spacetime): expected not taken by this level", m);

  m = STUpdate(goLive(), m);
  m = STUpdate(subMessage(codeEdit("+python", "")), m);
  m = STUpdate(subMessage(codeEdit("+markdown", "")), m);
  show("add a python then a markdown cell: expected cells 3 and 4", m);
  m = STUpdate(subMessage(codeEdit("3", "a * 3")), m);
  show("edit the new cell 3", m);

  Node n = render(m.trace.states[m.trace.head].rts, partial(view, shownCode(m)));
  println("view renders: <contains("<n>", "textarea")>");

  // Without spacetime: read-only cells, no code edit
  Model plain = update(runCell(3), code, update(runCell(2), code, init(code)));
  str shown = "<render(plain, partial(plainView, code))>";
  println("plain view: textarea=<contains(shown, "textarea")> codeEdit=<contains(shown, "codeEdit")> outputs=<plain.outputs>");
  return 0;
}

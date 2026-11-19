module spacetime::demo::meta::ControlDrive

import spacetime::core::Trace;
import spacetime::core::Contract;
import spacetime::view::View;
import spacetime::VM;
import spacetime::meta::ControlMeta;
import spacetime::demo::itlogo::Env;
import spacetime::demo::itlogo::Logo;
import salix::Core;
import salix::Node;
import salix::Diff;
import Set;
import ParseTree;
import IO;
import Map;
import util::Maybe;

alias M = STModel[STModel[Model,start[Logo]],start[Control]];

void show(str label, M m) {
  STModel[Model,start[Logo]] inner = selectedState(m).rts;
  println("<label>
          '   outer sel=<m.selected> head=<m.trace.head> draft=<m.draft != nothing()> <m.status> code=\"<selectedState(m).code>\"
          '   inner sel=<inner.selected> head=<inner.trace.head> states=<size(inner.trace.states)> pos=<selectedState(inner).rts.pos>");
}

int main(list[str] _) {
  switchTo("control");
  M m = wrapModel(parse(#start[Control], "migrateModel = default"),
          controlContract(example(), spaceTimeContract,
            migrateModels = ("reset": resetMigrate)))();
  show("init", m);
  m = STUpdate(subMessage(subMessage(do())), m);           show("logo Do", m);
  m = STUpdate(subMessage(sourceEdit("forward 50")), m);   show("inner edit at head (default: keeps pos)", m);
  int beforeSwitch = m.trace.head;
  m = STUpdate(sourceEdit("migrateModel = reset"), m);     show("control: reset", m);
  m = STUpdate(subMessage(sourceEdit("forward 30")), m);   show("inner edit at head (reset: pos 0,0)", m);
  m = STUpdate(sourceEdit("migrateModel = nope"), m);      show("control: unknown option", m);
  m = STUpdate(sourceEdit("align = reset"), m);            show("control: option of another part", m);
  m = STUpdate(selectState("1"), m);                        show("outer select 1 (after Do, before the inner edit)", m);
  m = STUpdate(sourceEdit("migrateModel = reset"), m);     show("control: reset at #1 (replay inner session under reset)", m);
  m = STUpdate(selectState("<beforeSwitch>"), m);           show("outer select #<beforeSwitch>: original run, default migration", m);
  Node plain = render(m, STView);
  m = STUpdate(selectState("<max(draftNodes(m.draft))>"), m); show("outer select draft leaf (compare view)", m);
  Node compared = render(m, STView);
  println("aliens: <[ h.attrs["id"] | /Node h := compared, isAlien(h) ]>");
  println("old side maps: <[ h.events["click"] | /Node h := compared, h has tagName, h.tagName == "button", [hnode(txt(), contents = "▶ Do")] := h.kids ]>");
  Patch p = diff(plain, compared);
  println("aliens rebuilt plain to compare: <[ a["id"] | /Edit e := p, e has html, /map[str,str] a := e.html, (a["class"] ? "") == "salix-alien" ]>");
  println("aliens patched in place: <[ v | /Edit e := p, e has name, e.name == "id", str v := e.val ]>");
  return 0;
}

module spacetime::demo::alldsls::Drive

// Headless check of all DSLs composed on one trace.

import spacetime::core::Trace;
import spacetime::core::Contract;
import spacetime::view::View;
import spacetime::VM;
import spacetime::meta::Compose;
import spacetime::demo::alldsls::Env;
import spacetime::demo::itlogo::Env;
import spacetime::demo::clock::Env;
import spacetime::demo::ql::Env;
import spacetime::demo::minim::Env;
import spacetime::demo::sml::Env;
import spacetime::demo::callysto::Env;

import salix::Core;
import salix::Node;
import IO;
import List;
import Map;

void show(str label, STModel[list[value], list[value]] m) {
  list[value] rts = selectedState(m).rts;
  println("<label>: sel=<m.selected> head=<m.trace.head> states=<size(m.trace.states)> <m.status>");
  for (int i <- index(rts)) {
    println("   <i>: <"<rts[i]>"[..110]>");
  }
}

int main(list[str] _) {
  switchTo("all");
  list[Part] parts = allDSLs();
  STModel[list[value], list[value]] m = wrapModel([ p.code | Part p <- parts ], compose(parts, assemble = grid))();
  show("init", m);
  println("subs: <composeSubs(parts)(selectedState(m).rts)>");

  m = STUpdate(subMessage(part("logo", do())), m);                          show("logo do", m);
  m = STUpdate(subMessage(part("clock", tick(0))), m);                      show("clock tick", m);
  m = STUpdate(subMessage(part("ql", updateQuestion("hasoldHouse", "true"))), m);  show("ql: hasoldHouse = true", m);
  m = STUpdate(subMessage(part("minim", incrVar("x"))), m);                 show("minim: button x", m);
  m = STUpdate(regionEdit("minim", "var x = 10\nbutton x\nprint x + 1"), m); show("minim: edit x = 10", m);
  m = STUpdate(subMessage(part("stm", fire("open"))), m);                   show("stm: open", m);
  m = STUpdate(subMessage(part("callysto", runCell(1))), m);                show("callysto: run cell 1", m);

  // a code edit from a part's view: wrap keeps it a code edit, of the part's region
  Msg edit = wrap("callysto")(codeEdit("3", "a + 3"));
  println("wrapped cell edit: <edit>");
  m = STUpdate(subMessage(edit), m);                                        show("callysto: cell 3 edited", m);
  println("callysto code: <"<selectedState(m).code[6]>">");

  Node n = render(m, STView);
  println("cards: <[ l | /Node h := n, h has attrs, (h.attrs["class"] ? "") == "st-part-label", [hnode(_, contents = str l)] := h.kids ]>");
  println("tabs: <[ h.attrs["id"] | /Node h := n, h has tagName, h.tagName == "input", (h.attrs["type"] ? "") == "radio" ]>");
  return 0;
}

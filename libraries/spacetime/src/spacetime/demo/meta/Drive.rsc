module spacetime::demo::meta::Drive

// Drives the SpaceTime² app through salix's request loop, as the browser would:
// handlers are looked up in the rendered DOM and sent back encoded.

import spacetime::core::Trace;
import spacetime::view::View;
import spacetime::VM;
import spacetime::meta::ControlMeta;
import spacetime::demo::itlogo::Env;
import spacetime::demo::itlogo::Logo;
import salix::Core;
import salix::Node;
import salix::App;
import ParseTree;
import IO;
import List;
import Map;
import util::Maybe;
import String;

STModel[STModel[Model,start[Logo]],start[Control]] last = wrapModel(parse(#start[Control], ""), controlContract(example(), spaceTimeContract))();

SalixApp[STModel[STModel[Model,start[Logo]],start[Control]]] app = makeApp("drive",
  wrapModel(parse(#start[Control], ""), controlContract(example(), spaceTimeContract)), STView,
  STModel[STModel[Model,start[Logo]],start[Control]](Msg msg, STModel[STModel[Model,start[Logo]],start[Control]] m) {
    last = STUpdate(msg, m);
    return last;
  });

Node current() {
  switchTo("drive");
  Node n = render(last, STView);
  switchFrom("drive");
  return n;
}

list[Node] withText(Node n, str tn, str label)
  = [ h | /Node h := n, h has tagName, h.tagName == tn,
          [hnode(txt(), contents = label)] := h.kids ];

void send(Hnd h, map[str, value] extra) {
  if (handler(str _, handle(int id, maps = list[int] maps)) := h) {
    app.rr(message(("id": id, "maps": intercalate(";", maps)) + extra));
  }
}

Node innerApp(Node n) {
  for (/Node h := n, h has attrs, (h.attrs["class"] ? "") == "st-app", h != n) {
    return h;
  }
  throw "no inner app";
}

// The inner app is rendered inside the outer one: the outer level is everything else.
list[Node] at(bool inner, bool(Node) p) {
  Node n = current();
  list[Node] ins = [ h | /Node h := innerApp(n), p(h) ];
  return inner ? ins : [ h | /Node h := n, p(h), h notin ins ];
}

void click(str label, bool inner = false) {
  list[Node] bs = at(inner, bool(Node h) {
    return h has tagName && h.tagName == "button" && [hnode(txt(), contents = label)] := h.kids;
  });
  if (bs == []) {
    println("  !! no button \"<label>\"");
    return;
  }
  send(bs[0].events["click"], ("type": "nothing"));
}

void edit(str source, bool inner = false) {
  list[Node] ts = at(inner, bool(Node h) {
    return h has tagName && h.tagName == "textarea" && "input" in h.events;
  });
  send(ts[0].events["input"], ("type": "string", "value": source));
}

// lcyto has no DOM event: the browser reads its click handler from the alien's extras.
str handlerOf(str graph) {
  for (/Node h := current(), h has attrs, (h.attrs["id"] ? "") == graph, "handler" in h.extra) {
    if (str j := h.extra["handler"]) {
      return j;
    }
  }
  throw "no graph <graph>";
}

void selectNode(str graph, str nodeId) {
  if (/"id":<id:[0-9]+>,"maps":\[<ms:[0-9,]*>\]/ := handlerOf(graph)) {
    app.rr(message(("id": toInt(id), "maps": replaceAll(ms, ",", ";"),
                    "type": "string", "value": nodeId)));
  }
}

void show(str label) {
  STModel[Model,start[Logo]] inner = selectedState(last).rts;
  println("<label>
          '   outer sel=<last.selected> head=<last.trace.head> states=<size(last.trace.states)> paused=<last.paused> draft=<last.draft != nothing()> <last.status>
          '   inner sel=<inner.selected> head=<inner.trace.head> states=<size(inner.trace.states)> paused=<inner.paused> draft=<inner.draft != nothing()> pos=<selectedState(inner).rts.pos> <inner.status>");
}

int main(list[str] _) {
  app.rr(boot());
  app.rr(begin());
  show("init");
  click("▶ Do", inner = true);             show("logo Do");
  click("▶ Do", inner = true);             show("logo Do");
  selectNode("trace1", "1");          show("inner trace: select 1");
  edit("forward 50", inner = true);        show("inner source edit at #1 (inner draft)");
  click("Commit", inner = true);     show("inner Commit");
  click("Go live", inner = true);    show("inner Go live");
  println("inner graph handler, outer live: <handlerOf("trace1")>");
  selectNode("trace", "2");          show("outer trace: select 2");
  println("inner graph handler, outer past: <handlerOf("trace1")>");
  click("▶ Do", inner = true);             show("logo Do while outer shows the past (snapshot, dropped)");
  selectNode("trace1", "0");          show("inner trace click while outer shows the past");
  edit("  ");               show("outer source edit at #2 (outer draft: replay inner UI session)");
  click("Go live");         show("outer Go live");
  click("▶ Do", inner = true);             show("logo Do while outer paused");
  click("Run");             show("outer Run");
  click("▶ Do", inner = true);             show("logo Do");
  click("Commit");          show("outer Commit");
  return 0;
}

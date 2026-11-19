module spacetime::demo::logo::StateEditDrive

// Headless check of a state edit with Logo: an ADT model with lists and maps.

import spacetime::core::Trace;
import spacetime::view::View;
import spacetime::VM;
import spacetime::demo::logo::Env;

import IO;

int main(list[str] _) {
  STModel[Model, start[Logo]] m = wrapModel(example(), spaceTimeContract)();
  Model first = m.trace.states[0].rts;
  m = STUpdate(setState(printModel(first)), m);
  bool ok = m.status == [] && m.trace.head == 1 && m.trace.states[1].rts == first;
  m = STUpdate(setState(printModel(first[angle = 90])), m);
  ok = ok && m.status == [] && m.trace.states[2].rts.angle == 90;
  println(ok ? "all ok" : "FAIL: <m.status>");
  return ok ? 0 : 1;
}

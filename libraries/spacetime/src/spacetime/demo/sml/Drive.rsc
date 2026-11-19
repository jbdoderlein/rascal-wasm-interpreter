module spacetime::demo::sml::Drive

// Headless check of migrateMachine: a removed current state falls back to the last visited one that exists.

import spacetime::core::Trace;
import spacetime::core::Contract;
import spacetime::VM;
import spacetime::demo::sml::Env;

import IO;

str noLocked = "machine Doors
               'state closed
               '  open =\> opened
               'end
               'state opened
               '  close =\> closed
               'end";

str onlyOpened = "machine Doors
                 'state opened
                 'end
                 'state other
                 'end";

str noneVisited = "machine Doors
                  'state fresh
                  'end";

void show(str label, STModel[Model, start[Machine]] m) {
  println("<label>: <m.trace.states[m.trace.head].rts.current> status=<m.status>");
}

int main(list[str] _) {
  STModel[Model, start[Machine]] m = wrapModel(example(), spaceTimeContract)();
  for (str e <- ["open", "close", "lock"]) {
    m = STUpdate(subMessage(fire(e)), m);
  }
  show("run closed, opened, closed, locked: expected locked", m);

  m = STUpdate(sourceEdit(noLocked), m);
  show("remove locked: expected closed", m);

  m = STUpdate(sourceEdit(onlyOpened), m);
  show("remove closed too (re-migrates from locked): expected opened", m);

  m = STUpdate(sourceEdit(noneVisited), m);
  show("no visited state left: expected the initial state, fresh", m);
  return 0;
}

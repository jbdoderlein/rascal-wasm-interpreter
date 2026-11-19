module spacetime::demo::sml::ReplayDrive

// Headless check: a draft replays its branch across inline migrations, and migrateMsg
// gets the code each message originally ran under.

import spacetime::core::Trace;
import spacetime::core::Contract;
import spacetime::VM;
import spacetime::demo::sml::Env;

import IO;
import Map;
import util::Maybe;
import ParseTree;
import spacetime::demo::sml::StateMachine;

str machine(str name) = "machine <name>
                        'state closed
                        '  open =\> opened
                        'end
                        'state opened
                        '  close =\> closed
                        'end";

int main(list[str] _) {
  DSLContract[Model, start[Machine]] c = spaceTimeContract;
  c.migrateMsg = list[Msg](start[Machine] old, start[Machine] new, Model oldM, Model newM, Msg msg) {
    println("   migrateMsg <msg> from <old.top.name> to <new.top.name>, old model <oldM.current>, new model <newM.current>");
    return [msg];
  };
  STModel[Model, start[Machine]] m = wrapModel(parse(#start[Machine], machine("C0")), c)();
  m = STUpdate(subMessage(fire("open")), m);   // 1
  m = STUpdate(subMessage(fire("close")), m);  // 2
  m = STUpdate(sourceEdit(machine("C1")), m);  // 3: inline migration
  m = STUpdate(subMessage(fire("open")), m);   // 4
  m = STUpdate(subMessage(fire("close")), m);  // 5
  println("trace: <sort([ <p, s is migration ? "migration" : "<s.interaction>", q> | <p, s, q> <- m.trace.graph ])>");
  println("branchFuture(1) = <branchFuture(m.trace, 1)>");

  m = STUpdate(selectState("1"), m);
  m = STUpdate(sourceEdit(machine("C2")), m);
  if(just(d) := m.draft){
    println("draft from <d.base>: <sort([ <p, s is migration ? "migration" : "<s.interaction>", q> | <p, s, q> <- d.graph ])>");
    println("align: <( i : d.states[i].align | i <- d.states )>");
  } else {
    println("no draft, status <m.status>");
  }

  // an edit after the inline migration, on a state that is not safe, may go back across it
  return 0;
}

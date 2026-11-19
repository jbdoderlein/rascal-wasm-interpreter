module spacetime::demo::ql::SmallStepDrive

// Headless check of QL's small steps: an answer starts a pass, each doStep visits a
// question and, while evaluation runs, update sends the next doStep.

import spacetime::demo::ql::SmallStepEnv;
import spacetime::App;

import salix::App;
import salix::Core;

import IO;
import List;

Model run(start[Form] f, Model m) {
  while (m.conf is running) {
    m = update(doStep(), f, m);
    println("  <status(m.conf)>   shown: <[ q | q <- m.order, m.display[q] ]>");
  }
  return m;
}

@synopsis{What the client sends back for a `send` command.}
SalixRequest reply(command("send", Handle h)) = message(("type": "nothing", "id": h.id));

@synopsis{Play the client: answer each command until update sends none; the number of round trips.}
int drain(SalixApp[Model] app, SalixResponse r) {
  int n = 0;
  while (next([Cmd c, *_], _, _) := r) {
    r = app.rr(reply(c));
    n += 1;
  }
  return n;
}

int main(list[str] _) {
  start[Form] f = example();
  Model m = update(startForm(), f, init(f)); // what init asks for
  println("init");
  m = run(f, m);

  println("hasoldHouse = true");
  m = run(f, update(updateQuestion("hasoldHouse", "true"), f, m));

  println("sellingPrice = 120, then privateDebt = 50 before the pass reads it");
  m = update(updateQuestion("sellingPrice", "120"), f, m);
  m = update(doStep(), f, m);
  m = run(f, update(updateQuestion("privateDebt", "50"), f, m));
  println("valueResidue = <m.env["valueResidue"].val>");

  println("hasoldHouse = false");
  m = run(f, update(updateQuestion("hasoldHouse", "false"), f, m));

  println("salix app: the doSteps come from send commands");
  SalixApp[Model] app = plainApp("root", example(), smallStepContract);
  app.rr(boot());
  println("  init: <drain(app, app.rr(begin()))> messages (startForm, then the doSteps)");
  // the handle of the hasoldHouse checkbox is not known here: encode the answer as the view would
  switchTo(app.id);
  Handle h = encode(updateQuestion("hasoldHouse", "true"));
  switchFrom(app.id);
  println("  hasoldHouse = true: <drain(app, app.rr(message(("type": "nothing", "id": h.id))))> doSteps");
  return 0;
}

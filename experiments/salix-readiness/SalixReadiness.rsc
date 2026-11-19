module SalixReadiness
import salix::demo::basic::Counter;
import salix::App;
import salix::Node;

bool counterCycle() {
  app = counterApp();
  first = app.rr(boot());
  if (first.doc.kids[1].kids[2].kids[0].contents != "0") return false;
  started = app.rr(begin());
  if (!(started is next)) return false;
  for (int i <- [0..10]) app.rr(message(("type":"nothing", "id":1, "maps":"")));
  for (int i <- [0..3]) app.rr(message(("type":"nothing", "id":2, "maps":"")));
  finalDocument = app.rr(boot());
  return finalDocument.doc.kids[1].kids[2].kids[0].contents == "7";
}

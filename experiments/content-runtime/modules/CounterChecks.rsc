module CounterChecks
import salix::demo::basic::Counter;
import salix::App;
import salix::HTML;
import salix::Core;
import salix::Node;
import salix::Diff;
import Content;
import lang::json::IO;

bool cycle() {
  SalixApp[Model] app=counterApp(id="content-counter");
  SalixResponse first=app.rr(boot());
  SalixResponse initialReply=app.rr(begin());
  switchTo(app.id);
  Hnd plus=succeed(inc());
  Hnd minus=succeed(dec());
  switchFrom(app.id);
  SalixResponse last=noop();
  for(_ <- [0..10]) last=app.rr(message(("type":"nothing","id":plus.handle.id)));
  for(_ <- [0..3]) last=app.rr(message(("type":"nothing","id":minus.handle.id)));
  SalixResponse finishedReply=app.rr(boot());
  return first is document && initialReply is next && last is next && finishedReply is document
    && first.doc.kids[1].kids[2].kids[0].contents=="0"
    && finishedReply.doc.kids[1].kids[2].kids[0].contents=="7"
    && last.patch.patches[0].patches[0].edits[0].contents=="7";
}

bool contentRoundtrip() {
  Content web=counterWebApp();
  Response page=web.callback(get("/"));
  Response initialReply=web.callback(get("/root/init"));
  switchTo("root");
  Hnd plus=succeed(inc());
  switchFrom("root");
  str payload=asJSON(("type":"nothing","id":plus.handle.id));
  Response changed=web.callback(get("/root/msg",parameters=("payload":payload)));
  return page is response && page.mimeType=="text/html"
    && initialReply is jsonResponse && changed is jsonResponse
    && map[str,value] result := changed.val
    && Patch changes := result["patch"]
    && changes.patches[0].patches[0].edits[0].contents=="1";
}

module BrowserAdapterStudy

import salix::demo::basic::Counter;
import salix::App;
import salix::Core;
import salix::HTML;
import Content;
import lang::json::IO;

Content application = counterWebApp();

str documentJSON() {
  Response r = application.callback(get("/"));
  return asJSON(("status": "ok", "mimeType": r.mimeType, "body": r.content));
}

str initialJSON() = asJSON(application.callback(get("/root/init")).val);

str incrementJSON() {
  switchTo("root");
  Hnd plus = succeed(inc());
  switchFrom("root");
  str payload = asJSON(("type": "nothing", "id": plus.handle.id));
  return asJSON(application.callback(get("/root/msg", parameters=("payload": payload))).val);
}

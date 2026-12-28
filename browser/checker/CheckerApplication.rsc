module CheckerApplication

import BrowserChecker;
import Content;

@synopsis{A checker for the Content interface. The path of a request is the entry module after `/`. The parameters are the module texts.}
Content checkerApplication() = content("checker", Response (Request request) {
  checkSavedModule(request.path[1..], request.parameters);
  return plain("");
});

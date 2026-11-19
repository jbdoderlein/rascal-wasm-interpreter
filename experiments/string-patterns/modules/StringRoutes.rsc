module StringRoutes

data Request = get(str path);
alias AppId = tuple[str id];

str route(Request req, AppId app) {
  if (get("/<app.id>/init") := req) return "begin";
  if (get("/<app.id>/msg") := req) return "message";
  return "miss";
}

str() retain(str id) {
  if (whole:"/<id>/init" := "/<id>/init") return str(){return whole;};
  return str(){return "miss";};
}

str() saved = str(){return "unset";};
void remember(){saved=retain("counter");return;}
str retainedValue()=saved();

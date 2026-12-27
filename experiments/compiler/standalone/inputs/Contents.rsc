module Contents
// The built-in constructors of `Content` have default values for their keywords.
import Content;
import IO;

Response page(Request r) = r is get ? plain("page <r.path> <r.parameters>") : jsonResponse(ok(), (), ("a": 1));

str text(value v, str(value) formatter) {
  try return formatter(v);
  catch problem: return "caught <problem>";
}

void main() {
  Content first = content("first", page);
  println(first.title);
  println(first.viewColumn);
  Content second = content("second", page, title = "other", viewColumn = 3);
  println("<second.title> <second.viewColumn>");
  Content fixed = content(plain("text"));
  println(fixed.title);
  Response answer = first.callback(get("/a"));
  println(answer.content);
  Response json = first.callback(post("/b", value(type[value] t) { return 1; }));
  println(json.val);
  println("<json.dateTimeFormat> <json.dateTimeAsInt> <json.explicitDataTypes>");
  println(text(1, json.formatter));
  println(text(1, jsonResponse(ok(), (), 1, formatter = str(value v) { return "<v>!"; }).formatter));
}

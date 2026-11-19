module TagsNode
import salix::Node;
data Hnd = fixtureHandler(int n);
public bool attrsCheck() = attrsOf([attr("class", "a"), null(), attr("id", "x"), attr("class", "b"), prop("p", "q")]) == ("class":"a b", "id":"x");
public bool singleClassCheck() = attrsOf([attr("class", "a"), attr("id", "x")]) == ("class":"a", "id":"x");
public bool noClassCheck() = attrsOf([attr("id", "x"), null()]) == ("id":"x");
public bool propsCheck() = propsOf([prop("value", "x"), attr("id", "a"), null()]) == ("value":"x");
public bool eventsCheck() = eventsOf([event("click", fixtureHandler(1), options=("once":"true")), attr("id", "a"), null()]) == ("click":fixtureHandler(1));
public bool htmlCheck() = toHtml(hnode(element(), tagName="div", attrs=("id":"x"), kids=[hnode(txt(), contents="hello")])) == "\<div id=\"x\"\>hello\</div\>";
public bool textCheck() = toHtml(hnode(txt(), contents="\<&raw\>")) == "\<&raw\>";
public bool bareCheck() {
  Node text = hnode(txt(), contents="hello", id="text-id");
  Node original = hnode(element(), tagName="div", attrs=("class":"a"), props=("p":"v"), events=("click":fixtureHandler(1)), extra=("x":1), id="outer", kind="native", contents="ignored", kids=[hnode(element(), tagName="span", props=("x":"y"), id="inner", kids=[text])]);
  return bareHtml(original) == hnode(element(), tagName="div", attrs=("class":"a"), kids=[hnode(element(), tagName="span", attrs=(), kids=[text])]);
}

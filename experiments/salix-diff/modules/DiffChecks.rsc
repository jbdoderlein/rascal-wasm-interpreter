module DiffChecks
import salix::Diff;
import salix::Node;
import salix::Core;
import salix::HTML;
import salix::Index;
import List;
import vis::Text;
import String;

Node textNode(str s)=hnode(txt(),contents=s);
Node elementNode(str tagName)=elementNode(tagName,[]);
Node elementNode(str tagName,list[Node] children)=hnode(element(),tagName=tagName,kids=children);

bool unchangedText()=diff(textNode("a"),textNode("a"),4)==patch(4);
bool changedText()=diff(textNode("a"),textNode("b"),4)==patch(4,edits=[edit(setText(),contents="b")]);
bool emptyReplacement()=diff(hnode(empty()),textNode("a"),0)==patch(0,edits=[edit(replace(),html=textNode("a"))]);
bool changedKind()=diff(textNode("a"),elementNode("div"),2)==patch(2,edits=[edit(replace(),html=elementNode("div"))]);
bool changedTag()=diff(elementNode("div"),elementNode("span"),1)==patch(1,edits=[edit(replace(),html=elementNode("span"))]);
bool changedAttributes() {
  Node old=hnode(element(),tagName="div",attrs=("id":"before","old":"yes"));
  Node fresh=hnode(element(),tagName="div",attrs=("id":"after","new":"yes"));
  Patch p=diff(old,fresh,0);
  return p.patches==[] && toSet(p.edits)=={edit(setAttr(),name="id",val="after"),edit(removeAttr(),name="old"),edit(setAttr(),name="new",val="yes")};
}
bool changedProperties()=diff(hnode(element(),tagName="input",props=("value":"a")),hnode(element(),tagName="input",props=("value":"b")),0)==patch(0,edits=[edit(setProp(),name="value",val="b")]);
bool removedProperty()=diff(hnode(element(),tagName="input",props=("value":"a")),hnode(element(),tagName="input"),0)==patch(0,edits=[edit(removeProp(),name="value")]);
bool addedEvent()=diff(elementNode("button"),hnode(element(),tagName="button",events=("click":handler("nothing",handle(1)))),0)==patch(0,edits=[edit(setEvent(),name="click",handler=handler("nothing",handle(1)))]);
bool changedEvent()=diffEventMap(("click":handler("nothing",handle(1))),("click":handler("nothing",handle(2))))==[edit(setEvent(),name="click",handler=handler("nothing",handle(2)))];
bool unchangedEvent()=diffEventMap(("click":handler("nothing",handle(1))),("click":handler("nothing",handle(1))))==[];
bool removedEvent()=diffEventMap(("click":handler("nothing",handle(1))),())==[edit(removeEvent(),name="click")];
bool changedExtra()=diffExtra(("count":1),("count":2))==[edit(setExtra(),name="count",extra=2)];
bool extraEntries()=toSet(diffExtra(("old":1),("new":[2])))=={edit(removeExtra(),name="old"),edit(setExtra(),name="new",extra=[2])};
bool appendedChildren()=diff(elementNode("div",[textNode("a")]),elementNode("div",[textNode("a"),textNode("b")]),0)==patch(0,edits=[edit(appendNode(),html=textNode("b"))]);
bool removedChildren()=diff(elementNode("div",[textNode("a"),textNode("b"),textNode("c")]),elementNode("div",[textNode("a")]),0)==patch(0,edits=[edit(removeNode()),edit(removeNode())]);
bool nestedText()=diff(elementNode("div",[textNode("a")]),elementNode("div",[textNode("b")]),0)==patch(0,edits=[],patches=[patch(0,edits=[edit(setText(),contents="b")])]);
bool newAlien() {
  Node alien=hnode(element(),tagName="div",attrs=("class":"salix-alien","id":"one"));
  return diffKids([elementNode("div")],[alien],patch(0))==patch(0,edits=[],patches=[patch(0,edits=[edit(replace(),html=alien)])]);
}
bool replacedAlien() {
  Node old=hnode(element(),tagName="div",attrs=("class":"salix-alien","id":"one"));
  Node fresh=old[attrs=("class":"salix-alien","id":"two")];
  return diffKids([old],[fresh],patch(0))==patch(0,edits=[],patches=[patch(0,edits=[edit(replace(),html=fresh)])]);
}
bool documentBodyOnly() {
  Node old=elementNode("html",[elementNode("head",[textNode("old title")]),elementNode("body",[textNode("old")])]);
  Node fresh=elementNode("html",[elementNode("head",[textNode("new title")]),elementNode("body",[textNode("new")])]);
  return diff(old,fresh)==patch(-1,edits=[],patches=[patch(0,edits=[edit(setText(),contents="new")])]);
}

alias Model=tuple[int count];
data Msg=inc()|dec();
Model update(Msg msg,Model model) {
  switch(msg){case inc():model.count+=1;case dec():model.count-=1;}
  return model;
}
void view(Model model) {
  div((){h2("Counter");button(onClick(inc()),"+");span("<model.count>");button(onClick(dec()),"-");});
}
Node draw(Model model)=render(model,withIndex("Counter","diff-counter",view));
bool counterPatch() {
  switchTo("diff-counter");
  Model model=<0>;
  Node first=draw(model);
  Node counter=first.kids[1].kids[0];
  Hnd plus=counter.kids[1].events["click"];
  Hnd minus=counter.kids[3].events["click"];
  for(_<-[0..10]) model=update(parseMsg("nothing",plus.handle,()),model);
  for(_<-[0..3]) model=update(parseMsg("nothing",minus.handle,()),model);
  Node last=draw(model);
  Patch changes=diff(first,last);
  switchFrom("diff-counter");
  return first.kids[1].kids[0].kids[2].kids[0].contents=="0"
    && last.kids[1].kids[0].kids[2].kids[0].contents=="7"
    && model.count==7
    && changes==patch(-1,edits=[],patches=[patch(0,edits=[],patches=[patch(2,edits=[],patches=[patch(0,edits=[edit(setText(),contents="7")])])])]);
}

bool prettySimple()=prettyNode("sample"(1,"x"))==" sample\n ├─ 1\n └─ x\n";
bool prettyTuple() {
  str rendered=prettyNode("sample"(<1,2>));
  return contains(rendered,"sample") && contains(rendered,"1") && contains(rendered,"2") && contains(rendered,"…");
}

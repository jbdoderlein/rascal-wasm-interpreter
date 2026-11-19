module CoreCounter
import salix::Core;
import salix::HTML;
import salix::Node;
import lang::json::IO;

alias Model=tuple[int count];
data Msg=inc()|dec()|changed(real amount);

Model init()=<0>;
Model update(Msg msg,Model model) {
  switch(msg) {
    case inc(): model.count+=1;
    case dec(): model.count-=1;
  }
  return model;
}
void view(Model model) {
  div(() {
    h2("Counter");
    button(onClick(inc()),"+");
    span("<model.count>");
    button(onClick(dec()),"-");
  });
}
Node draw(Model model)=render(model,view);
bool exercise() {
  switchTo("counter");
  Model model=init();
  Node first=draw(model);
  Hnd plus=first.kids[1].events["click"];
  Hnd minus=first.kids[3].events["click"];
  for(_<-[0..10]) model=update(parseMsg("nothing",plus.handle,()),model);
  for(_<-[0..3]) model=update(parseMsg("nothing",minus.handle,()),model);
  Node last=draw(model);
  switchFrom("counter");
  return first.kids[2].kids[0].contents=="0"
      && last.kids[2].kids[0].contents=="7" && model.count==7;
}

bool realEvent() {
  switchTo("real-event");
  Hnd handler=targetReal(changed);
  Msg result=parseMsg("real",handler.handle,("value":parseJSON(#value,"1.25")));
  switchFrom("real-event");
  return result==changed(1.25);
}

module spacetime::demo::itlogo::App

import spacetime::VM;
import spacetime::core::Contract;
import spacetime::App;
import spacetime::demo::Demo;

import salix::HTML;
import salix::Core;
import salix::App;
import salix::SVG;

import spacetime::demo::itlogo::Logo;
import ParseTree;
import String;
import util::Math;
import List;

alias Pos = tuple[int x, int y];
alias Line = tuple[Pos from, Pos to];

data Model = model(Pos pos, int angle, list[Line] canvas);

data Msg = do() | revdo();

real degToRad(int x)= x*PI()/180;

Model init(start[Logo] _) = model(<10,10>,0,[]);

Model evalForward(start[Logo] code, Model m){
  for(s <- code.top.stats){
    m = eval(s, m);
  }
  return m;
}

Model evalBackward(start[Logo] code, Model m){
  for(s <- reverse([x | x <- code.top.stats])){
    m = eval(s, m);
  }
  return m;
}

Model eval((Stmt)`forward <Expr x>`, Model m){
  Pos oldPosition = m.pos;
  int distance = toInt("<x>");
  int newX = toInt(oldPosition.x + distance * cos(degToRad(m.angle)));
  int newY = toInt(oldPosition.y + distance * sin(degToRad(m.angle)));
  Pos newPosition = <newX, newY>;
  return model(newPosition, m.angle, m.canvas+[<oldPosition,newPosition>]);
}

Model eval((Stmt)`turn <Expr x>`, Model m){
  return model(m.pos, (m.angle + toInt("<x>"))%360, m.canvas);
}

Model eval((Stmt)`repeat <Expr x> { <Stmt* body> }` , Model m){
  for(i <- [0 .. toInt("<x>")]){
    for(s <- body){
      m = eval(s, m);
    }
  }
  return m;
}



Model update(Msg msg, start[Logo] code, Model m) {
  switch (msg) {
    case do(): m = evalForward(code, m);
    case revdo(): m = evalBackward(code, m);
  }
  return m;
}

void myView(start[Logo] _, Model m) {
    toolbar(() {
        span(class("logo-readout"),
             "pos (<m.pos.x>, <m.pos.y>) \u00B7 angle <m.angle>\u00B0 \u00B7 <size(m.canvas)> segment(s)");
    });
    canvas(() {
        lines(m.canvas, "#023963", "1.4");
        turtle(m, "2.4", 9, "#e2574c", "1.2");
    });
}

void toolbar(void() extra) {
    div(class("logo-toolbar"), () {
        button(onClick(do()), "\u25B6 Do");
        button(onClick(revdo()), "\u25C0 Reverse Do");
        extra();
    });
}

@synopsis{The drawing area: the 100x100 square the turtle starts in, with a margin.}
void canvas(void() draw) {
    div(class("logo-canvas"), () {
        svg(viewBox("-10 -10 120 120"), width("100%"), () {
            rect(x("-10"), attribute("y", "-10"), width("120"), height("120"), fill("#fbfcfe"));
            rect(x("0"), attribute("y", "0"), width("100"), height("100"),
                 fill("none"), stroke("#e3e8ef"), strokeWidth("0.5"));
            draw();
        });
    });
}

void lines(list[Line] ls, str color, str w) {
    for (Line l <- ls) {
        line(x1("<l.from.x>"), y1("<l.from.y>"), x2("<l.to.x>"), y2("<l.to.y>"),
             stroke(color), strokeWidth(w), strokeLinecap("round"));
    }
}

@synopsis{The turtle: a dot, and a stroke of length `len` in the direction it faces.}
void turtle(Model m, str radius, int len, str color, str w) {
    circle(cx("<m.pos.x>"), cy("<m.pos.y>"), r(radius), fill(color));
    line(x1("<m.pos.x>"), y1("<m.pos.y>"),
         x2("<toInt(m.pos.x + len * cos(degToRad(m.angle)))>"),
         y2("<toInt(m.pos.y + len * sin(degToRad(m.angle)))>"),
         stroke(color), strokeWidth(w), strokeLinecap("round"));
}

start[Logo] example() = parse(#start[Logo], demos + "itlogo/square.logo");

public DSLContract[Model,start[Logo]] plainContract = dslcontract(
  #start[Logo],
  #Model,
  init,
  update, 
  myView
);

App[Model] ITLogoWebApp() = webApp(plainApp("ITLogo", example(), plainContract), staticRoot);

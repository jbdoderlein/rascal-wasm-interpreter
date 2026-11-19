module spacetime::demo::logo::App

import spacetime::VM;
import spacetime::core::Contract;
import spacetime::App;
import spacetime::demo::Demo;

import salix::HTML;
import salix::Core;
import salix::App;
import salix::SVG;

extend spacetime::lib::holes::Hole;

import spacetime::demo::logo::Logo;
import ParseTree;
import String;
import util::Math;
import List;
import Map;

alias Pos = tuple[int x, int y];
alias Line = tuple[Pos from, Pos to];

data Model = model(Pos pos, int angle, list[Line] canvas, map[str,Hole] sliders);

data Msg = move(str name, int val);

// Hole type of a slider: an int between lo and hi
data VType = vrange(int lo, int hi);
type[value] reify(vrange(_, _)) = #int;
bool valid(vrange(int lo, int hi), int v) = lo <= v && v <= hi;
value defaultValue(vrange(int lo, _)) = lo;

real degToRad(int x)= x*PI()/180;


map[str, VType] schema(start[Logo] l)
  = ("<n>" : vrange(toInt("<from>"), toInt("<to>")) | /(Expr)`<Name n> ( <Int from> , <Int to> )` := l);

// Turtle at its starting point, with the given slider values
Model fresh(map[str,Hole] sliders) = model(<20,20>, 0, [], sliders);

Model init(start[Logo] l){
  map[str, VType] s = schema(l);
  return fresh((x : newHole(s[x]) | x <- s));
}

Model eval(start[Logo] code, Model m){
  for(s <- code.top.stats){
    m = eval(s, m);
  }
  return m;
}

Model eval((Stmt)`forward <Expr x>`, Model m){
  int distance = evalExpr(x,m);
  int newX = toInt(m.pos.x + distance * cos(degToRad(m.angle)));
  int newY = toInt(m.pos.y + distance * sin(degToRad(m.angle)));
  m.canvas += [<m.pos, <newX,newY>>];
  m.pos = <newX,newY>;
  return m;
}

Model eval((Stmt)`turn <Expr x>`, Model m){
  m.angle = (m.angle + evalExpr(x,m))%360;
  return m;
}

Model eval((Stmt)`repeat <Expr x> { <Stmt* body> }` , Model m){
  for(i <- [0 .. evalExpr(x,m)]){
    for(s <- body){
      m = eval(s, m);
    }
  }
  return m;
}

int evalExpr((Expr)`<Int i>`, Model _) = toInt("<i>");
int evalExpr((Expr)`<Name n> ( <Int _> , <Int _> )`, Model m) = get(#int, m.sliders["<n>"]);


Model update(move(str x, int v), start[Logo] code, Model m) {
  if (x in m.sliders && valid(m.sliders[x].typ, v)) {
    m.sliders[x] = put(m.sliders[x], v);
    m = eval(code, fresh(m.sliders));
  }
  return m;
}

// The range input sends a string
Msg slide(str x, str s) = move(x, toInt(s));

// Range input showing a vrange hole; read-only ones send no message
void slider(str x, Hole h, bool ro = false) {
  if (hole(vrange(int lo, int hi), int v) := h) {
    input(\type("range"), min("<lo>"), max("<hi>"), \value("<v>"),
          ro ? disabled(true) : onChange(partial(slide, x)));
  }
}

void myView(start[Logo] l, Model m) {
  div(class("logo-app"), () {
    div(class("logo-toolbar"), () {
      for(x <- m.sliders){
        div(class("logo-var"), () {
          p("<x>:");
          slider(x, m.sliders[x]);
        });
      }
    });
    canvas(() {
        lines(m.canvas, "#023963", "1.4");
        turtle(m, "2.4", 9, "#e2574c", "1.2");
    });
  });
}

void canvas(void() draw) {
    div(class("logo-canvas"), () {
        svg(viewBox("-10 -10 120 120"), width("100%"), () {
            rect(x("-10"), attribute("y", "-10"), width("120"), height("120"), fill("#fbfcfe"));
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

void turtle(Model m, str radius, int len, str color, str w) {
    circle(cx("<m.pos.x>"), cy("<m.pos.y>"), r(radius), fill(color));
    line(x1("<m.pos.x>"), y1("<m.pos.y>"),
         x2("<toInt(m.pos.x + len * cos(degToRad(m.angle)))>"),
         y2("<toInt(m.pos.y + len * sin(degToRad(m.angle)))>"),
         stroke(color), strokeWidth(w), strokeLinecap("round"));
}

start[Logo] example() = parse(#start[Logo], demos + "logo/c0.logo");

public DSLContract[Model,start[Logo]] plainContract = dslcontract(
  #start[Logo],
  #Model,
  init,
  update,
  myView
);

str logoCss = "/spacetime/demo/logo/logo.css";

App[Model] LogoWebApp() = webApp(plainApp("Logo", example(), plainContract, css = [logoCss]), staticRoot);

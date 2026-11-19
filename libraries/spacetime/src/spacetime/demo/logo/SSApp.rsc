module spacetime::demo::logo::SSApp

import spacetime::VM;
import spacetime::core::Contract;
import spacetime::App;
import spacetime::demo::Demo;

import salix::HTML;
import salix::Core;
import salix::App;
import salix::SVG;

import spacetime::demo::logo::Logo;
import ParseTree;
import String;
import util::Math;
import List;
import Map;

alias Pos = tuple[int x, int y];
alias Line = tuple[Pos from, Pos to];

data Model = model(Pos pos, int angle, list[Line] canvas, map[str,int] vars, Continuation k);

data Msg = updateVar(str name, str val) | doStep();

real degToRad(int x)= x*PI()/180;

data Continuation = None() | evalStmts(list[Stmt] ls, Continuation k);

map[str,tuple[int,int]] getVars(start[Logo] l)
  = ("<n>" : <toInt("<from>"), toInt("<to>")> | /(Expr)`<Name n> ( <Int from> , <Int to> )` := l);

Model init(start[Logo] l){
  map[str,tuple[int,int]] vars = getVars(l); 
  return model(<20,20>,0,[],(n : vars[n][0] | n <- vars), None());
}

Continuation program(start[Logo] code) = norm(evalStmts([ s | s <- code.top.stats ], None()));

Continuation norm(evalStmts([], Continuation k)) = norm(k);
default Continuation norm(Continuation k) = k;

Model step(Model m) {
  if (evalStmts([Stmt s, *rest], Continuation k) := m.k) {
    m.k = evalStmts(rest, k);
    m = exec(s, m);
    m.k = norm(m.k);
  }
  return m;
}

Model exec((Stmt)`forward <Expr x>`, Model m) {
  int distance = evalExpr(x, m);
  int newX = toInt(m.pos.x + distance * cos(degToRad(m.angle)));
  int newY = toInt(m.pos.y + distance * sin(degToRad(m.angle)));
  m.canvas += [<m.pos, <newX, newY>>];
  m.pos = <newX, newY>;
  return m;
}

Model exec((Stmt)`turn <Expr x>`, Model m) {
  m.angle = (m.angle + evalExpr(x, m)) % 360;
  return m;
}

Model exec((Stmt)`repeat <Expr x> { <Stmt* body> }`, Model m) {
  list[Stmt] block = [ s | s <- body ];
  for (_ <- [0 .. evalExpr(x, m)]) {
    m.k = evalStmts(block, m.k);
  }
  return m;
}

Model eval(start[Logo] code, Model m) {
  m = model(<20,20>, 0, [], m.vars, program(code));
  while (m.k != None()) {
    m = step(m);
  }
  return m;
}

int evalExpr((Expr)`<Int i>`, Model _) = toInt("<i>");
int evalExpr((Expr)`<Name n> ( <Int _> , <Int _> )`, Model m) = m.vars["<n>"];

@synopsis{While the run is not over, ask for the next step.}
Model next(Model m) {
  if (m.k != None()) {
    do(send(doStep()));
  }
  return m;
}

Model update(doStep(), start[Logo] _, Model m) = next(step(m));

Model update(updateVar(str name, str val), start[Logo] code, Model m) {
  if (name notin m.vars || m.k != None()) {
    return m;
  }
  m.vars[name] = toInt(val);
  m = model(<20,20>, 0, [], m.vars, program(code));
  return next(m);
}

void myView(start[Logo] l, Model m) {
  div(class("logo-app"), () {
    div(class("logo-toolbar"), () {
      map[str,tuple[int,int]] vars = getVars(l);
      for(v <- vars){
        div(class("logo-var"), () {
          p("<v>:");
          Msg(str) varUpdate = partial(updateVar, v);
          input(\type("range"), min("<vars[v][0]>"), max("<vars[v][1]>"), \value("<m.vars[v]>"), onChange(varUpdate));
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

start[Logo] example() = parse(#start[Logo], demos + "logo/c1.logo");

public DSLContract[Model,start[Logo]] plainContract = dslcontract(
  #start[Logo],
  #Model,
  init,
  update, 
  myView
);

str logoCss = "/spacetime/demo/logo/logo.css";

App[Model] LogoWebApp() = webApp(plainApp("Logo", example(), plainContract, css = [logoCss]), staticRoot);







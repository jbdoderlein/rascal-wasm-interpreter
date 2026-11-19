module spacetime::demo::clock::App

import spacetime::VM;
import spacetime::core::Contract;
import spacetime::App;
import spacetime::demo::Demo;

import salix::HTML;
import salix::Core;
import salix::App;
import salix::SVG;

import spacetime::demo::clock::Clock;
import ParseTree;
import String;
import util::Math;

data Model = model(int time, bool running);

data Msg = tick(int time) | toggle();

Model init(start[Clock] _) = model(1, true);

list[Sub] subs(Model _) = [timeEvery(tick, 1000)];

int eval(start[Clock] c) = toInt("<c.top.incr>");

Model update(Msg msg, start[Clock] code, Model m) {
  switch (msg) {
    case tick(int _): m.time = m.running?m.time+eval(code):m.time;
    case toggle(): m.running = !m.running;
  }
  return m;
}

void myView(start[Clock] _, Model m) {
    h2("Clock using SVG");
    clock(m);
}

void clock(Model m) {
  real angle = 2 * PI() * (toReal(m.time) / 60.0);
  int handX = round(50 + 40 * cos(angle));
  int handY = round(50 + 40 * sin(angle));
  svg(viewBox("0 0 100 100"), width("300px"), () {
    circle(cx("50"), cy("50"), r("45"), fill("#0B79CE"));
    line(x1("50"), y1("50"), x2("<handX>"), y2("<handY>"), stroke("#023963"));
  }); 
  button(onClick(toggle()), "On/Off");
}

start[Clock] example() = parse(#start[Clock], demos + "clock/example.clock");


public DSLContract[Model,start[Clock]] plainContract = dslcontract(
  #start[Clock],
  #Model,
  init,
  update, 
  myView
);

App[Model] ClockWebApp() = webApp(plainApp("Clock", example(), plainContract, subs = subs), staticRoot);

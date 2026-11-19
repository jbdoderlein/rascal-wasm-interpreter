module spacetime::eval::PerfLogo

import spacetime::eval::Perf;
import spacetime::eval::Variants;
import spacetime::demo::logo::Env;
import spacetime::demo::logo::Logo;

import List;
import Map;
import Set;
import ParseTree;
import String;

@synopsis{A random slider, moved to a random value of its range.}
Msg logoInput(map[str, VType] sliders, list[str] names, int r) {
  str v = names[r % size(names)];
  int lo = sliders[v].lo;
  int hi = sliders[v].hi;
  return move(v, lo + (r / 7) % (hi - lo + 1));
}

@synopsis{The edit: the range of the first slider (by name) is halved.}
str logoEdit(str v, start[Logo] code) {
  start[Logo] edited = visit (code) {
    case (Expr)`<Name n> ( <Int f> , <Int t> )` => (Expr)`<Name n> ( <Int f> , <Int h> )`
      when "<n>" == v, Int h := [Int]"<(toInt("<f>") + toInt("<t>")) / 2>"
  };
  if (edited == code) throw "logoEdit: no range changed";
  return "<edited>";
}

Bench[Model, start[Logo]] logoBench(str program) {
  start[Logo] code = parse(#start[Logo], programDir + "logo/<program>.logo");
  map[str, VType] sliders = schema(code);
  list[str] names = sort(toList(domain(sliders)));
  return bench("Logo", plainContract, spaceTimeContract, code,
    Msg(start[Logo] _, Model _, int r) { return logoInput(sliders, names, r); },
    str(start[Logo] c, Model _) { return logoEdit(names[0], c); },
    program = program, dir = "logo", ext = "logo", mutable = {"Stmt", "Expr"});
}

int main(str commit = "unknown", int warmup = 2, int runs = 5, int n = 2000,
         str sizes = "10,100,1000", str parts = "loop", str programs = "small,medium,large",
         int variants = 10) {
  for (str p <- programList(programs)) {
    runParts(logoBench(p), parseConfig(commit, warmup, runs, n, sizes, parts, variants = variants));
  }
  return 0;
}

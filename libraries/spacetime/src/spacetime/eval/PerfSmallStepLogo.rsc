module spacetime::eval::PerfSmallStepLogo

import spacetime::eval::Perf;
import spacetime::eval::Variants;
import spacetime::demo::logo::SSEnv;
import spacetime::demo::logo::Logo;

import List;
import Map;
import Set;
import ParseTree;
import String;

@synopsis{A random slider, set to a random value of its range.}
Msg ssLogoInput(map[str, tuple[int, int]] sliders, list[str] names, int r) {
  str v = names[r % size(names)];
  int lo = sliders[v][0];
  int hi = sliders[v][1];
  return updateVar(v, "<lo + (r / 7) % (hi - lo + 1)>");
}

@synopsis{The edit: the range of the first slider (by name) is halved.}
str ssLogoEdit(str v, start[Logo] code) {
  start[Logo] edited = visit (code) {
    case (Expr)`<Name n> ( <Int f> , <Int t> )` => (Expr)`<Name n> ( <Int f> , <Int h> )`
      when "<n>" == v, Int h := [Int]"<(toInt("<f>") + toInt("<t>")) / 2>"
  };
  if (edited == code) throw "ssLogoEdit: no range changed";
  return "<edited>";
}

Bench[Model, start[Logo]] smallStepLogoBench(str program) {
  start[Logo] code = parse(#start[Logo], programDir + "logo/<program>.logo");
  map[str, tuple[int, int]] sliders = getVars(code);
  list[str] names = sort(toList(domain(sliders)));
  return bench("small-step Logo", plainContract, spaceTimeContract, code,
    Msg(start[Logo] _, Model _, int r) { return ssLogoInput(sliders, names, r); },
    str(start[Logo] c, Model _) { return ssLogoEdit(names[0], c); },
    // the variants are Logo's (no mutable sorts here: run-variants.sh makes them for Logo)
    program = program, dir = "logo", ext = "logo");
}

int main(str commit = "unknown", int warmup = 2, int runs = 5, int n = 200,
         str sizes = "10,30,100", str parts = "loop", str programs = "small,medium,large",
         int variants = 10) {
  for (str p <- programList(programs)) {
    runParts(smallStepLogoBench(p), parseConfig(commit, warmup, runs, n, sizes, parts, variants = variants));
  }
  return 0;
}

module spacetime::eval::PerfKata

import spacetime::eval::Perf;
import spacetime::eval::Variants;
import spacetime::demo::kata::Env;
import spacetime::demo::kata::Kata;

import List;
import Map;
import Set;
import ParseTree;
import String;

Msg kataInput(MyLang _, Model m, int r) {
  list[loc] objs = sort(toList(domain(m.heap)));
  if (size(objs) < 5 || (size(objs) < 10 && r % 4 == 0)) {
    list[str] classes = sort(toList(domain(m.schema)));
    return newObject(|bench:///| + "o<size(objs)>_<r>", classes[(r / 7) % size(classes)]);
  }
  loc ref = objs[r % size(objs)];
  Obj ob = m.heap[ref];
  list[str] fs = sort([ f | str f <- ob.fields, <ob.class, f> notin m.computed,
                            ob.fields[f].typ in {vint(), vbool(), vstr()} ]);
  str f = fs[(r / 7) % size(fs)];
  Hole h = ob.fields[f];
  value v = h.typ == vint() ? (r / 11) % 100 : h.typ == vbool() ? (r / 11) % 2 == 0 : "s<(r / 11) % 10>";
  return editField(ref, f, put(h, v));
}

str kataEdit(MyLang k, Model _) {
  str src = "<k>";
  str edited = replaceFirst(src, "id: int", "id: str");
  if (edited == src) throw "kataEdit: no field id: int";
  return edited;
}
Bench[Model, MyLang] kataBench(str program)
  = bench("Kata", plainContract, spaceTimeContract,
          parse(#MyLang, programDir + "kata/<program>.kata"), kataInput, kataEdit, program = program,
          dir = "kata", ext = "kata", mutable = {"Class", "Field", "Type", "Expr", "Stmt"});

int main(str commit = "unknown", int warmup = 2, int runs = 5, int n = 2000,
         str sizes = "10,100,1000", str parts = "loop", str programs = "small,medium,large",
         int variants = 10) {
  for (str p <- programList(programs)) {
    runParts(kataBench(p), parseConfig(commit, warmup, runs, n, sizes, parts, variants = variants));
  }
  return 0;
}

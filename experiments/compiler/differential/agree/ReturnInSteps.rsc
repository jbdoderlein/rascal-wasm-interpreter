// The steps of `<==>` read a local variable that the block then returns.
// > number(2);
// > number(0);
// > text("a");
// > items([1, 2]);
// > truth(true);
// > later(3);
module ReturnInSteps

int number(int n) {
  if ((int x <- [n, 2]) <==> (n > 1)) return n;
  return -1;
}

str text(str s) {
  if ((str x <- [s, "b"]) <==> (s == "a")) return s;
  return "none";
}

list[int] items(list[int] xs) {
  if ((int x <- xs) <==> (xs != [])) return xs;
  return [];
}

bool truth(bool b) {
  if ((bool x <- [b, true]) <==> b) return b;
  return false;
}

int later(int n) {
  int count = 0;
  for ((int x <- [n, 2]) <==> (n > 1)) count += 1;
  return count > 5 ? n : count;
}

// A nested function shares these typed variables, so each use reads the runtime scope.
// > choose(true, 3, 4);
// > choose(false, 3, 4);
// > nested(2);
// > text("a", "b");
// > both(true, false);
module SharedTyped

int choose(bool first, int a, int b) {
  void change() { a = a + 1; b = b + 1; }
  change();
  int c = first ? a : b;
  return (first ? a : b) + (c > a ? c : a);
}

int nested(int n) {
  int step() { n = n * 2; return n; }
  step();
  return n > 3 ? n : (n < 0 ? 0 : n);
}

str text(str a, str b) {
  void swap() { str c = a; a = b; b = c; }
  swap();
  return (a > b ? a : b) + "<a><a == b ? a : b>";
}

bool both(bool a, bool b) {
  void flip() { a = !a; b = !b; }
  flip();
  return a ? b : (b ? !a : a);
}

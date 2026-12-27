module Targets
// The expressions in an assignment target and in a string pattern can change variables.
import IO;

value sets() { l = [[1, 2]]; l[0][(x := 0) ? x : 1] = 5; return <l, x>; }
value compares(int x) { l = [[1, 2]]; l[0][(x := 1) ? 0 : 1] = 5; return <l, x>; }
value changes() { int i = 0; l = [[1, 2]]; l[0][{ i += 1; i; }] = 5; return <l, i>; }
value changesAny() { i = 0; l = [[1, 2]]; l[{ i = i + 1; 0; }][{ i = i + 1; i - 1; }] = i; return <l, i>; }
value declares() { l = [[1, 2]]; l[0][{ int i = 0; i += 1; i; }] = 5; int i = 7; return <l, i>; }
value adds() { l = [[1, 2]]; l[0][{ t = 1; t; }] = 5; t = "new"; return <l, t>; }
value comprehension(int y) { l = [[1, 2]]; l[0][[y2 | y2 <- [1, 0], y2 != y][0]] = 5; return <l, y>; }
value captured() {
  int i = 0; l = [[1, 2]];
  f = int() { i += 1; return i; };
  l[0][f()] = 5; l[0][{ i -= 1; i; }] += 2;
  return <l, i, f()>;
}
value repeated() {
  l = [[0, 0, 0]]; int n = 0;
  for (_ <- [1 .. 4]) l[0][{ n += 1; n - 1; }] = n * 10;
  return <l, n>;
}
value pattern(str s) { int n = 0; if ("<{ n += 1; n; }>b" := s) return <"yes", n>; return <"no", n>; }
int size = 1;
value global() { l = [[1, 2]]; l[0][{ size -= 1; size; }] = 5; return <l, size>; }

void main() {
  println(sets());
  println(compares(1));
  println(compares(2));
  println(changes());
  println(changesAny());
  println(declares());
  println(adds());
  println(comprehension(1));
  println(captured());
  println(repeated());
  println(pattern("1b"));
  println(pattern("2b"));
  println(global());
}

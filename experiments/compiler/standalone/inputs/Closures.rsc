module Closures
// Closures and nested functions, also in initial values and in defaults.
import IO;
import List;

data Rule = rule(str name, int(int) apply = int(int n) { return n + 1; });

int base = 10;
int(int) shift = int(int n) { return n + base; };
list[int(int)] steps = [int(int n) { return n * factor; } | factor <- [2, 3]];

int use(int n, int(int) f = int(int m) { return m * n; }) = f(5);

int(int) compose(int(int) f, int(int) g) {
  int both(int n) = g(f(n));
  return both;
}

str describe(value v) {
  str kind(int _) = "int";
  str kind(str s: /^a/) = "a string: <s>";
  default str kind(value _) = "other";
  return kind(v);
}

int count(int n) {
  int calls = 0;
  @memo int fib(int k) { calls += 1; return k < 2 ? k : fib(k - 1) + fib(k - 2); }
  fib(n);
  return calls;
}

int main() {
  println(shift(1));
  base = 20;
  println(shift(1));
  println([f(7) | f <- steps]);
  println(use(3));
  println(use(3, f = shift));
  println(rule("a").apply(1));
  println(rule("b", apply = compose(shift, steps[1])).apply(1));
  println([describe(v) | v <- [1, "abc", "xyz", 2.5]]);
  println(count(15));
  int total = 0;
  void add(int n, int times = 1) { total += n * times; }
  for (int i <- [1..4]) add(i, times = i);
  println(total);
  println(sort([3, 1, 2], bool(int a, int b) { return a > b; }));
  println(visit ([1, [2]]) { case int n => shift(n) });
  return total;
}

module Types

import List;
import Set;

data Shape(str label = "none") = circle(int radius) | square(int side, bool filled = false);
data Tree[&T] = leaf(&T item) | fork(Tree[&T] left, Tree[&T] right, list[&T] cache = [item | leaf(&T item) <- [left, right]]);
data Wrong(int size = "text", Shape shape = circle("a")) = wrong(int n = [], list[&U] items = [1]);
alias Points = lrel[int x, int y];
alias Unknown = Missing[int];

int declared = "text";
str missing = undefinedName;
Points points = [<1, 2>, <3, "a">];
int duplicate = 1;
str duplicate = "a";

int area(circle(int r)) = r * r;
int area(square(int s)) = "s * s";
int area(triangle(int s)) = s;
bool compare(Shape a, int b) = a == b;
int noReturn(int n) { if (n > 0) return n; }
&A first(list[&A] xs, &B other) = other;
int calls() = area(1) + area(circle(2), 3) + size([1], [2]) + max({1, 2});
void fields(Shape s) { println(s.radius); println(s.unknown); s.side = "a"; }
int patterns(value v) {
  switch (v) {
    case int n: return n;
    case circle(str r): return r;
    case /<word:[a-z]+>/: return word;
    case [*int a, *str b]: return size(a) + b;
  }
  visit (v) { case int n => "n" case str s: insert 1; }
  for (<a, b> <- points, a := b, str c <- [1, 2]) append a;
  break;
  return (0 | it + "x" | x <- [1, 2]);
}
int unused(int n, str unusedParameter) { int local = 3; other = n; return n; }
str text(int n) = "value <n + "a"> <if (n) {>yes<}> <for (x <- n) {><x><}>";
@deprecated{Use the other one}
int old() = 1;
int usesOld() = old();

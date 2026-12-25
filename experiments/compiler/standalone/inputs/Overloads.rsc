module Overloads

extend Base;
import IO;
import Set;
import analysis::graphs::Graph;
import util::Maybe;

int area(square(int s)) = s * s;
// A function with the name of a constructor can replace the value.
Shape circle(0) = square(0);
int apply(int(int) f, int x) = f(x);
int hidden(int x) = x;
int fallback(int x) = hidden(x);

int main() {
  println([area(circle(2)), area(square(3)), area(circle(0))]);
  println([apply(f, 21) | f <- [twice, int(int x) { return scaled(x); }]]);
  println(#Shape);
  println(order({<1, 2>, <2, 3>, <1, 3>}));
  println("template: <for (i <- [1 .. 3]) {><fallback(i)> <}>");
  println(just(started));
  return -3;
}

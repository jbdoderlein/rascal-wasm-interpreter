module Correct

import IO;
import List;
import Map;
import String;
import util::Maybe;

data Shape(str label = "none", int area = 0) = circle(int radius) | square(int side, bool filled = false);
data Tree[&T] = leaf(&T item) | fork(Tree[&T] left, Tree[&T] right, int depth = 1);
data Pair[&A, &B] = pair(&A first, &B second, list[&A] others = [first], map[&A, &B] table = (first : second));

list[&T] items(leaf(&T x)) = [x];
list[&T] items(fork(Tree[&T] l, Tree[&T] r)) = items(l) + items(r);
Maybe[int] find(list[int] xs, bool(int) accept) {
  for (x <- xs, accept(x)) return just(x);
  return nothing();
}
int count(str text, str word = "a", bool strict = !contains(word, " ")) = strict ? size(findAll(text, word)) : 0;
tuple[int low, int high] range(list[int] xs) {
  int low = 0;
  high = 0;
  for (int x <- xs) {
    if (x < low) low = x;
    else if (x > high) high = x;
  }
  return <low, high>;
}
@memo
int fibonacci(int n) = n < 2 ? n : fibonacci(n - 1) + fibonacci(n - 2);
default int choose(int n) = n;
int choose(0) { fail; }
test bool even(int n) = (n % 2 == 0) || (n % 2 != 0);
str show(Shape s) = "<s.label>: <if (circle(r) := s) {>r=<r><} else {>other<}>
                    'next <s has radius ? s.radius : -1>";
int closures() {
  total = 0;
  void add(int n) { total += n; }
  add(3);
  f = int(int n) { return n + total; };
  return f(1) + (0 | it + f(x) | x <- [1 .. 5]);
}
map[str, rel[int, int]] graph = ("a" : {<1, 2>, <2, 3>}+);
real mixed = 1 + 2.5 * 3r2;
loc place = |file:///tmp/a.txt|(0, 1, <1, 0>, <1, 1>);
bool matches(str s) = /^<head:\w+>\s*<rest:.*>$/ := s && head != rest;

module Locals
// Each function uses names for variables that the module Extension also declares.
import IO;
import List;

value assigned(int x) {
  total = x + 1;
  return total;
}
value repeated(list[int] xs) {
  for (x <- xs) {
    step = x * 2;
    println(step);
  }
  sum = size(xs);
  return sum;
}
value matched(list[int] xs) = [first | [*_, first, *_, first, *_] := xs];
bool pattern(value v) {
  if (<weight, weight> := v) return weight == 1;
  return false;
}
value captured() {
  text = "a";
  void add(str s) { text += s; }
  add("b");
  f = value() { text += "c"; label = text; return label; };
  return <f(), text>;
}
int declared() {
  int total = 3;
  str text = "<total>";
  return total + 1;
}
value visited(value v) {
  leaves = 0;
  visit (v) { case int n: leaves = n; }
  return leaves;
}
value pairs() {
  <left, right> = <1, 2>;
  <right, left> = <left, right>;
  return <left, right>;
}
value handled() {
  try { limit = 1; throw "x"; } catch str caught: { limit += 2; println(caught); }
  return limit;
}
int only(int x) {
  println("before");
  single = x;
  return single;
}

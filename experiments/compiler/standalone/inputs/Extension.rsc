module Extension
extend Locals;
import IO;

data Item = weight(int n) | step(int n) | step(int n, int m) | leaves() | leaves(int n) | label(str s);
int total(int x) = x;
int total(int x, int y) = x + y;
int first(int x) = x;
str text = "outer";
int sum(int x) = x;
int sum(int x, int y) = x + y;
int left = 7;
int limit = 9;
str label(int n, int m) = "";
int single(int x) = x;

int main() {
  println(assigned(3));
  println(repeated([1, 2, 3]));
  println(matched([1, 2, 1]));
  println(<pattern(<1, 1>), pattern(<1, 2>), pattern(<2, 2>)>);
  println(captured());
  println(declared());
  println(visited([1, [2, <3, "a">]]));
  println(pairs());
  println(handled());
  println(<total(1), sum(1, 2), first(1), text, left, limit, weight(1), step(2), label("s")>);
  // An assignment cannot replace a function of a different type.
  return only(1);
}

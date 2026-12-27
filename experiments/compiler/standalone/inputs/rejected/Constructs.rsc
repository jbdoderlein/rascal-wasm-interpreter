module Constructs
// The compiler reports each line that ends with "error".
import IO;

map[str, int] table = ();
int first = { fail; 3; }; // error
int second = { return 3; }; // error
int main() {
  int count = 0;
  table["a"] = 1;
  if ("<count>b" := "ab") println("yes");
  for (/<word:[a-z]+>/ := "a b") println(word);
  for (n <- [1, 2]) {
    bool same = ([int m, *_] := [n]) <==> ({ if (n == 2) break; true; }); // error
    println(same);
  }
  if (({ if (count == 0) return 1; true; }) <==> (int k := 3)) println("equal"); // error
  list[list[int]] rows = [[1, 2]];
  rows[0][{ return 3; }] = 5; // error
  while (true) {
    rows[0][{ if (count == 0) break; 1; }] = 5; // error
    if ("<{ if (count == 1) break; count; }>b" := "ab") println("yes"); // error
  }
  return count;
}
int unused() = ({ if (true) return 1; true; }) <==> (int k := 3) ? 1 : 2;

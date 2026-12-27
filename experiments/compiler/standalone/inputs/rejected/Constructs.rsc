module Constructs
// The compiler reports each line that ends with "error".
import IO;

map[str, int] table = ();
int main() {
  int count = 0;
  table["a"] = 1;
  if ("<count>b" := "ab") println("yes"); // error
  for (/<word:[a-z]+>/ := "a b") println(word); // error
  if (int n := 3 || str n := 3) println(n); // error
  return count;
}
int unused() { for (/<word:[a-z]+>/ := "a b") println(word); return 0; }

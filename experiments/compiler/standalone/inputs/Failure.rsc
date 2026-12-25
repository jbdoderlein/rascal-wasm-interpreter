module Failure

import IO;

map[str, int] table = ("a": 1);
int find(str key) = table[key];

int main(list[str] arguments) {
  println("before <arguments>");
  return find("b");
}

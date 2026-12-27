module Leaves
// The label of the jump has no target, so the jump leaves `main`.
import IO;

void main() {
  for (i <- [0 .. 3]) {
    println(i);
    if (i == 1) break nowhere;
  }
}

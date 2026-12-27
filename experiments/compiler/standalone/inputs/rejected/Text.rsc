module Text
// A program cannot evaluate Rascal code from text. The runtime has no parser for it.
import IO;
import util::Eval;

void main() {
  println(eval("1 + 1;"));
}

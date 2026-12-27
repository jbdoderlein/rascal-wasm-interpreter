module Selected

import IO;
import List;
import String;
import util::Math;

syntax Word = word: [a-z]+;

str used() {
  println(size([1, 2, 3]));
  return "<max(1, 2)> <head([3, 4])> <size("abc")>";
}
int hidden(str text) {
  try {
    if (/<digits:[0-9]+>/ := text) {
      return 1;
    }
  } catch: {
    return 2;
  } finally {
    return 3;
  }
  return 4;
}

// `selected.txt` contains `println`, `size`, `head`, and `max`, but not the other functions.
// > used()
// > hidden("a1")
// > import IO;
// > import List;
// > import Map;
// > import String;
// > import util::Math;
// > max(3, 4)
// > size((1: 2))
// > toUpperCase("a")
// > String::trim(" a ")
// > toUpperCase("a") ? "b"
// > sin(1.0)
// > sort([2, 1])
// > domain((1: 2))
// > readFile(|memory:///a|)
// > iprintToString(1)
// > import ParseTree;
// > parse(#Word, "a")
// > import lang::json::IO;
// > asJSON([1])
// > import ValueIO;
// > readTextValueString("1")
// > import DateTime;
// > printDate(createDate(2020, 1, 2))
